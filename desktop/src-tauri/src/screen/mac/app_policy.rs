//! Positive macOS application policy. Bundle IDs are never interpreted as Windows filenames.
//! Only these native producers participate in the bounded standard AX focus contract. This
//! identifies the producer, not its document contents, and does not prove call/share absence.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppClass {
    SupportedNative,
    /// Known editor capture contract; embedded shells do not inherit input permission.
    CaptureNative,
    Browser,
    Blocked,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrivateState {
    NotApplicableSupportedNative,
    RequiresBrowserEvidence,
    Unknown,
}

pub fn classify_app(bundle_id: &str) -> AppClass {
    if crate::ide_companion::supports_capture(bundle_id) {
        return AppClass::CaptureNative;
    }
    let bundle = bundle_id.to_ascii_lowercase();
    match bundle.as_str() {
        "com.apple.textedit"
        | "com.apple.preview"
        | "com.apple.iwork.pages"
        | "com.apple.iwork.numbers"
        | "com.apple.iwork.keynote"
        | "com.microsoft.word"
        | "com.microsoft.excel"
        | "com.microsoft.powerpoint" => AppClass::SupportedNative,
        "com.apple.finder"
        | "com.microsoft.vscode"
        | "com.microsoft.vscodeinsiders"
        | "com.vscodium"
        | "com.vscodium.vscodiuminsiders"
        | "com.todesktop.230313mzl4w4u92"
        | "com.jetbrains.intellij.ce"
        | "com.apple.dt.xcode" => AppClass::CaptureNative,
        "com.apple.safari"
        | "com.apple.safaritechnologypreview"
        | "com.google.chrome"
        | "com.google.chrome.beta"
        | "com.google.chrome.dev"
        | "com.google.chrome.canary"
        | "org.mozilla.firefox"
        | "org.mozilla.firefoxdeveloperedition"
        | "org.mozilla.nightly"
        | "net.librewolf.librewolf"
        | "app.zen-browser.zen"
        | "net.waterfox.waterfox"
        | "org.chromium.chromium"
        | "com.microsoft.edgemac"
        | "com.microsoft.edgemac.beta"
        | "com.microsoft.edgemac.dev"
        | "com.microsoft.edgemac.canary"
        | "com.brave.browser"
        | "com.brave.browser.beta"
        | "com.brave.browser.nightly"
        | "com.operasoftware.opera"
        | "com.vivaldi.vivaldi"
        | "company.thebrowser.browser" => AppClass::Browser,
        _ if sensitive_aliases(&bundle).is_some() => AppClass::Blocked,
        _ => AppClass::Unknown,
    }
}

/// Exact inspected public dictionaries: Chrome and Brave installed scripting.sdef expose
/// read-only window mode normal/incognito and front-to-back index/bounds. Other Chromium
/// brands are not inferred from names or executable suffixes.
pub fn has_inspected_browser_dictionary(bundle: &str) -> bool {
    matches!(bundle, "com.google.Chrome" | "com.brave.Browser")
}

/// Capture-source support is deliberately separate from native input authorization.
pub fn is_capture_native(bundle: &str) -> bool {
    matches!(
        classify_app(bundle),
        AppClass::SupportedNative | AppClass::CaptureNative
    )
}

pub fn private_state(bundle_id: &str) -> PrivateState {
    match classify_app(bundle_id) {
        AppClass::SupportedNative | AppClass::CaptureNative => {
            PrivateState::NotApplicableSupportedNative
        }
        AppClass::Browser => PrivateState::RequiresBrowserEvidence,
        AppClass::Blocked | AppClass::Unknown => PrivateState::Unknown,
    }
}

