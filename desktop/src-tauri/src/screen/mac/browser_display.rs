//! Prior native-mapped browser evidence for explicit display capture or retained metadata.
//! This authority never discovers arbitrary background tabs, dispatches controls or captures
//! pixels. The caller still runs the ordinary capture/call/redaction and account/session gates.
use super::*;
use crate::screen::mac::service_call;

/// Metadata-only display replies may be unfocused. They still belong to exactly the prior
/// native-mapped browser window, active tab and document, never an arbitrary background tab.
fn display_reply_matches(before: &wire::Window, after: &wire::Window, expected: &Target) -> bool {
    !before.incognito
        && !after.incognito
        && before.id == after.id
        && before.tab.id == after.tab.id
        && before.tab.document_id == after.tab.document_id
        && before.tab.url == after.tab.url
        && crate::screen::source::sanitize_url(&after.tab.url).is_some()
        && bounds_match(before, expected.quartz_points)
        && bounds_match(after, expected.quartz_points)
}
#[derive(Clone, Copy)]
pub(crate) enum DisplaySourceUse {
    Capture,
    StoredMetadata,
}

/// Cached prior native mappings are candidate hints only. No profile approval, focus,
/// private-window status or account evidence is inferred from this list.
pub(crate) fn display_candidates(app: &AppHandle) -> Vec<Target> {
    let Some(bridge) = app.try_state::<Bridge>() else {
        return Vec::new();
    };
    let Ok(bindings) = bridge.bindings.lock() else {
        return Vec::new();
    };
    bindings
        .iter()
        .filter(|binding| binding.account.is_some() && !binding.window.incognito)
        .map(|binding| binding.target.clone())
        .collect()
}
fn display_on_main(
    app: &AppHandle,
    primary: &Target,
    expected: &Target,
    generation: u64,
    purpose: DisplaySourceUse,
    browser: Option<wire::Window>,
    deadline: Instant,
) -> bool {
    let primary = primary.clone();
    let expected = expected.clone();
    let handle = app.clone();
    let deadline = deadline.min(Instant::now() + Duration::from_millis(450));
    let (tx, rx) = mpsc::sync_channel(1);
    if app
        .run_on_main_thread(move || {
            if Instant::now() >= deadline {
                let _ = tx.send(false);
                return;
            }
            let primary_current = match purpose {
                DisplaySourceUse::Capture => capture_session::display_capture_target_current_main(
                    &handle, &primary, &expected, generation,
                ),
                DisplaySourceUse::StoredMetadata => {
                    capture_session::display_stored_target_current_main(
                        &handle, &primary, &expected, generation,
                    )
                }
            };
            let valid = Instant::now() < deadline
                && live(&handle, generation)
                && primary_current
                && browser.as_ref().is_none_or(|window| {
                    target::visible_windows()
                        .is_some_and(|windows| unique_mapping(window, &expected, &windows))
                })
                && Instant::now() < deadline;
            let _ = tx.send(valid);
        })
        .is_err()
    {
        return false;
    }
    rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .unwrap_or(false)
}
fn connection_matches(connection: &broker::ConnectionStatus, binding: &Binding) -> bool {
    connection.trusted
        && connection.connection_id == binding.connection
        && connection.profile_id == binding.profile
        && connection.browser_pid == binding.target.process.pid
        && connection.browser_identifier == binding.target.process.bundle_id
}
fn display_binding_matches(binding: &Binding, expected: &Target, account: &[u8; 32]) -> bool {
    binding.target == *expected
        && binding.account.as_ref() == Some(account)
        && !binding.window.incognito
}
fn bound_connection_matches(connections: &[broker::ConnectionStatus], binding: &Binding) -> bool {
    // A sibling profile does not revoke an exact prior mapping. Duplicate matches still refuse.
    let mut matching = connections
        .iter()
        .filter(|c| connection_matches(c, binding));
    matching.next().is_some() && matching.next().is_none()
}

/// Copy one unambiguous prior native binding, then verify that exact immutable source.
/// This does not discover a background tab or grant any pixel acquisition authority.
pub(crate) fn capture_display_source(
    app: &AppHandle,
    primary: &Target,
    expected: &Target,
    generation: u64,
    deadline: Instant,
    current: &dyn Fn() -> bool,
) -> Option<CapturedSource> {
    if objc2::MainThreadMarker::new().is_some()
        || !current()
        || !live(app, generation)
        || Instant::now() >= deadline
    {
        return None;
    }
    let source = pin_display_source(app, expected, generation)?;
    refresh_display_source(
        app,
        &source,
        primary,
        expected,
        generation,
        DisplaySourceUse::Capture,
        deadline,
        current,
    )?;
    Some(source)
}

