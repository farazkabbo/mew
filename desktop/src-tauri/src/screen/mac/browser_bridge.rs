//! Bind extension window identities to native process launches and unique Quartz windows.
//! Browser IDs are never treated as CGWindowIDs. No metadata from this module alone grants
//! screen capture: callers still run the existing focus, password, call and redaction policy.
use super::{capture_session, pipeline::Target, runtime, target};
use crate::{browser_companion_protocol as wire, browser_companion_server as broker};
use std::sync::{atomic::Ordering, mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

#[derive(Clone)]
struct Binding {
    connection: String,
    profile: String,
    target: Target,
    window: wire::Window,
    // An account-bound prior foreground mapping is needed for new display capture authority.
    account: Option<[u8; 32]>,
}
pub struct Bridge {
    pub server: Arc<broker::Server>,
    bindings: Mutex<Vec<Binding>>,
}
#[path = "browser_source.rs"]
mod source;
pub(crate) use source::{capture_source, refresh_source, refresh_source_before, CapturedSource};
#[path = "browser_display.rs"]
mod display;
pub(crate) use display::{
    capture_display_source, display_candidates, display_capture_probe, display_stored_probe,
    refresh_display_source, DisplaySourceUse,
};

pub fn setup(app: &AppHandle) -> Result<(), String> {
    let server = broker::start().map_err(|_| "Couldn't start the local browser companion.")?;
    if !app.manage(Bridge {
        server,
        bindings: Mutex::new(Vec::new()),
    }) {
        return Err("Browser companion already initialized.".into());
    }
    Ok(())
}
fn live(app: &AppHandle, generation: u64) -> bool {
    runtime::of(app).is_ok_and(|r| {
        let (config, reset) = r.snapshot();
        !reset
            && config.is_on()
            && !config.paused
            && r.generation.load(Ordering::Acquire) == generation
    })
}
fn on_main(
    app: &AppHandle,
    expected: &Target,
    generation: u64,
    retained: bool,
    browser: Option<wire::Window>,
    deadline: Instant,
) -> bool {
    let expected = expected.clone();
    let handle = app.clone();
    let (tx, rx) = mpsc::sync_channel(1);
    let deadline = deadline.min(Instant::now() + Duration::from_millis(450));
    if app
        .run_on_main_thread(move || {
            let valid = Instant::now() < deadline
                && live(&handle, generation)
                && browser.as_ref().is_none_or(|window| {
                    target::visible_windows()
                        .is_some_and(|windows| unique_mapping(window, &expected, &windows))
                })
                && (capture_session::target_is_current_main(&handle, &expected, generation)
                    || retained
                        && capture_session::stored_target_current_main(
                            &handle, &expected, generation,
                        ));
            let _ = tx.send(valid);
        })
        .is_err()
    {
        return false;
    }
    rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .unwrap_or(false)
}
fn bounds_match(window: &wire::Window, bounds: target::Rect) -> bool {
    // WebExtension windows use global top-left logical pixels. Permit integer rounding only;
    // never scale Retina coordinates or use the browser's ID as an OS window handle.
    [
        window.left - bounds.x,
        window.top - bounds.y,
        window.width - bounds.width,
        window.height - bounds.height,
    ]
    .iter()
    .all(|delta| delta.is_finite() && delta.abs() <= 1.)
}
/// Rounding tolerance must also be applied to the whole native inventory. Two almost
/// coincident windows are just as ambiguous as two exactly coincident windows.
pub(crate) fn unique_mapping(
    window: &wire::Window,
    expected: &Target,
    windows: &[target::WindowSnapshot],
) -> bool {
    let mut candidates = windows.iter().filter(|w| {
        w.pid == expected.process.pid && w.layer == 0 && bounds_match(window, w.bounds)
    });
    candidates
        .next()
        .is_some_and(|w| w.id == expected.window_id && w.bounds == expected.quartz_points)
        && candidates.next().is_none()
}
const MAX_PROFILES: usize = 8;
/// Stable, bounded identity set. Duplicate profile connections are ambiguous during reconnect.
fn profiles(
    connections: &[broker::ConnectionStatus],
    expected: &Target,
) -> Option<Vec<(String, String)>> {
    let mut profiles: Vec<_> = connections
        .iter()
        .filter(|c| {
            c.trusted
                && c.browser_pid == expected.process.pid
                && c.browser_identifier == expected.process.bundle_id
        })
        .map(|c| (c.connection_id.clone(), c.profile_id.clone()))
        .collect();
    profiles.sort();
    if profiles.is_empty()
        || profiles.len() > MAX_PROFILES
        || profiles.windows(2).any(|p| p[0].0 == p[1].0)
        || profiles
            .iter()
            .enumerate()
            .any(|(i, p)| profiles[..i].iter().any(|q| p.1 == q.1))
    {
        return None;
    }
    Some(profiles)
}
fn source_scope(window: &wire::Window) -> broker::Target {
    broker::Target {
        window_id: Some(window.id),
        tab_id: Some(window.tab.id),
        document_id: Some(window.tab.document_id.clone()),
        ..Default::default()
    }
}
fn same_source(before: &wire::Window, after: &wire::Window) -> bool {
    before.id == after.id
        && before.tab.id == after.tab.id
        && before.tab.document_id == after.tab.document_id
        && before.tab.url == after.tab.url
}
/// Pure orchestration shared with synthetic tests: read every profile or refresh one exact
/// prior mapping, never fall back from a failed retained binding to another profile.
fn probe_profiles(
    profiles: &[(String, String)],
    expected: &Target,
    retained: Option<&Binding>,
    deadline: Instant,
    mut current: impl FnMut() -> bool,
    mut request: impl FnMut(&str, broker::Target, Instant) -> Option<wire::Response>,
) -> Option<(String, String, wire::Window)> {
    let valid = |current: &mut dyn FnMut() -> bool| Instant::now() < deadline && current();
    if let Some(binding) = retained {
        if !profiles
            .iter()
            .any(|p| p.0 == binding.connection && p.1 == binding.profile)
            || !valid(&mut current)
        {
            return None;
        }
        let response = request(&binding.connection, source_scope(&binding.window), deadline)?;
        let window = response
            .window
            .filter(|_| response.status == wire::Status::Ok)?;
        return (!window.incognito
            && bounds_match(&window, expected.quartz_points)
            && same_source(&binding.window, &window)
            && valid(&mut current))
        .then(|| (binding.connection.clone(), binding.profile.clone(), window));
    }
    let mut selected = None;
    for (connection, profile) in profiles {
        if !valid(&mut current) {
            return None;
        }
        let response = request(connection, broker::Target::default(), deadline)?;
        if !valid(&mut current) {
            return None;
        }
        if response.status == wire::Status::Error {
            if matches!(
                response.error,
                Some(wire::ErrorCode::Unfocused | wire::ErrorCode::Private)
            ) {
                continue;
            }
            return None;
        }
        let window = response.window?;
        if window.incognito || !window.focused || !bounds_match(&window, expected.quartz_points) {
            continue;
        }
        if selected.is_some() {
            return None;
        }
        selected = Some((connection.clone(), profile.clone(), window));
    }
    let (connection, profile, before) = selected?;
    // Earlier replies must not survive a tab/document change while siblings were queried.
    if !valid(&mut current) {
        return None;
    }
    let response = request(&connection, source_scope(&before), deadline)?;
    let window = response
        .window
        .filter(|_| response.status == wire::Status::Ok)?;
    (!window.incognito
        && window.focused
        && bounds_match(&window, expected.quartz_points)
        && same_source(&before, &window)
        && valid(&mut current))
    .then_some((connection, profile, window))
}
/// Worker only. Fresh focused probes select one exact profile/window. Retained operations
/// refresh their prior connection/profile/launch/window/tab/document and cannot discover another.
pub fn probe(
    app: &AppHandle,
    expected: &Target,
    generation: u64,
    retained: bool,
) -> Option<wire::Window> {
    let deadline = Instant::now() + Duration::from_secs(2);
    if objc2::MainThreadMarker::new().is_some()
        || !live(app, generation)
        || !on_main(app, expected, generation, retained, None, deadline)
    {
        return None;
    }
    let account_before = super::service_call::credential_stamp(app).ok();
    let bridge = app.try_state::<Bridge>()?;
    let connections = profiles(&bridge.server.status(), expected)?;
    let previous = if retained {
        let bindings = bridge.bindings.lock().ok()?;
        let mut found = bindings
            .iter()
            .filter(|b| b.target == *expected && b.account == account_before);
        let binding = found.next()?.clone();
        if found.next().is_some() {
            return None;
        }
        Some(binding)
    } else {
        None
    };
    let current = || {
        live(app, generation)
            && Instant::now() < deadline
            && super::service_call::credential_stamp(app).ok() == account_before
            && profiles(&bridge.server.status(), expected).as_ref() == Some(&connections)
    };
    let (connection, profile, window) = probe_profiles(
        &connections,
        expected,
        previous.as_ref(),
        deadline,
        current,
        |connection, scope, deadline| {
            bridge
                .server
                .request_before(
                    connection,
                    generation,
                    wire::Operation::Probe,
                    scope,
                    deadline,
                )
                .ok()
        },
    )?;
    if !on_main(
        app,
        expected,
        generation,
        retained,
        Some(window.clone()),
        deadline,
    ) || !current()
    {
        return None;
    }
    let mut bindings = bridge.bindings.lock().ok()?;
    // A native window has one owning profile; replace stale prior-profile hints too.
    bindings.retain(|b| {
        b.target.process != expected.process || b.target.window_id != expected.window_id
    });
    if bindings.len() >= super::display_policy::MAX_SOURCES {
        bindings.remove(0);
    }
    bindings.push(Binding {
        connection,
        profile,
        target: expected.clone(),
        window: window.clone(),
        account: account_before,
    });
    Some(window)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn browser_geometry_is_logical_and_only_rounding_is_tolerated() {
        let mut w = wire::Window {
            id: 99,
            focused: true,
            incognito: false,
            left: -1440.,
            top: 20.,
            width: 1000.,
            height: 800.,
            tab: wire::Tab {
                id: 3,
                url: String::new(),
                title: String::new(),
                document_id: "1".repeat(32),
            },
        };
        let b = target::Rect::new(-1440., 20., 1000., 800.).unwrap();
        assert!(bounds_match(&w, b));
        w.left += 1.;
        assert!(bounds_match(&w, b));
        w.left += 1.;
        assert!(!bounds_match(&w, b));
        w.left = -2880.;
        w.width = 2000.;
        assert!(!bounds_match(&w, b));
        w.left = -1440.;
        w.width = 1000.;
        let expected = Target {
            window_id: 4,
            process: super::super::privacy::ProcessIdentity {
                pid: 42,
                bundle_id: "org.mozilla.firefox".into(),
                launch_time_bits: 1f64.to_bits(),
            },
            quartz_points: b,
        };
        let first = target::WindowSnapshot {
            id: 4,
            pid: 42,
            bounds: b,
            layer: 0,
            alpha: None,
        };
        assert!(unique_mapping(&w, &expected, std::slice::from_ref(&first)));
        let second = target::WindowSnapshot {
            id: 5,
            bounds: target::Rect::new(b.x + 0.5, b.y, b.width, b.height).unwrap(),
            ..first.clone()
        };
        assert!(!unique_mapping(&w, &expected, &[first, second]));
        w.left = f64::NAN;
        assert!(!bounds_match(&w, b));
    }
    fn profile_target() -> Target {
        Target {
            window_id: 7,
            process: super::super::privacy::ProcessIdentity {
                pid: 42,
                bundle_id: "com.google.Chrome".into(),
                launch_time_bits: 123_f64.to_bits(),
            },
            quartz_points: target::Rect::new(0., 0., 800., 600.).unwrap(),
        }
    }
    fn profile_window() -> wire::Window {
        wire::Window {
            id: 30,
            focused: true,
            incognito: false,
            left: 0.,
            top: 0.,
            width: 800.,
            height: 600.,
            tab: wire::Tab {
                id: 8,
                url: "https://example.com/lesson".into(),
                title: "Lesson".into(),
                document_id: "1".repeat(32),
            },
        }
    }
    fn profile_response(
        window: Option<wire::Window>,
        error: Option<wire::ErrorCode>,
    ) -> wire::Response {
        wire::Response {
            version: 1,
            nonce: "1".repeat(32),
            generation: 1,
            sequence: 1,
            profile_id: "2".repeat(32),
            status: if error.is_some() {
                wire::Status::Error
            } else {
                wire::Status::Ok
            },
            window,
            media: None,
            discovered: None,
            error,
        }
    }
    fn two_profiles() -> Vec<(String, String)> {
        vec![
            ("first".into(), "1".repeat(32)),
            ("second".into(), "2".repeat(32)),
        ]
    }
    #[test]
    fn focused_probe_selects_one_profile_and_rechecks_exact_source_after_siblings() {
        for sibling in [wire::ErrorCode::Unfocused, wire::ErrorCode::Private] {
            let mut calls = vec![];
            let deadline = Instant::now() + Duration::from_secs(1);
            let result = probe_profiles(
                &two_profiles(),
                &profile_target(),
                None,
                deadline,
                || true,
                |connection, scope, actual_deadline| {
                    assert_eq!(deadline, actual_deadline);
                    calls.push((
                        connection.to_owned(),
                        scope.window_id,
                        scope.tab_id,
                        scope.document_id,
                    ));
                    Some(if connection == "second" {
                        profile_response(None, Some(sibling))
                    } else {
                        profile_response(Some(profile_window()), None)
                    })
                },
            )
            .unwrap();
            assert_eq!(result.0, "first");
            assert_eq!(
                calls,
                vec![
                    ("first".into(), None, None, None),
                    ("second".into(), None, None, None),
                    ("first".into(), Some(30), Some(8), Some("1".repeat(32)))
                ]
            );
        }
    }
    #[test]
    fn focused_probe_refuses_two_matches_and_unknown_or_failed_sibling_evidence() {
        for mode in 0..4 {
            let mut calls = 0;
            let result = probe_profiles(
                &two_profiles(),
                &profile_target(),
                None,
                Instant::now() + Duration::from_secs(1),
                || true,
                |connection, _, _| {
                    calls += 1;
                    if connection == "first" {
                        return Some(profile_response(Some(profile_window()), None));
                    }
                    match mode {
                        0 => Some(profile_response(Some(profile_window()), None)),
                        1 => Some(profile_response(None, Some(wire::ErrorCode::Changed))),
                        2 => Some(profile_response(None, Some(wire::ErrorCode::Unavailable))),
                        _ => None,
                    }
                },
            );
            assert!(result.is_none());
            assert_eq!(calls, 2);
        }
    }
    #[test]
    fn focused_probe_rejects_changed_document_private_window_geometry_or_focus_on_refresh() {
        for mode in 0..5 {
            let mut calls = 0;
            assert!(probe_profiles(
                &two_profiles(),
                &profile_target(),
                None,
                Instant::now() + Duration::from_secs(1),
                || true,
                |connection, _, _| {
                    calls += 1;
                    if connection == "second" {
                        return Some(profile_response(None, Some(wire::ErrorCode::Unfocused)));
                    }
                    let mut window = profile_window();
                    if calls == 3 {
                        match mode {
                            0 => window.tab.document_id = "3".repeat(32),
                            1 => window.incognito = true,
                            2 => window.left += 2.,
                            3 => window.focused = false,
                            _ => window.tab.url = "https://example.com/changed".into(),
                        }
                    }
                    Some(profile_response(Some(window), None))
                }
            )
            .is_none());
        }
    }
    #[test]
    fn profile_probe_cancellation_and_absolute_deadline_stop_subsequent_dispatch() {
        let alive = std::cell::Cell::new(true);
        let mut calls = 0;
        assert!(probe_profiles(
            &two_profiles(),
            &profile_target(),
            None,
            Instant::now() + Duration::from_secs(1),
            || alive.get(),
            |_, _, _| {
                calls += 1;
                alive.set(false);
                Some(profile_response(Some(profile_window()), None))
            }
        )
        .is_none());
        assert_eq!(calls, 1);
        assert!(probe_profiles(
            &two_profiles(),
            &profile_target(),
            None,
            Instant::now(),
            || true,
            |_, _, _| panic!("expired operation must not dispatch")
        )
        .is_none());
    }
    #[test]
    fn retained_probe_uses_only_exact_profile_and_never_falls_back_after_failure() {
        let source = profile_target();
        let binding = Binding {
            connection: "second".into(),
            profile: "2".repeat(32),
            target: source.clone(),
            window: profile_window(),
            account: Some([1; 32]),
        };
        let mut calls = vec![];
        let result = probe_profiles(
            &two_profiles(),
            &source,
            Some(&binding),
            Instant::now() + Duration::from_secs(1),
            || true,
            |connection, scope, _| {
                calls.push(connection.to_owned());
                assert_eq!(scope.document_id, Some("1".repeat(32)));
                let mut window = profile_window();
                window.focused = false;
                Some(profile_response(Some(window), None))
            },
        )
        .unwrap();
        assert_eq!(calls, vec!["second"]);
        assert!(!result.2.focused);
        assert!(probe_profiles(
            &two_profiles(),
            &source,
            Some(&binding),
            Instant::now() + Duration::from_secs(1),
            || true,
            |_, _, _| None
        )
        .is_none());
        let mut wrong_profile = binding.clone();
        wrong_profile.profile = "3".repeat(32);
        assert!(probe_profiles(
            &two_profiles(),
            &source,
            Some(&wrong_profile),
            Instant::now() + Duration::from_secs(1),
            || true,
            |_, _, _| panic!("profile changed")
        )
        .is_none());
    }
    #[test]
    fn profile_inventory_is_bounded_stable_and_excludes_other_native_processes() {
        let source = profile_target();
        let first = broker::ConnectionStatus {
            connection_id: "first".into(),
            profile_id: "1".repeat(32),
            browser_pid: 42,
            browser_identifier: "com.google.Chrome".into(),
            trusted: true,
        };
        let mut second = first.clone();
        second.connection_id = "second".into();
        second.profile_id = "2".repeat(32);
        let baseline = profiles(&[first.clone(), second.clone()], &source).unwrap();
        assert_eq!(
            profiles(&[second.clone(), first.clone()], &source),
            Some(baseline.clone())
        );
        let mut changed = second.clone();
        changed.trusted = false;
        assert_ne!(
            profiles(&[first.clone(), changed], &source),
            Some(baseline.clone())
        );
        changed = second.clone();
        changed.profile_id = "3".repeat(32);
        assert_ne!(
            profiles(&[first.clone(), changed], &source),
            Some(baseline.clone())
        );
        changed = second.clone();
        changed.connection_id = "replacement".into();
        assert_ne!(profiles(&[first.clone(), changed], &source), Some(baseline));
        changed = second.clone();
        changed.browser_pid = 43;
        assert_eq!(
            profiles(&[first.clone(), changed], &source).unwrap().len(),
            1
        );
        changed = second;
        changed.profile_id = first.profile_id.clone();
        assert!(profiles(&[first.clone(), changed], &source).is_none());
        assert!(profiles(&[first.clone(), first.clone()], &source).is_none());
        let overflow: Vec<_> = (0..=MAX_PROFILES)
            .map(|i| broker::ConnectionStatus {
                connection_id: i.to_string(),
                profile_id: format!("{i:032x}"),
                ..first.clone()
            })
            .collect();
        assert!(profiles(&overflow, &source).is_none());
    }
}

/// Native-only connection lookup. A remote/model cannot supply this authority.
pub fn bound_connection(app: &AppHandle, expected: &Target) -> Option<String> {
    let bridge = app.try_state::<Bridge>()?;
    let bindings = bridge.bindings.lock().ok()?;
    let binding = bindings.iter().find(|b| b.target == *expected)?;
    bridge
        .server
        .status()
        .iter()
        .any(|c| {
            c.trusted
                && c.connection_id == binding.connection
                && c.profile_id == binding.profile
                && c.browser_pid == expected.process.pid
                && c.browser_identifier == expected.process.bundle_id
        })
        .then(|| binding.connection.clone())
}
/// Worker-side discovery, with AppKit and AX reads dispatched to the main queue.
pub fn focused_target(app: &AppHandle) -> Option<Target> {
    if objc2::MainThreadMarker::new().is_some() {
        return None;
    }
    let handle = app.clone();
    let (tx, rx) = mpsc::sync_channel(1);
    let deadline = Instant::now() + Duration::from_millis(450);
    app.run_on_main_thread(move || {
        let result = (|| {
            let process = super::privacy::frontmost_process_identity()?;
            let identity = target::AppIdentity {
                pid: process.pid,
                bundle_id: Some(process.bundle_id.clone()),
            };
            let window = target::frontmost_window_candidate(&identity)?;
            let windows = target::visible_windows()?;
            if windows
                .iter()
                .filter(|w| w.pid == process.pid && w.layer == 0 && w.bounds == window.bounds)
                .count()
                != 1
                || !capture_session::binding::focused_window_matches(process.pid, window.bounds)
                || super::privacy::frontmost_process_identity().as_ref() != Some(&process)
                || Instant::now() >= deadline
            {
                return None;
            }
            let _ = handle;
            Some(Target {
                window_id: window.id,
                process,
                quartz_points: window.bounds,
            })
        })();
        let _ = tx.send(result);
    })
    .ok()?;
    rx.recv_timeout(Duration::from_millis(450)).ok().flatten()
}
#[derive(serde::Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum SettingsAction {
    Status,
    Install {
        browser: crate::browser_companion_install::Browser,
    },
    Uninstall {
        browser: crate::browser_companion_install::Browser,
    },
    Approve {
        id: String,
    },
    Revoke {
        id: String,
    },
}
#[tauri::command]
pub fn mac_browser_companion(
    window: tauri::Webview,
    action: SettingsAction,
) -> Result<serde_json::Value, String> {
    super::settings::require_settings_window(&window)?;
    let app = window.app_handle();
    let bridge = app
        .try_state::<Bridge>()
        .ok_or("Browser companion is unavailable. Restart Neb to retry.")?;
    match action {
        SettingsAction::Status => {},
        SettingsAction::Install { browser } => crate::browser_companion_install::set(browser, true).map_err(|_| "Couldn't install the browser host. Run Neb from its installed app bundle and check the guide.")?,
        SettingsAction::Uninstall { browser } => crate::browser_companion_install::set(browser, false).map_err(|_| "Couldn't remove this browser host registration.")?,
        SettingsAction::Approve { id } => bridge.server.approve(&id).map_err(|_| "Couldn't approve this browser profile.")?,
        SettingsAction::Revoke { id } => bridge.server.revoke_pairing(&id).map_err(|_| "Couldn't revoke this browser profile.")?,
    }
    Ok(
        serde_json::json!({ "pending": bridge.server.pending(), "connections": bridge.server.status(), "pairings": bridge.server.pairings(), "safari": bridge.server.safari_status() }),
    )
}