// Explicit mappings retain the existing cross-platform blocked_apps setting. No substring,
// suffix, localized display name, or inverse Windows-browser test grants access.
fn sensitive_aliases(bundle: &str) -> Option<&'static [&'static str]> {
    Some(match bundle {
        "com.1password.1password" | "com.agilebits.onepassword7" => &["1password.exe"],
        "com.bitwarden.desktop" => &["bitwarden.exe"],
        "com.dashlane.dashlane" => &["dashlane.exe"],
        "in.sinew.enpass" => &["enpass.exe"],
        "org.keepassxc.keepassxc" => &["keepassxc.exe"],
        "com.keepersecurity.keeper" => &["keeperpasswordmanager.exe"],
        "com.lastpass.lastpass" => &["lastpass.exe"],
        "com.nordpass.nordpass" => &["nordpass.exe"],
        "proton.pass" => &["proton pass.exe"],
        "com.apple.systempreferences" | "com.apple.systemsettings" => &["systemsettings.exe"],
        "com.apple.securityagent"
        | "com.apple.keychainaccess"
        | "com.apple.passwords"
        | "com.apple.loginwindow" => &["credentialuibroker.exe"],
        "com.apple.mail" => &["hxoutlook.exe", "mailclient.exe"],
        "com.apple.ichat" => &["messenger.exe"],
        "com.microsoft.outlook" => &["outlook.exe", "olk.exe"],
        "com.hnc.discord" => &["discord.exe"],
        "com.facebook.archon" | "com.facebook.messenger" => &["messenger.exe"],
        "com.microsoft.teams" | "com.microsoft.teams2" => &["teams.exe", "ms-teams.exe"],
        "org.whispersystems.signal-desktop" => &["signal.exe"],
        "com.skype.skype" => &["skype.exe"],
        "com.tinyspeck.slackmacgap" => &["slack.exe"],
        "ru.keepcoder.telegram" | "org.telegram.desktop" => &["telegram.exe"],
        "org.mozilla.thunderbird" => &["thunderbird.exe"],
        "net.whatsapp.whatsapp" | "desktop.whatsapp" => &["whatsapp.exe", "whatsapp.root.exe"],
        "us.zoom.xos" => &["zoom.exe"],
        "org.gnucash.gnucash" => &["gnucash.exe"],
        "com.infinitekind.moneydance" => &["moneydance.exe"],
        "com.quicken.quicken" => &["quicken.exe"],
        _ => return None,
    })
}

/// Return the exact configured entry responsible for refusal. Custom bundle identifiers use
/// the existing setting's normalized `com.example.editor.exe` representation.
pub fn blocked_app(bundle_id: &str, blocked: &[String]) -> Option<String> {
    let bundle = bundle_id.to_ascii_lowercase();
    let custom = format!("{bundle}.exe");
    let aliases: &[&str] = match bundle.as_str() {
        "com.apple.textedit" => &["notepad.exe"],
        "com.apple.finder" => &["explorer.exe", "finder.exe"],
        "com.microsoft.vscode" => &["code.exe"],
        "com.microsoft.vscodeinsiders" => &["code.exe", "code-insiders.exe"],
        "com.vscodium" => &["code.exe", "vscodium.exe"],
        "com.vscodium.vscodiuminsiders" => &["code.exe", "vscodium.exe", "vscodium-insiders.exe"],
        "com.todesktop.230313mzl4w4u92" => &["cursor.exe"],
        "com.jetbrains.intellij.ce" => &["idea64.exe"],
        "com.apple.dt.xcode" => &["xcode.exe"],
        "com.apple.preview" => &["preview.exe"],
        "com.apple.iwork.pages" => &["pages.exe"],
        "com.apple.iwork.numbers" => &["numbers.exe"],
        "com.apple.iwork.keynote" => &["keynote.exe"],
        "com.microsoft.word" => &["winword.exe"],
        "com.microsoft.excel" => &["excel.exe"],
        "com.microsoft.powerpoint" => &["powerpnt.exe"],
        "com.apple.safari" | "com.apple.safaritechnologypreview" => &["safari.exe"],
        "com.google.chrome"
        | "com.google.chrome.beta"
        | "com.google.chrome.dev"
        | "com.google.chrome.canary" => &["chrome.exe"],
        "com.brave.browser" | "com.brave.browser.beta" | "com.brave.browser.nightly" => {
            &["brave.exe"]
        }
        "org.mozilla.firefox" | "org.mozilla.firefoxdeveloperedition" | "org.mozilla.nightly" => {
            &["firefox.exe"]
        }
        "net.librewolf.librewolf" => &["librewolf.exe", "firefox.exe"],
        "app.zen-browser.zen" => &["zen.exe", "firefox.exe"],
        "net.waterfox.waterfox" => &["waterfox.exe", "firefox.exe"],
        "com.microsoft.edgemac"
        | "com.microsoft.edgemac.beta"
        | "com.microsoft.edgemac.dev"
        | "com.microsoft.edgemac.canary" => &["msedge.exe"],
        "org.chromium.chromium" => &["chromium.exe"],
        "com.operasoftware.opera" => &["opera.exe"],
        "com.vivaldi.vivaldi" => &["vivaldi.exe"],
        "company.thebrowser.browser" => &["arc.exe"],
        "com.jetbrains.intellij" => &["idea64.exe"],
        "com.jetbrains.pycharm" | "com.jetbrains.pycharm.ce" => &["pycharm64.exe"],
        "com.jetbrains.webstorm" => &["webstorm64.exe"],
        "com.jetbrains.clion" => &["clion64.exe"],
        "com.jetbrains.goland" => &["goland64.exe"],
        "com.jetbrains.rider" => &["rider64.exe"],
        "com.jetbrains.rustrover" => &["rustrover64.exe"],
        "com.jetbrains.phpstorm" => &["phpstorm64.exe"],
        "com.jetbrains.rubymine" => &["rubymine64.exe"],
        "com.jetbrains.appcode" => &["appcode64.exe"],
        "com.jetbrains.datagrip" => &["datagrip64.exe"],
        _ => sensitive_aliases(&bundle).unwrap_or(&[]),
    };
    blocked
        .iter()
        .find(|entry| {
            entry.eq_ignore_ascii_case(&custom)
                || aliases
                    .iter()
                    .any(|alias| entry.eq_ignore_ascii_case(alias))
        })
        .cloned()
}