fn pin_display_source(
    app: &AppHandle,
    expected: &Target,
    generation: u64,
) -> Option<CapturedSource> {
    let account = service_call::credential_stamp(app).ok()?;
    let bridge = app.try_state::<Bridge>()?;
    let bindings = bridge.bindings.lock().ok()?;
    let mut matching = bindings
        .iter()
        .filter(|binding| display_binding_matches(binding, expected, &account));
    let binding = matching.next()?.clone();
    if matching.next().is_some() {
        return None;
    }
    Some(CapturedSource {
        binding,
        generation,
    })
}

/// Refresh only the frame-owned profile/window/tab/document. Mutable discovery bindings
/// are never consulted, so a new mapping cannot retarget this source's saved pixels.
#[allow(clippy::too_many_arguments)]
pub(crate) fn refresh_display_source(
    app: &AppHandle,
    source: &CapturedSource,
    primary: &Target,
    expected: &Target,
    generation: u64,
    purpose: DisplaySourceUse,
    deadline: Instant,
    current: &dyn Fn() -> bool,
) -> Option<wire::Window> {
    if objc2::MainThreadMarker::new().is_some() || Instant::now() >= deadline {
        return None;
    }
    let bridge = app.try_state::<Bridge>()?;
    let binding = &source.binding;
    let valid = || {
        Instant::now() < deadline
            && current()
            && live(app, generation)
            && source.matches(
                expected,
                generation,
                service_call::credential_stamp(app).ok(),
                &binding.window,
            )
            && bound_connection_matches(&bridge.server.status(), binding)
    };
    if !valid()
        || !display_on_main(app, primary, expected, generation, purpose, None, deadline)
        || !valid()
    {
        return None;
    }
    let reply = bridge
        .server
        .request_before(
            &binding.connection,
            generation,
            wire::Operation::Probe,
            source_scope(&binding.window),
            deadline,
        )
        .ok()?;
    let window = reply.window.filter(|_| reply.status == wire::Status::Ok)?;
    if !source.matches(
        expected,
        generation,
        service_call::credential_stamp(app).ok(),
        &window,
    ) || !display_reply_matches(&binding.window, &window, expected)
        || !valid()
        || !display_on_main(
            app,
            primary,
            expected,
            generation,
            purpose,
            Some(window.clone()),
            deadline,
        )
        || !valid()
    {
        return None;
    }
    Some(window)
}

