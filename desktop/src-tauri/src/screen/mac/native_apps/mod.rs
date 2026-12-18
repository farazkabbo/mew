//! Explicit signed native application pins. This module never authorizes window contents/input.
mod native;
mod storage;
use super::{app_policy, privacy::ProcessIdentity};
use crate::browser_companion_auth::{self, NativePeer};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Mutex};
use storage::Pin;
use tauri::{AppHandle, Manager};
const UNAVAILABLE: &str = "Native app approvals are unavailable. Restart Neb to retry.";
const CHANGED: &str = "This app changed or is unavailable. List running apps and try again.";
struct Registry {
    path: PathBuf,
    pins: Mutex<Vec<Pin>>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    grants: Vec<Approval>,
    candidates: Vec<Candidate>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Approval {
    id: String,
    name: String,
    publisher: String,
    bundle_id: String,
    control: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Candidate {
    pid: i32,
    launch: String,
    bundle_id: String,
    code_hash: String,
    name: String,
    publisher: String,
    control_supported: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Selection {
    pid: i32,
    launch: String,
    bundle_id: String,
    code_hash: String,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum Request {
    Status {},
    List {},
    Approve {
        candidate: Selection,
        #[serde(default)]
        control: bool,
    },
    Remove {
        id: String,
    },
}
/// Native-minted process/registry binding; Debug deliberately hides executable/signature data.
#[derive(Clone)]
pub struct Grant {
    process: ProcessIdentity,
    pin: Pin,
    peer: NativePeer,
}
impl std::fmt::Debug for Grant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NativeAppGrant").finish_non_exhaustive()
    }
}
impl Grant {
    pub fn process_matches(&self, process: &ProcessIdentity) -> bool {
        self.process == *process
    }
    pub fn control_allowed(&self) -> bool {
        self.pin.control && control_supported(&self.process.bundle_id)
    }
    pub fn current(&self, app: &AppHandle, process: &ProcessIdentity, control: bool) -> bool {
        if !self.process_matches(process) || control && !self.control_allowed() {
            return false;
        }
        let Some(registry) = app.try_state::<Registry>() else {
            return false;
        };
        if !registry
            .pins
            .lock()
            .is_ok_and(|pins| pins.iter().any(|p| p == &self.pin))
        {
            return false;
        }
        checked(app, process).is_some_and(|peer| peer == self.peer && matches_pin(&self.pin, &peer))
            && registry
                .pins
                .lock()
                .is_ok_and(|pins| pins.contains(&self.pin))
    }
}
pub fn setup(app: &AppHandle) -> Result<(), String> {
    let base = app.path().app_data_dir().map_err(|_| UNAVAILABLE)?;
    let path = base.join("native-apps").join("grants.json");
    let pins = storage::load(&path).map_err(|_| UNAVAILABLE)?;
    if !app.manage(Registry {
        path,
        pins: Mutex::new(pins),
    }) {
        return Err(UNAVAILABLE.into());
    }
    Ok(())
}
/// Policy hint only: never a live process or capture authorization.
pub fn configured(app: &AppHandle, bundle: &str, control: bool) -> bool {
    eligible(bundle)
        && (!control || control_supported(bundle))
        && app.try_state::<Registry>().is_some_and(|registry| {
            registry.pins.lock().is_ok_and(|pins| {
                pins.iter()
                    .any(|p| p.bundle_id == bundle && (!control || p.control))
            })
        })
}
pub fn grant(app: &AppHandle, process: &ProcessIdentity, control: bool) -> Option<Grant> {
    if control && !control_supported(&process.bundle_id) {
        return None;
    }
    let registry = app.try_state::<Registry>()?;
    let pin = registry
        .pins
        .lock()
        .ok()?
        .iter()
        .find(|p| p.bundle_id == process.bundle_id && (!control || p.control))?
        .clone();
    let peer = checked(app, process)?;
    if !matches_pin(&pin, &peer) {
        return None;
    }
    // Repeat registry check after live identity work so revocation cannot mint a stale grant.
    if !registry.pins.lock().ok()?.contains(&pin) {
        return None;
    }
    Some(Grant {
        process: process.clone(),
        pin,
        peer,
    })
}
fn matches_pin(pin: &Pin, peer: &NativePeer) -> bool {
    pin.bundle_id == peer.identifier()
        && pin.executable == peer.executable()
        && pin.code_hash == peer.code_hash()
        && pin.publisher == peer.publisher()
}
/// A signature/owner approval is not proof that an unknown program is a document editor.
/// These independently identified document producers may opt in to the strict control path.
/// Bean's exact preference domain, Cocoa document windows, NSTextView implementation and
/// VoiceOver controls are documented at https://www.bean-osx.com/bean_help/index.html
/// (inspected 2026-12-11). This identity only permits opting in; runtime window/control proof
/// still refuses unknown metadata. No installed-app accessibility acceptance is implied.
// Scrivener identity and native text/outline contract: first-party preference reset guide
// and developer AppKit implementation notes, recorded in the adapter closeout docs.
// iA Writer's released Mac identity is documented in its sandbox container and preferences:
// https://ia.net/writer/support/help/trouble-shooting
// https://ia.net/writer/support/preview/custom-templates
// Native editor and macOS VoiceOver contract (inspected 2026-12-11):
// https://ia.net/writer/support/basics/features
// https://ia.net/writer/support/help/accessibility?platform=mac
// Its HTML preview/publishing UI does not inherit control: every event still needs the
// existing full-window and ordinary native-control proof. Installed AX acceptance is pending.
// Ulysses links its Mac release (id1225570693) from https://ulysses.app/ ; Apple's released
// metadata at https://itunes.apple.com/lookup?id=1225570693&entity=macSoftware identifies
// com.ulyssesapp.mac (42.1, inspected 2026-12-11). Its first-party VoiceOver contract is at
// https://help.ulysses.app/en_US/accessibility/using-ulysses-with-voiceover
// Neither legacy nor Setapp identities inherit this catalogue entry. Preview and publishing
// still need the unchanged strict native window/control proof and risky-action refusal.
pub(super) fn control_supported(bundle: &str) -> bool {
    matches!(
        bundle,
        "com.coteditor.CotEditor"
            | "com.macromates.TextMate"
            | "com.barebones.bbedit"
            | "org.libreoffice.script"
            | "com.bean-osx.Bean"
            | "com.literatureandlatte.scrivener3"
            | "pro.writer.mac"
            // Released preferences identity and native NSTextView editor:
            // github.com/glushchenko/fsnotes/wiki/Advanced-settings
            // github.com/glushchenko/fsnotes/blob/master/FSNotes/View/EditTextView.swift
            | "co.fluder.FSNotes"
            | "com.ulyssesapp.mac"
    )
}
fn eligible(bundle: &str) -> bool {
    if app_policy::classify_app(bundle) != app_policy::AppClass::Unknown {
        return false;
    }
    let lower = bundle.to_ascii_lowercase();
    !matches!(
        lower.as_str(),
        "com.apple.terminal"
            | "com.googlecode.iterm2"
            | "dev.warp.warp-stable"
            | "dev.warp.warp"
            | "net.kovidgoyal.kitty"
            | "org.alacritty"
            | "com.mitchellh.ghostty"
            | "co.zeit.hyper"
            | "com.github.wez.wezterm"
            | "org.tabby"
            | "com.apple.activitymonitor"
            | "com.apple.scripteditor2"
            | "com.apple.automator"
            | "com.apple.shortcuts"
            | "app.mew.desktop"
            | "mew-desktop"
    ) && !lower.starts_with("com.apple.security")
        && !lower.starts_with("com.apple.login")
}
fn verified(process: &ProcessIdentity) -> Option<NativePeer> {
    if !eligible(&process.bundle_id) {
        return None;
    }
    let peer = browser_companion_auth::native_peer(
        process.pid,
        &process.bundle_id,
        process.launch_time_bits,
    )
    .ok()?;
    if peer.executable().starts_with("/System/Library")
        || peer.executable().starts_with("/usr")
        || peer.executable().starts_with("/bin")
        || peer.executable().starts_with("/sbin")
    {
        return None;
    }
    Some(peer)
}
fn on_main<T: Send + 'static>(
    app: &AppHandle,
    task: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    on_main_timeout(app, std::time::Duration::from_secs(2), task)
}
fn on_main_timeout<T: Send + 'static>(
    app: &AppHandle,
    timeout: std::time::Duration,
    task: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    if native::main_thread() {
        return Some(task());
    }
    let deadline = std::time::Instant::now() + timeout;
    let active = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let current = active.clone();
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    app.run_on_main_thread(move || {
        if !current.load(std::sync::atomic::Ordering::Acquire)
            || std::time::Instant::now() >= deadline
        {
            return;
        }
        let result = task();
        if current.load(std::sync::atomic::Ordering::Acquire)
            && std::time::Instant::now() < deadline
        {
            let _ = send.send(result);
        }
    })
    .ok()?;
    let result = receive.recv_timeout(timeout).ok();
    active.store(false, std::sync::atomic::Ordering::Release);
    result
}
fn checked(app: &AppHandle, expected: &ProcessIdentity) -> Option<NativePeer> {
    let process = expected.clone();
    on_main_timeout(app, std::time::Duration::from_millis(60), move || {
        let (actual, _) = native::metadata(process.pid)?;
        if actual != process {
            return None;
        }
        let peer = verified(&actual)?;
        let (after, _) = native::metadata(process.pid)?;
        (after == process).then_some(peer)
    })?
}
fn view(app: &AppHandle, candidates: Vec<Candidate>) -> Result<View, String> {
    let registry = app.try_state::<Registry>().ok_or(UNAVAILABLE)?;
    let pins = registry.pins.lock().map_err(|_| UNAVAILABLE)?;
    Ok(View {
        grants: pins
            .iter()
            .map(|p| Approval {
                id: p.id.clone(),
                name: p.name.clone(),
                publisher: p.publisher.clone(),
                bundle_id: p.bundle_id.clone(),
                control: p.control && control_supported(&p.bundle_id),
            })
            .collect(),
        candidates,
    })
}
fn approve(window: &tauri::Webview, selection: Selection, control: bool) -> Result<(), String> {
    let app = window.app_handle();
    let generation = super::runtime::of(app)?
        .generation
        .load(std::sync::atomic::Ordering::Acquire);
    if selection.launch.len() > 20
        || selection.launch.parse::<u64>().ok().map(|n| n.to_string())
            != Some(selection.launch.clone())
        || selection.bundle_id.len() > 255
        || selection.code_hash.len() > 128
    {
        return Err(CHANGED.into());
    }
    let process = ProcessIdentity {
        pid: selection.pid,
        bundle_id: selection.bundle_id,
        launch_time_bits: selection.launch.parse().map_err(|_| CHANGED)?,
    };
    if control && !control_supported(&process.bundle_id) {
        return Err("Editing is not supported for this app. Approve screen questions only.".into());
    }
    let before = checked(app, &process).ok_or(CHANGED)?;
    if before.code_hash() != selection.code_hash {
        return Err(CHANGED.into());
    }
    let expected = process.clone();
    let confirmation = on_main_timeout(app, std::time::Duration::from_secs(125), move || {
        let (identity, name) = native::metadata(expected.pid)?;
        if identity != expected {
            return None;
        }
        let peer = verified(&identity)?;
        if peer != before {
            return None;
        }
        let candidate = Candidate {
            pid: identity.pid,
            launch: identity.launch_time_bits.to_string(),
            bundle_id: identity.bundle_id,
            code_hash: peer.code_hash().into(),
            name,
            publisher: peer.publisher().into(),
            control_supported: control_supported(peer.identifier()),
        };
        if !native::consent(&candidate, control) {
            return None;
        }
        Some((candidate, peer))
    })
    .flatten()
    .ok_or("App approval cancelled or the app changed.")?;
    let after = checked(app, &process).ok_or(CHANGED)?;
    if after != confirmation.1 {
        return Err(CHANGED.into());
    }
    super::settings::require_settings_window(window)?;
    if super::runtime::of(app)?
        .generation
        .load(std::sync::atomic::Ordering::Acquire)
        != generation
    {
        return Err("Settings changed during approval. Try again.".into());
    }
    let pin = Pin {
        id: storage::random_id().map_err(|_| UNAVAILABLE)?,
        name: confirmation.0.name,
        publisher: after.publisher().into(),
        bundle_id: process.bundle_id,
        executable: after.executable().to_owned(),
        code_hash: after.code_hash().into(),
        control,
    };
    let registry = app.try_state::<Registry>().ok_or(UNAVAILABLE)?;
    let mut pins = registry.pins.lock().map_err(|_| UNAVAILABLE)?;
    let mut next = pins.clone();
    next.retain(|p| p.bundle_id != pin.bundle_id);
    next.push(pin);
    storage::save(&registry.path, &next).map_err(|_| "Couldn't save native app approval.")?;
    *pins = next;
    drop(pins);
    super::runtime::apply(app)
}
#[tauri::command]
pub fn mac_native_apps(window: tauri::Webview, request: Request) -> Result<View, String> {
    super::settings::require_settings_window(&window)?;
    let app = window.app_handle();
    // Status never queries running applications or signatures.
    match request {
        Request::Status {} => view(app, vec![]),
        Request::List {} => {
            let candidates = on_main(app, native::list).ok_or(UNAVAILABLE)?;
            view(app, candidates)
        }
        Request::Approve { candidate, control } => {
            approve(&window, candidate, control)?;
            view(app, vec![])
        }
        Request::Remove { id } => {
            if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("Invalid app approval.".into());
            }
            let registry = app.try_state::<Registry>().ok_or(UNAVAILABLE)?;
            let mut pins = registry.pins.lock().map_err(|_| UNAVAILABLE)?;
            let mut next = pins.clone();
            next.retain(|p| p.id != id);
            storage::save(&registry.path, &next)
                .map_err(|_| "Couldn't remove native app approval.")?;
            *pins = next;
            drop(pins);
            // Registry mutation precedes cancellation, so retained grants fail immediately.
            super::runtime::apply(app)?;
            view(app, vec![])
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn ulysses_release_identity_does_not_authorize_legacy_or_setapp_variants() {
        assert!(super::eligible("com.ulyssesapp.mac"));
        assert!(super::control_supported("com.ulyssesapp.mac"));
        for id in [
            "com.ulyssesapp.mac.helper",
            "com.ulyssesapp.Mac",
            "com.ulyssesapp.ios",
            "com.soulmen.ulysses3",
            "com.soulmen.ulysses-setapp",
        ] {
            assert!(!super::control_supported(id), "{id}");
        }
    }

    #[test]
    fn fsnotes_control_is_exact_and_does_not_authorize_helpers_or_other_platforms() {
        assert!(super::eligible("co.fluder.FSNotes"));
        assert!(super::control_supported("co.fluder.FSNotes"));
        for id in [
            "co.fluder.FSNotes.helper",
            "co.fluder.FSNotes-ios",
            "co.fluder.fsnotes",
            "co.fluder.FSNotes.fake",
            "org.example.FSNotes",
        ] {
            assert!(!super::control_supported(id));
        }
    }

    use super::*;
    #[test]
    fn ia_writer_has_exact_document_producer_identity() {
        assert!(eligible("pro.writer.mac"));
        assert!(control_supported("pro.writer.mac"));
        for bundle in [
            "pro.writer.mac.fake",
            "pro.writer.Mac",
            "pro.writer",
            "com.informationarchitects.Writer",
            "pro.writer.ios",
        ] {
            assert!(!control_supported(bundle), "{bundle}");
        }
    }
    #[test]
    fn scrivener_three_has_exact_document_producer_identity() {
        assert!(eligible("com.literatureandlatte.scrivener3"));
        assert!(control_supported("com.literatureandlatte.scrivener3"));
        for bundle in [
            "com.literatureandlatte.scrivener",
            "com.literatureandlatte.scrivener3.fake",
            "com.literatureandlatte.Scrivener3",
            "com.literatureandlatte.scapple",
        ] {
            assert!(!control_supported(bundle), "{bundle}");
        }
    }
    #[test]
    fn bean_document_control_catalogue_has_exact_identity() {
        assert!(eligible("com.bean-osx.Bean"));
        assert!(control_supported("com.bean-osx.Bean"));
        for bundle in [
            "com.bean-osx.Bean.fake",
            "com.bean-osx.bean",
            "org.bean-osx.Bean",
        ] {
            assert!(!control_supported(bundle));
        }
        // A source default is not a released identity. The inspected signed 5.2.4 release
        // also stays excluded: its native scripts need a distinct editor-only AX contract.
        assert!(!control_supported("de.opensource.SubEthaEdit"));
        assert!(!control_supported("de.codingmonkeys.SubEthaEdit.MacFULL"));
    }
    #[test]
    fn released_script_and_macro_editors_need_positive_editor_only_proof() {
        // Release identity does not turn a native role, shared CodeMirror class or document
        // window into proof that an action cannot reach a command/macro/preview surface.
        for bundle in [
            "app.cyan.markedit",
            "de.codingmonkeys.SubEthaEdit.MacFULL",
            "com.peterborgapps.Smultron14",
            "com.nisus.NisusWriter",
        ] {
            assert!(!control_supported(bundle), "{bundle}");
        }
    }
    #[test]
    fn unknown_and_unlisted_terminal_producers_never_inherit_editing() {
        for id in [
            "com.rioterm.rio",
            "com.rio.Terminal",
            "org.example.UnknownTerminal",
            "org.example.Editor",
            "com.macromates.TextMate.fake",
            "org.vim.MacVim",
        ] {
            assert!(!control_supported(id), "{id}");
        }
        for id in [
            "com.coteditor.CotEditor",
            "com.macromates.TextMate",
            "com.barebones.bbedit",
            "org.libreoffice.script",
        ] {
            assert!(control_supported(id));
        }
    }
    #[test]
    fn strict_ipc_never_accepts_identity_paths_names_or_implicit_control() {
        for value in [
            r#"{"action":"status","path":"/tmp/x"}"#,
            r#"{"action":"approve","candidate":{"pid":1,"launch":"2","bundleId":"org.example.App","codeHash":"ab","name":"Spoof"}}"#,
            r#"{"action":"remove","id":"x","control":true}"#,
        ] {
            assert!(serde_json::from_str::<Request>(value).is_err());
        }
        let request: Request = serde_json::from_str(r#"{"action":"approve","candidate":{"pid":1,"launch":"2","bundleId":"org.example.App","codeHash":"ab"}}"#).unwrap();
        assert!(matches!(request, Request::Approve { control: false, .. }));
    }
    #[test]
    fn builtins_browsers_terminals_sensitive_and_app_itself_stay_excluded() {
        for id in [
            "com.apple.TextEdit",
            "com.apple.finder",
            "com.google.Chrome",
            "org.mozilla.firefox",
            "com.apple.Terminal",
            "com.googlecode.iterm2",
            "com.apple.Passwords",
            "com.1password.1password",
            "com.microsoft.VSCode",
            "app.mew.desktop",
        ] {
            assert!(!eligible(id), "{id}");
        }
        assert!(eligible("org.example.StandardEditor"));
    }
}
