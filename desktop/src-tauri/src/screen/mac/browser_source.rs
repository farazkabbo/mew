//! Frame-owned browser provenance. Mutable discovery bindings never retarget saved pixels.
use super::*;
use crate::screen::mac::service_call;
/// Immutable browser provenance owned by one captured frame, never read back from the
/// mutable discovery cache. It carries no renderer/model-provided authority.
#[derive(Clone)]
pub(crate) struct CapturedSource {
    pub(super) binding: Binding,
    pub(super) generation: u64,
}
impl CapturedSource {
    /// A later title from the same document is still not the captured title.
    pub(crate) fn captured_title(&self, fresh: &wire::Window) -> Option<String> {
        (!fresh.incognito
            && same_source(&self.binding.window, fresh)
            && self.binding.window.tab.title == fresh.tab.title)
            .then(|| self.binding.window.tab.title.clone())
    }

    pub(super) fn matches(
        &self,
        target: &Target,
        generation: u64,
        account: Option<[u8; 32]>,
        window: &wire::Window,
    ) -> bool {
        self.generation == generation
            && self.binding.target == *target
            && self.binding.account.is_some()
            && self.binding.account == account
            && !window.incognito
            && bounds_match(window, target.quartz_points)
            && same_source(&self.binding.window, window)
    }
}
fn binding_connection_current(connections: &[broker::ConnectionStatus], binding: &Binding) -> bool {
    let mut matches = connections.iter().filter(|c| {
        c.trusted
            && c.connection_id == binding.connection
            && c.profile_id == binding.profile
            && c.browser_pid == binding.target.process.pid
            && c.browser_identifier == binding.target.process.bundle_id
    });
    matches.next().is_some() && matches.next().is_none()
}
/// Capture setup only. A fresh verified mapping is copied into frame-owned provenance.
pub(crate) fn capture_source(
    app: &AppHandle,
    target: &Target,
    generation: u64,
) -> Option<CapturedSource> {
    let window = probe(app, target, generation, false)?;
    let bridge = app.try_state::<Bridge>()?;
    let account = service_call::credential_stamp(app).ok()?;
    let bindings = bridge.bindings.lock().ok()?;
    let mut matching = bindings.iter().filter(|b| {
        b.target == *target && b.account == Some(account) && same_source(&b.window, &window)
    });
    let binding = matching.next()?.clone();
    if matching.next().is_some() {
        return None;
    }
    Some(CapturedSource {
        binding,
        generation,
    })
}
/// Exact scoped refresh; neither discovery nor the mutable cached binding can retarget this
/// frame. Source-less frames must not use a fresh probe to manufacture provenance later.
pub(crate) fn refresh_source(
    app: &AppHandle,
    source: &CapturedSource,
    target: &Target,
    generation: u64,
    retained: bool,
) -> Option<wire::Window> {
    refresh_source_before(
        app,
        source,
        target,
        generation,
        retained,
        Instant::now() + Duration::from_secs(2),
    )
}
/// Capture checkpoints share the original request expiry, never a renewed per-source budget.
pub(crate) fn refresh_source_before(
    app: &AppHandle,
    source: &CapturedSource,
    target: &Target,
    generation: u64,
    retained: bool,
    deadline: Instant,
) -> Option<wire::Window> {
    if objc2::MainThreadMarker::new().is_some() || Instant::now() >= deadline {
        return None;
    }
    let deadline = deadline.min(Instant::now() + Duration::from_secs(2));
    let bridge = app.try_state::<Bridge>()?;
    let current = || {
        Instant::now() < deadline
            && live(app, generation)
            && source.matches(
                target,
                generation,
                service_call::credential_stamp(app).ok(),
                &source.binding.window,
            )
            && binding_connection_current(&bridge.server.status(), &source.binding)
    };
    if !current() || !on_main(app, target, generation, retained, None, deadline) {
        return None;
    }
    let response = bridge
        .server
        .request_before(
            &source.binding.connection,
            generation,
            wire::Operation::Probe,
            source_scope(&source.binding.window),
            deadline,
        )
        .ok()?;
    let window = response
        .window
        .filter(|_| response.status == wire::Status::Ok)?;
    if !source.matches(
        target,
        generation,
        service_call::credential_stamp(app).ok(),
        &window,
    ) || (!retained && !window.focused)
        || !current()
        || !on_main(
            app,
            target,
            generation,
            retained,
            Some(window.clone()),
            deadline,
        )
        || !current()
    {
        return None;
    }
    Some(window)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn captured() -> CapturedSource {
        CapturedSource {
            generation: 7,
            binding: Binding {
                connection: "connection-a".into(),
                profile: "profile-a".into(),
                account: Some([1; 32]),
                target: Target {
                    window_id: 77,
                    process: crate::screen::mac::privacy::ProcessIdentity {
                        pid: 42,
                        bundle_id: "org.mozilla.firefox".into(),
                        launch_time_bits: 123_f64.to_bits(),
                    },
                    quartz_points: target::Rect::new(0., 0., 800., 600.).unwrap(),
                },
                window: wire::Window {
                    id: 8,
                    focused: true,
                    incognito: false,
                    left: 0.,
                    top: 0.,
                    width: 800.,
                    height: 600.,
                    tab: wire::Tab {
                        id: 9,
                        document_id: "1".repeat(32),
                        title: "Captured lesson A".into(),
                        url: "https://example.com/lesson-a".into(),
                    },
                },
            },
        }
    }
    fn connection(source: &CapturedSource) -> broker::ConnectionStatus {
        broker::ConnectionStatus {
            connection_id: source.binding.connection.clone(),
            profile_id: source.binding.profile.clone(),
            browser_pid: source.binding.target.process.pid,
            browser_identifier: source.binding.target.process.bundle_id.clone(),
            trusted: true,
        }
    }
    #[test]
    fn captured_title_refuses_new_subjects_without_navigation() {
        let source = captured();
        let fresh = source.binding.window.clone();
        assert_eq!(source.captured_title(&fresh), Some(fresh.tab.title.clone()));
        let mut changed = fresh.clone();
        changed.tab.title = "New private notification".into();
        assert!(source.captured_title(&changed).is_none());
        let mut private = fresh;
        private.incognito = true;
        assert!(source.captured_title(&private).is_none());
    }
    #[test]
    fn retained_document_a_cannot_take_provenance_from_fresh_mutable_binding_b() {
        let source = captured();
        let mut cached = source.binding.clone();
        cached.window.tab.document_id = "2".repeat(32);
        cached.window.tab.title = "New page B".into();
        cached.window.tab.url = "https://example.com/lesson-b".into();
        // The native process/window, account, generation and all input counters can stay
        // unchanged. Existing mutable retained-probe scope now points to B; frame A must not.
        assert_eq!(source.binding.target, cached.target);
        assert_eq!(source.binding.account, cached.account);
        assert!(!source.matches(&cached.target, 7, cached.account, &cached.window));
        let scope = source_scope(&source.binding.window);
        assert_eq!(scope.document_id, Some("1".repeat(32)));
        assert_eq!(scope.window_id, Some(8));
        assert_eq!(scope.tab_id, Some(9));
        assert_eq!(
            source.binding.window.tab.url,
            "https://example.com/lesson-a"
        );
    }
    #[test]
    fn captured_identity_refuses_same_url_reload_spa_tab_window_launch_and_account_changes() {
        let source = captured();
        assert!(source.matches(
            &source.binding.target,
            7,
            Some([1; 32]),
            &source.binding.window
        ));
        for mode in 0..10 {
            let mut target = source.binding.target.clone();
            let mut window = source.binding.window.clone();
            let mut generation = 7;
            let mut account = Some([1; 32]);
            match mode {
                0 => window.tab.document_id = "2".repeat(32),
                1 => window.tab.url = "https://example.com/lesson-a#changed".into(),
                2 => window.tab.id += 1,
                3 => window.id += 1,
                4 => target.process.launch_time_bits += 1,
                5 => account = Some([2; 32]),
                6 => account = None,
                7 => generation += 1,
                8 => window.incognito = true,
                _ => window.left += 2.,
            }
            assert!(
                !source.matches(&target, generation, account, &window),
                "mode {mode}"
            );
        }
    }
    #[test]
    fn captured_connection_cannot_reconnect_repair_or_inherit_a_sibling_profile() {
        let source = captured();
        let exact = connection(&source);
        assert!(binding_connection_current(
            std::slice::from_ref(&exact),
            &source.binding
        ));
        for mode in 0..5 {
            let mut changed = exact.clone();
            match mode {
                0 => changed.connection_id = "reconnected".into(),
                1 => changed.profile_id = "other-profile".into(),
                2 => changed.browser_pid += 1,
                3 => changed.browser_identifier = "com.google.Chrome".into(),
                _ => changed.trusted = false,
            }
            assert!(!binding_connection_current(
                std::slice::from_ref(&changed),
                &source.binding
            ));
            // A separately approved sibling does not change the captured exact connection.
            assert!(binding_connection_current(
                &[exact.clone(), changed],
                &source.binding
            ));
        }
        assert!(!binding_connection_current(&[], &source.binding));
        assert!(!binding_connection_current(
            &[exact.clone(), exact],
            &source.binding
        ));
    }
}