fn display_probe(
    app: &AppHandle,
    primary: &Target,
    expected: &Target,
    generation: u64,
    purpose: DisplaySourceUse,
    deadline: Instant,
    current: &dyn Fn() -> bool,
) -> bool {
    // Existing policy callers have no frame provenance. They still pin a single binding for
    // this check; retained frame callers use refresh_display_source with their owned source.
    if matches!(purpose, DisplaySourceUse::Capture) {
        return capture_display_source(app, primary, expected, generation, deadline, current)
            .is_some();
    }
    if objc2::MainThreadMarker::new().is_some() || !current() || Instant::now() >= deadline {
        return false;
    }
    let Some(source) = pin_display_source(app, expected, generation) else {
        return false;
    };
    refresh_display_source(
        app, &source, primary, expected, generation, purpose, deadline, current,
    )
    .is_some()
}
/// Fresh read-only normal/private evidence for an explicitly opted-in display capture. This
/// cannot discover an unmapped browser window and cannot substitute a retained Card grant.
pub(crate) fn display_capture_probe(
    app: &AppHandle,
    primary: &Target,
    expected: &Target,
    generation: u64,
    deadline: Instant,
    current: &dyn Fn() -> bool,
) -> bool {
    display_probe(
        app,
        primary,
        expected,
        generation,
        DisplaySourceUse::Capture,
        deadline,
        current,
    )
}
/// Read-only revalidation after a native owner has already verified its exact retained frame.
/// It has no path to the pixel acquisition pipeline and never grants new capture authority.
pub(crate) fn display_stored_probe(
    app: &AppHandle,
    primary: &Target,
    expected: &Target,
    generation: u64,
    deadline: Instant,
    current: &dyn Fn() -> bool,
) -> bool {
    display_probe(
        app,
        primary,
        expected,
        generation,
        DisplaySourceUse::StoredMetadata,
        deadline,
        current,
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn display_reply_may_be_unfocused_but_cannot_change_source_or_be_private() {
        let source = Target {
            window_id: 7,
            process: crate::screen::mac::privacy::ProcessIdentity {
                pid: 42,
                bundle_id: "org.mozilla.firefox".into(),
                launch_time_bits: 123_f64.to_bits(),
            },
            quartz_points: target::Rect::new(0., 0., 800., 600.).unwrap(),
        };
        let before = wire::Window {
            id: 3,
            focused: true,
            incognito: false,
            left: 0.,
            top: 0.,
            width: 800.,
            height: 600.,
            tab: wire::Tab {
                id: 4,
                url: "https://example.com/lesson".into(),
                title: "Test".into(),
                document_id: "1".repeat(32),
            },
        };
        let mut after = before.clone();
        after.focused = false;
        assert!(display_reply_matches(&before, &after, &source));
        for changed in 0..6 {
            let mut other = after.clone();
            match changed {
                0 => other.incognito = true,
                1 => other.tab.document_id = "2".repeat(32),
                2 => other.tab.id += 1,
                3 => other.id += 1,
                4 => other.tab.url = "https://example.com/other".into(),
                _ => other.left += 2.,
            }
            assert!(!display_reply_matches(&before, &other, &source));
        }
    }
    #[test]
    fn display_binding_requires_exact_profile_but_allows_other_approved_profiles() {
        let source = Target {
            window_id: 7,
            process: crate::screen::mac::privacy::ProcessIdentity {
                pid: 42,
                bundle_id: "org.mozilla.firefox".into(),
                launch_time_bits: 123_f64.to_bits(),
            },
            quartz_points: target::Rect::new(0., 0., 800., 600.).unwrap(),
        };
        let binding = Binding {
            connection: "connection".into(),
            profile: "1".repeat(32),
            target: source.clone(),
            account: Some([1; 32]),
            window: wire::Window {
                id: 3,
                focused: true,
                incognito: false,
                left: 0.,
                top: 0.,
                width: 800.,
                height: 600.,
                tab: wire::Tab {
                    id: 4,
                    url: "https://example.com/lesson".into(),
                    title: "Test".into(),
                    document_id: "1".repeat(32),
                },
            },
        };
        let captured = CapturedSource {
            binding: binding.clone(),
            generation: 7,
        };
        let mut unfocused = binding.window.clone();
        unfocused.focused = false;
        assert!(captured.matches(&source, 7, Some([1; 32]), &unfocused));
        // Later mutable discoveries cannot replace the captured document or account.
        let mut replacement = binding.clone();
        replacement.window.tab.document_id = "2".repeat(32);
        assert!(!captured.matches(&source, 7, Some([1; 32]), &replacement.window));
        assert!(!captured.matches(&source, 7, Some([2; 32]), &unfocused));
        assert!(!captured.matches(&source, 8, Some([1; 32]), &unfocused));
        let mut relaunched = source.clone();
        relaunched.process.launch_time_bits += 1;
        assert!(!captured.matches(&relaunched, 7, Some([1; 32]), &unfocused));
        assert!(display_binding_matches(&binding, &source, &[1; 32]));
        assert!(!display_binding_matches(&binding, &source, &[2; 32]));
        let mut changed = source.clone();
        changed.process.launch_time_bits = 456_f64.to_bits();
        assert!(!display_binding_matches(&binding, &changed, &[1; 32]));
        changed = source.clone();
        changed.window_id += 1;
        assert!(!display_binding_matches(&binding, &changed, &[1; 32]));
        let mut missing = binding.clone();
        missing.account = None;
        assert!(!display_binding_matches(&missing, &source, &[1; 32]));
        let profile = broker::ConnectionStatus {
            connection_id: binding.connection.clone(),
            browser_pid: source.process.pid,
            browser_identifier: source.process.bundle_id.clone(),
            profile_id: "1".repeat(32),
            trusted: true,
        };
        assert!(bound_connection_matches(
            std::slice::from_ref(&profile),
            &binding
        ));
        assert!(!bound_connection_matches(&[], &binding));
        let mut other = profile.clone();
        other.connection_id = "replacement".into();
        assert!(!bound_connection_matches(
            std::slice::from_ref(&other),
            &binding
        ));
        other.profile_id = "2".repeat(32);
        assert!(bound_connection_matches(
            &[profile.clone(), other],
            &binding
        ));
        let mut changed_profile = profile.clone();
        changed_profile.profile_id = "3".repeat(32);
        assert!(!bound_connection_matches(&[changed_profile], &binding));
        assert!(!bound_connection_matches(
            &[profile.clone(), profile.clone()],
            &binding
        ));
        let mut revoked = profile;
        revoked.trusted = false;
        assert!(!bound_connection_matches(&[revoked], &binding));
    }
}