/// Compatibility label for existing server/database app-name contracts. These labels never
/// authorize native access: policy and input remain bound to the real bundle, PID and launch.
pub fn wire_name(bundle: &str) -> Option<&'static str> {
    match bundle.to_ascii_lowercase().as_str() {
        "com.apple.textedit" => Some("textedit.exe"),
        // Metadata labels only: optional apps still need their explicit signed grants.
        "com.coteditor.coteditor" => Some("coteditor.exe"),
        "com.macromates.textmate" => Some("textmate.exe"),
        "com.barebones.bbedit" => Some("bbedit.exe"),
        "org.libreoffice.script" => Some("libreoffice.exe"),
        "com.bean-osx.bean" => Some("bean.exe"),
        "com.literatureandlatte.scrivener3" => Some("scrivener.exe"),
        "pro.writer.mac" => Some("iawriter.exe"),
        "co.fluder.fsnotes" => Some("fsnotes.exe"),
        "com.ulyssesapp.mac" => Some("ulysses.exe"),
        "com.apple.finder" => Some("explorer.exe"),
        "com.microsoft.vscode" => Some("code.exe"),
        "com.microsoft.vscodeinsiders" => Some("code-insiders.exe"),
        "com.vscodium" => Some("vscodium.exe"),
        "com.vscodium.vscodiuminsiders" => Some("vscodium-insiders.exe"),
        "com.todesktop.230313mzl4w4u92" => Some("cursor.exe"),
        "com.jetbrains.intellij" | "com.jetbrains.intellij.ce" => Some("idea64.exe"),
        "com.jetbrains.pycharm" | "com.jetbrains.pycharm.ce" => Some("pycharm64.exe"),
        "com.jetbrains.webstorm" => Some("webstorm64.exe"),
        "com.jetbrains.clion" => Some("clion64.exe"),
        "com.jetbrains.goland" => Some("goland64.exe"),
        "com.jetbrains.rider" => Some("rider64.exe"),
        "com.jetbrains.rustrover" => Some("rustrover64.exe"),
        "com.jetbrains.phpstorm" => Some("phpstorm64.exe"),
        "com.jetbrains.rubymine" => Some("rubymine64.exe"),
        "com.jetbrains.appcode" => Some("appcode64.exe"),
        "com.jetbrains.datagrip" => Some("datagrip64.exe"),
        "com.apple.dt.xcode" => Some("xcode.exe"),
        "com.google.chrome"
        | "com.google.chrome.beta"
        | "com.google.chrome.dev"
        | "com.google.chrome.canary" => Some("chrome.exe"),
        "org.chromium.chromium" => Some("chromium.exe"),
        "org.mozilla.firefox" | "org.mozilla.firefoxdeveloperedition" | "org.mozilla.nightly" => {
            Some("firefox.exe")
        }
        "com.microsoft.edgemac"
        | "com.microsoft.edgemac.beta"
        | "com.microsoft.edgemac.dev"
        | "com.microsoft.edgemac.canary" => Some("msedge.exe"),
        "net.librewolf.librewolf" => Some("librewolf.exe"),
        "app.zen-browser.zen" => Some("zen.exe"),
        "net.waterfox.waterfox" => Some("waterfox.exe"),
        "com.vivaldi.vivaldi" => Some("vivaldi.exe"),
        "com.operasoftware.opera" => Some("opera.exe"),
        "company.thebrowser.browser" => Some("arc.exe"),
        "com.brave.browser" | "com.brave.browser.beta" | "com.brave.browser.nightly" => {
            Some("brave.exe")
        }
        "com.apple.preview" => Some("preview.exe"),
        "com.apple.iwork.pages" => Some("pages.exe"),
        "com.apple.iwork.numbers" => Some("numbers.exe"),
        "com.apple.iwork.keynote" => Some("keynote.exe"),
        "com.microsoft.word" => Some("winword.exe"),
        "com.microsoft.excel" => Some("excel.exe"),
        "com.microsoft.powerpoint" => Some("powerpnt.exe"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn optional_app_labels_never_grant_native_or_private_state_authority() {
        for (bundle, label) in [
            ("com.coteditor.CotEditor", "coteditor.exe"),
            ("com.macromates.TextMate", "textmate.exe"),
            ("com.barebones.bbedit", "bbedit.exe"),
            ("org.libreoffice.script", "libreoffice.exe"),
            ("com.bean-osx.Bean", "bean.exe"),
            ("com.literatureandlatte.scrivener3", "scrivener.exe"),
            ("pro.writer.mac", "iawriter.exe"),
            ("co.fluder.FSNotes", "fsnotes.exe"),
            ("com.ulyssesapp.mac", "ulysses.exe"),
        ] {
            assert_eq!(wire_name(bundle), Some(label));
            assert_eq!(classify_app(bundle), AppClass::Unknown);
            assert_eq!(private_state(bundle), PrivateState::Unknown);
            assert_eq!(wire_name(&format!("{bundle}.other")), None);
        }
    }

    #[test]
    fn additional_source_channels_keep_capture_aliases_and_wire_labels_exact() {
        for (bundle, label, alias) in [
            (
                "com.microsoft.VSCodeInsiders",
                "code-insiders.exe",
                "code.exe",
            ),
            ("com.vscodium", "vscodium.exe", "vscodium.exe"),
            (
                "com.vscodium.VSCodiumInsiders",
                "vscodium-insiders.exe",
                "vscodium.exe",
            ),
        ] {
            assert_eq!(classify_app(bundle), AppClass::CaptureNative);
            assert!(is_capture_native(bundle));
            assert_eq!(
                private_state(bundle),
                PrivateState::NotApplicableSupportedNative
            );
            assert_eq!(wire_name(bundle), Some(label));
            assert_eq!(blocked_app(bundle, &[alias.into()]).as_deref(), Some(alias));
            assert_eq!(blocked_app(bundle, &[label.into()]).as_deref(), Some(label));
            assert_eq!(
                blocked_app(bundle, &["code.exe".into()]).as_deref(),
                Some("code.exe")
            );
            let custom = format!("{}.exe", bundle.to_ascii_lowercase());
            assert_eq!(
                blocked_app(bundle, std::slice::from_ref(&custom)),
                Some(custom)
            );
            let fake = format!("{bundle}.fake");
            assert_eq!(classify_app(&fake), AppClass::Unknown);
            assert_eq!(wire_name(&fake), None);
            assert_eq!(blocked_app(&fake, &[alias.into()]), None);
            assert_eq!(blocked_app(&fake, &["code.exe".into()]), None);
        }
    }

    #[test]
    fn finder_capture_is_separate_from_unrestricted_native_input() {
        assert_eq!(classify_app("com.apple.finder"), AppClass::CaptureNative);
        assert!(is_capture_native("com.apple.finder"));
        assert_eq!(
            blocked_app("com.apple.finder", &["explorer.exe".into()]),
            Some("explorer.exe".into())
        );
        assert_eq!(wire_name("com.apple.finder"), Some("explorer.exe"));
    }
    #[test]
    fn companion_ide_families_are_capture_only_with_explicit_alias_blocks() {
        for (bundle, alias) in [
            ("com.jetbrains.intellij", "idea64.exe"),
            ("com.jetbrains.pycharm", "pycharm64.exe"),
            ("com.jetbrains.WebStorm", "webstorm64.exe"),
            ("com.jetbrains.CLion", "clion64.exe"),
            ("com.jetbrains.rider", "rider64.exe"),
        ] {
            assert_eq!(classify_app(bundle), AppClass::CaptureNative);
            assert_eq!(blocked_app(bundle, &[alias.into()]), Some(alias.into()));
            assert_eq!(wire_name(bundle), Some(alias));
            assert_eq!(classify_app(&format!("{bundle}.fake")), AppClass::Unknown);
        }
    }
    #[test]
    fn every_windows_browser_family_has_a_verified_mac_companion_contract() {
        let mappings = [
            ("com.microsoft.edgemac", "msedge.exe"),
            ("com.google.Chrome", "chrome.exe"),
            ("org.mozilla.firefox", "firefox.exe"),
            ("com.brave.Browser", "brave.exe"),
            ("com.operasoftware.Opera", "opera.exe"),
            ("com.vivaldi.Vivaldi", "vivaldi.exe"),
            ("net.librewolf.librewolf", "librewolf.exe"),
            ("net.waterfox.waterfox", "waterfox.exe"),
            ("company.thebrowser.Browser", "arc.exe"),
        ];
        for windows in crate::screen::privacy::private_window::browser_inventory() {
            let (bundle, _) = mappings
                .iter()
                .find(|(_, wire)| wire == windows)
                .expect("a Windows browser family needs an explicit Mac adapter");
            assert_eq!(classify_app(bundle), AppClass::Browser);
            assert!(crate::browser_companion_auth::browser_identifier(bundle));
            assert_eq!(wire_name(bundle), Some(*windows));
            assert_eq!(
                blocked_app(bundle, &[(*windows).into()]).as_deref(),
                Some(*windows)
            );
        }
    }
    #[test]
    fn additional_gecko_brands_require_companion_proof_and_preserve_family_refusal() {
        for (id, label) in [
            ("net.librewolf.librewolf", "librewolf.exe"),
            ("app.zen-browser.zen", "zen.exe"),
            ("net.waterfox.waterfox", "waterfox.exe"),
        ] {
            assert_eq!(classify_app(id), AppClass::Browser);
            assert_eq!(private_state(id), PrivateState::RequiresBrowserEvidence);
            assert_eq!(wire_name(id), Some(label));
            for alias in [label, "firefox.exe"] {
                assert_eq!(blocked_app(id, &[alias.into()]).as_deref(), Some(alias));
                assert!(blocked_app(&format!("{id}.fake"), &[alias.into()]).is_none());
            }
            assert!(!has_inspected_browser_dictionary(id));
            assert!(!is_capture_native(id));
            assert_eq!(classify_app(&format!("{id}.fake")), AppClass::Unknown);
        }
    }
    #[test]
    fn browser_channel_labels_preserve_family_blocking() {
        for (id, label) in [
            ("com.google.Chrome", "chrome.exe"),
            ("com.google.Chrome.beta", "chrome.exe"),
            ("com.google.Chrome.dev", "chrome.exe"),
            ("com.google.Chrome.canary", "chrome.exe"),
            ("com.brave.Browser", "brave.exe"),
            ("com.brave.Browser.beta", "brave.exe"),
            ("com.brave.Browser.nightly", "brave.exe"),
            ("com.microsoft.edgemac.Beta", "msedge.exe"),
            ("com.microsoft.edgemac.Dev", "msedge.exe"),
            ("com.microsoft.edgemac.Canary", "msedge.exe"),
            ("org.mozilla.firefoxdeveloperedition", "firefox.exe"),
            ("org.mozilla.nightly", "firefox.exe"),
            ("org.chromium.Chromium", "chromium.exe"),
            ("com.operasoftware.Opera", "opera.exe"),
            ("com.vivaldi.Vivaldi", "vivaldi.exe"),
            ("company.thebrowser.Browser", "arc.exe"),
        ] {
            assert_eq!(wire_name(id), Some(label));
            assert_eq!(blocked_app(id, &[label.into()]).as_deref(), Some(label));
            assert!(blocked_app(&format!("{id}.fake"), &[label.into()]).is_none());
        }
        assert_eq!(
            blocked_app("com.apple.SafariTechnologyPreview", &["safari.exe".into()]).as_deref(),
            Some("safari.exe")
        );
    }
    #[test]
    fn companion_channels_require_evidence_without_inheriting_automation() {
        for id in [
            "com.google.Chrome.dev",
            "com.google.Chrome.beta",
            "com.google.Chrome.canary",
            "com.brave.Browser.beta",
            "com.brave.Browser.nightly",
            "com.microsoft.edgemac.Beta",
            "com.microsoft.edgemac.Dev",
            "com.microsoft.edgemac.Canary",
            "com.vivaldi.Vivaldi",
            "com.operasoftware.Opera",
            "company.thebrowser.Browser",
        ] {
            assert_eq!(classify_app(id), AppClass::Browser);
            assert_eq!(private_state(id), PrivateState::RequiresBrowserEvidence);
            assert!(!has_inspected_browser_dictionary(id));
            assert_eq!(classify_app(&format!("{id}.fake")), AppClass::Unknown);
        }
    }
    #[test]
    fn editor_capture_is_explicit_and_never_grants_native_input() {
        for bundle in [
            "com.microsoft.VSCode",
            "com.todesktop.230313mzl4w4u92",
            "com.jetbrains.intellij.ce",
            "com.apple.dt.Xcode",
        ] {
            assert_ne!(classify_app(bundle), AppClass::Unknown, "{bundle}");
            assert_ne!(
                classify_app(bundle),
                AppClass::SupportedNative,
                "editor terminal input needs separate proof"
            );
            assert_eq!(
                private_state(bundle),
                PrivateState::NotApplicableSupportedNative
            );
        }
        for bundle in [
            "com.microsoft.VSCode.evil",
            "com.jetbrains.unknown",
            "org.example.Editor",
            "com.apple.dt.Xcode.unknown",
        ] {
            assert_eq!(classify_app(bundle), AppClass::Unknown);
        }
    }

    #[test]
    fn companion_browser_provenance_has_explicit_display_names_without_new_authority() {
        for (bundle, label) in [
            ("org.mozilla.firefox", "firefox.exe"),
            ("com.microsoft.edgemac.Dev", "msedge.exe"),
            ("org.chromium.Chromium", "chromium.exe"),
            ("com.vivaldi.Vivaldi", "vivaldi.exe"),
            ("com.operasoftware.Opera", "opera.exe"),
            ("company.thebrowser.Browser", "arc.exe"),
        ] {
            assert_eq!(wire_name(bundle), Some(label));
            assert_eq!(private_state(bundle), PrivateState::RequiresBrowserEvidence);
        }
        assert_eq!(wire_name("org.example.firefox"), None);
    }
    #[test]
    fn only_positive_native_producers_exempt_private_browser_evidence() {
        assert_eq!(
            private_state("com.apple.TextEdit"),
            PrivateState::NotApplicableSupportedNative
        );
        for bundle in [
            "com.apple.Safari",
            "com.google.Chrome",
            "org.mozilla.firefox",
        ] {
            assert_eq!(private_state(bundle), PrivateState::RequiresBrowserEvidence);
        }
        for bundle in [
            "org.example.Editor",
            "chrome.exe",
            "com.apple.TextEdit.evil",
            "",
        ] {
            assert_eq!(private_state(bundle), PrivateState::Unknown);
        }
    }

    #[test]
    fn explicit_aliases_and_normalized_custom_bundle_settings_match_exactly() {
        let blocked = vec![
            "systemsettings.exe".into(),
            "1password.exe".into(),
            "slack.exe".into(),
            "excel.exe".into(),
            "com.apple.textedit.exe".into(),
        ];
        for bundle in [
            "com.apple.systempreferences",
            "com.1password.1password",
            "com.tinyspeck.slackmacgap",
            "com.microsoft.Excel",
            "com.apple.TextEdit",
        ] {
            assert!(blocked_app(bundle, &blocked).is_some(), "{bundle}");
        }
        assert!(blocked_app("org.example.slack", &blocked).is_none());
        assert!(blocked_app("com.apple.textedit.evil", &blocked).is_none());
        assert!(blocked_app("com.apple.TextEdit", &[]).is_none());
    }

    #[test]
    fn sensitive_apps_are_never_supported_native_producers() {
        for bundle in [
            "com.apple.mail",
            "com.apple.Passwords",
            "com.microsoft.teams2",
            "com.bitwarden.desktop",
            "com.apple.SecurityAgent",
        ] {
            assert_eq!(classify_app(bundle), AppClass::Blocked);
            assert_eq!(private_state(bundle), PrivateState::Unknown);
        }
    }
}