/// Optional website playback metadata for an already authorized capture target. The panel's
/// media permission is not reused as capture authority, and provider content stays unchanged.
pub(crate) fn playback(
    app: &AppHandle,
    expected: &Target,
    generation: u64,
    retained: bool,
) -> Option<super::media::PlaybackSnapshot> {
    let window = probe(app, expected, generation, retained)?;
    let connection = bound_connection(app, expected)?;
    let bridge = app.try_state::<Bridge>()?;
    let response = bridge
        .server
        .request(
            &connection,
            generation,
            wire::Operation::Media,
            broker::Target {
                window_id: Some(window.id),
                tab_id: Some(window.tab.id),
                document_id: Some(window.tab.document_id.clone()),
                ..Default::default()
            },
        )
        .ok()?;
    if response.status != wire::Status::Ok {
        return None;
    }
    let returned = response.window?;
    if !on_main(
        app,
        expected,
        generation,
        retained,
        Some(returned.clone()),
        Instant::now() + Duration::from_millis(450),
    ) {
        return None;
    }
    if !bounds_match(&returned, expected.quartz_points) || returned.tab.url != window.tab.url {
        return None;
    }
    let media = response.media?;
    Some(super::media::PlaybackSnapshot {
        playing: media.playing,
        position_sec: Some(media.position_sec.floor() as u32),
        source_url: crate::screen::source::sanitize_url(&returned.tab.url)?.to_string(),
        binding: Some(super::media::PlaybackBinding {
            connection,
            window: returned.id,
            tab: returned.tab.id,
            document: returned.tab.document_id,
            media: media.id,
        }),
    })
}
