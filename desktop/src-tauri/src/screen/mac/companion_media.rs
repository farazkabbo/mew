//! Media-panel-only browser authority. Established by an explicit panel intent, never supplied
//! by a webview. Background controls retain the exact paired connection/window/document/player.
use super::{Failure, Track};
#[path = "media_discovery.rs"]
mod discovery;
#[path = "media_thumbnail.rs"]
mod thumbnail;
use crate::screen::{
    mac::{
        browser_bridge::{self, Bridge},
        pipeline::Target,
        privacy, target,
    },
    music::Control,
    source,
};
use crate::{browser_companion_protocol as wire, browser_companion_server as broker};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Identity {
    target: Target,
    connection: String,
    window: wire::Window,
    media: wire::Media,
}
pub(super) fn accepts(track: &Track) -> bool {
    track.companion.as_ref().is_some_and(|b| {
        b.target.process.pid == track.pid
            && b.target.process.bundle_id == track.app
            && b.media.id == track.track
            && (f64::from_bits(b.target.process.launch_time_bits) + 978307200.).to_string()
                == track.launch
            && b.media.playing == track.playing
            && b.media.title == track.title
            && b.media.artist == track.artist
    })
}
fn native_current(
    app: &AppHandle,
    expected: &Target,
    frontmost: bool,
    browser: Option<wire::Window>,
) -> bool {
    native_current_before(
        app,
        expected,
        frontmost,
        browser,
        Instant::now() + Duration::from_millis(450),
    )
}
fn native_current_before(
    app: &AppHandle,
    expected: &Target,
    frontmost: bool,
    browser: Option<wire::Window>,
    deadline: Instant,
) -> bool {
    let expected = expected.clone();
    let (tx, rx) = mpsc::sync_channel(1);
    let deadline = deadline.min(Instant::now() + Duration::from_millis(450));
    if Instant::now() >= deadline {
        return false;
    }
    if app
        .run_on_main_thread(move || {
            if Instant::now() >= deadline {
                let _ = tx.send(false);
                return;
            }
            let valid = privacy::accessibility_trusted()
                && privacy::process_identity(expected.process.pid).as_ref()
                    == Some(&expected.process)
                && (!frontmost
                    || privacy::frontmost_process_identity().as_ref() == Some(&expected.process))
                && (if frontmost {
                    target::visible_windows()
                } else {
                    target::all_windows()
                })
                .is_some_and(|windows| {
                    if let Some(window) = browser.as_ref() {
                        return browser_bridge::unique_mapping(window, &expected, &windows);
                    }

                    let mut matches = windows.iter().filter(|w| {
                        w.pid == expected.process.pid
                            && w.layer == 0
                            && w.bounds == expected.quartz_points
                    });
                    matches.next().is_some_and(|w| w.id == expected.window_id)
                        && matches.next().is_none()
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
fn scope(window: &wire::Window) -> broker::Target {
    broker::Target {
        window_id: Some(window.id),
        tab_id: Some(window.tab.id),
        document_id: Some(window.tab.document_id.clone()),
        ..Default::default()
    }
}
fn same_media_scope(before: &wire::Window, after: &wire::Window) -> bool {
    before.id == after.id
        && before.tab.id == after.tab.id
        && before.tab.document_id == after.tab.document_id
        && before.tab.url == after.tab.url
}
fn matches_bounds(window: &wire::Window, target: &Target) -> bool {
    let b = target.quartz_points;
    [
        window.left - b.x,
        window.top - b.y,
        window.width - b.width,
        window.height - b.height,
    ]
    .iter()
    .all(|v| v.is_finite() && v.abs() <= 1.)
}
fn read(
    app: &AppHandle,
    generation: u64,
    prior: Option<&Track>,
    valid: &dyn Fn() -> bool,
) -> Result<Option<Track>, Failure> {
    read_before(
        app,
        generation,
        prior,
        valid,
        Instant::now() + Duration::from_secs(5),
    )
}
fn read_before(
    app: &AppHandle,
    generation: u64,
    prior: Option<&Track>,
    valid: &dyn Fn() -> bool,
    deadline: Instant,
) -> Result<Option<Track>, Failure> {
    if !valid() {
        return Err(Failure::Cancelled);
    }
    let Some(bridge) = app.try_state::<Bridge>() else {
        return Ok(None);
    };
    let retained = prior.and_then(|t| t.companion.as_ref());
    let (target, connection) = if let Some(binding) = retained {
        (binding.target.clone(), binding.connection.clone())
    } else {
        let Some(target) = browser_bridge::focused_target(app) else {
            return Ok(None);
        };
        let candidates: Vec<_> = bridge
            .server
            .status()
            .into_iter()
            .filter(|c| {
                c.trusted
                    && c.browser_pid == target.process.pid
                    && c.browser_identifier == target.process.bundle_id
            })
            .collect();
        let [candidate] = candidates.as_slice() else {
            return Ok(None);
        };
        (target, candidate.connection_id.clone())
    };
    if !native_current_before(app, &target, retained.is_none(), None, deadline) || !valid() {
        return Err(Failure::Changed);
    }
    let window = if let Some(binding) = retained {
        // Media discovery can retain an inactive tab. Capture's Probe intentionally
        // describes only the visible active tab, so it must not refresh this authority.
        // The scoped Media request below independently revalidates the retained document.
        binding.window.clone()
    } else {
        let proof = bridge
            .server
            .request_before(
                &connection,
                generation,
                wire::Operation::Probe,
                broker::Target::default(),
                deadline,
            )
            .map_err(|_| Failure::Unavailable)?;
        if proof.status != wire::Status::Ok {
            return Ok(None);
        }
        proof.window.ok_or(Failure::Unavailable)?
    };
    if window.incognito
        || !matches_bounds(&window, &target)
        || source::sanitize_url(&window.tab.url).is_none()
    {
        return Err(Failure::Changed);
    }
    let reply = bridge
        .server
        .request_before(
            &connection,
            generation,
            wire::Operation::Media,
            scope(&window),
            deadline,
        )
        .map_err(|_| Failure::Unavailable)?;
    if reply.status != wire::Status::Ok {
        return if retained.is_some() {
            Err(Failure::Changed)
        } else {
            Ok(None)
        };
    }
    let returned = reply.window.ok_or(Failure::Changed)?;
    let mut media = reply.media.ok_or(Failure::Unavailable)?;
    // Many ordinary HTML players do not publish MediaSession metadata. The already-bound
    // browser tab title is an allowed metadata fallback, never a DOM text scrape.
    if media.title.trim().is_empty() {
        media.title = returned.tab.title.clone();
    }
    if !matches_bounds(&returned, &target)
        || !same_media_scope(&window, &returned)
        || !native_current_before(
            app,
            &target,
            retained.is_none(),
            Some(returned.clone()),
            deadline,
        )
        || !valid()
    {
        return Err(Failure::Changed);
    }
    let identity = Identity {
        target: target.clone(),
        connection,
        window: returned,
        media: media.clone(),
    };
    Ok(Some(Track {
        app: target.process.bundle_id,
        pid: target.process.pid,
        launch: (f64::from_bits(target.process.launch_time_bits) + 978307200.).to_string(),
        track: media.id,
        title: media.title,
        artist: media.artist,
        playing: media.playing,
        browser: None,
        companion: Some(identity),
        ipc: None,
        art: None,
        artwork_url: None,
    }))
}
pub(super) fn query(
    app: &AppHandle,
    generation: u64,
    prior: Option<&Track>,
    valid: &dyn Fn() -> bool,
) -> Result<Option<Track>, Failure> {
    if prior.is_none() {
        match discovery::read(app, generation, valid)? {
            discovery::Outcome::Supported(track) => return Ok(track.map(|track| *track)),
            discovery::Outcome::Unsupported => {}
        }
    }
    read(app, generation, prior, valid)
}
pub(super) fn control(
    app: &AppHandle,
    generation: u64,
    displayed: &Track,
    control: Control,
    valid: &dyn Fn() -> bool,
    gate: broker::Gate,
) -> Result<(), Failure> {
    let binding = displayed.companion.as_ref().ok_or(Failure::Changed)?;
    let fresh = read(app, generation, Some(displayed), valid)?.ok_or(Failure::Changed)?;
    let current = fresh.companion.as_ref().ok_or(Failure::Changed)?;
    if current.media.id != binding.media.id
        || fresh.playing != displayed.playing
        || current.window.tab.url != binding.window.tab.url
    {
        return Err(Failure::Changed);
    }
    let action = match control {
        Control::PlayPause => {
            if displayed.playing {
                wire::Action::Pause
            } else {
                wire::Action::Play
            }
        }
        Control::Next if current.media.can_next => wire::Action::Next,
        Control::Previous if current.media.can_previous => wire::Action::Previous,
        _ => return Err(Failure::Unavailable),
    };
    if !valid() || !native_current(app, &current.target, false, Some(current.window.clone())) {
        return Err(Failure::Cancelled);
    }
    let mut scope = scope(&current.window);
    scope.media_id = Some(current.media.id.clone());
    scope.action = Some(action);
    let bridge = app.try_state::<Bridge>().ok_or(Failure::Unavailable)?;
    let reply = bridge
        .server
        .request_guarded(&current.connection, generation, scope, gate)
        .map_err(|_| Failure::Unavailable)?;
    // Never retry after submission, even when a late validation fails.
    if reply.status != wire::Status::Ok
        || !valid()
        || !native_current(app, &current.target, false, Some(current.window.clone()))
    {
        return Err(Failure::Changed);
    }
    let window = reply.window.ok_or(Failure::Changed)?;
    let media = reply.media.ok_or(Failure::Changed)?;
    if !matches_bounds(&window, &current.target)
        || window.tab.url != current.window.tab.url
        || matches!(action, wire::Action::Play) && !media.playing
        || matches!(action, wire::Action::Pause) && media.playing
    {
        return Err(Failure::Changed);
    }
    Ok(())
}
/// Optional artwork never upgrades capture permission and cannot fail the playback panel.
/// The isolated browser reader caches both success and absence for its exact player/art URL.
pub(super) fn artwork(
    app: &AppHandle,
    generation: u64,
    track: &Track,
    valid: &dyn Fn() -> bool,
) -> Option<String> {
    let binding = track.companion.as_ref()?;
    if !valid() || !native_current(app, &binding.target, false, Some(binding.window.clone())) {
        return None;
    }
    let bridge = app.try_state::<Bridge>()?;
    let mut target = scope(&binding.window);
    target.media_id = Some(binding.media.id.clone());
    let response = bridge
        .server
        .request(
            &binding.connection,
            generation,
            wire::Operation::Artwork,
            target,
        )
        .ok()?;
    if response.status != wire::Status::Ok || !valid() {
        return None;
    }
    let window = response.window?;
    let media = response.media?;
    if window.tab.url != binding.window.tab.url
        || !matches_bounds(&window, &binding.target)
        || !native_current(app, &binding.target, false, Some(window))
    {
        return None;
    }
    let data = media.artwork?;
    thumbnail::valid(&data).then_some(data)
}
pub(super) fn capabilities(track: &Track) -> Option<(bool, bool)> {
    track
        .companion
        .as_ref()
        .map(|b| (b.media.can_next, b.media.can_previous))
}

/// Collapse adapters only when they independently identify the same native window and
/// canonical source. Otherwise choose one playing source, never merge their capabilities.
pub(super) fn prefer_inspected_player(
    paired: Option<Track>,
    legacy: Option<Track>,
) -> Result<Option<Track>, Failure> {
    match (paired, legacy) {
        (Some(p), Some(l)) => {
            if !accepts(&p) || !super::browser::accepts(&l) {
                return Err(Failure::Changed);
            }
            let binding = p.companion.as_ref().ok_or(Failure::Changed)?;
            // Legacy uses NSDate reference seconds, while the companion presents Unix seconds.
            // Compare the original native process identity instead of rounded timestamp math.
            let same_process =
                super::browser::retained_process_matches(&l, &binding.target.process);
            if p.pid == l.pid && p.app == l.app && !same_process {
                return Err(Failure::Changed);
            }
            if same_process
                && super::browser::same_native_window(&l, &binding.target)
                && source::same_video(Some(&binding.window.tab.url), Some(&l.track))
            {
                // AX proves the native window but not its tab. The same URL can be
                // open in both an active and inactive tab, so keep the exact paired
                // tab/player authority and never merge the AX capabilities into it.
                return Ok(Some(p));
            }
            // The companion can identify an inactive tab while AX sees the active one.
            // Distinct freshly inspected sources retain their own scoped adapter; one
            // playing source wins and competing playing sources remain ambiguous.
            super::select(Some(p), Some(l))
        }
        (p, l) => Ok(p.or(l)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn companion_track() -> Track {
        let target = Target {
            window_id: 4,
            process: privacy::ProcessIdentity {
                pid: 42,
                bundle_id: "org.mozilla.firefox".into(),
                launch_time_bits: 1000f64.to_bits(),
            },
            quartz_points: target::Rect::new(-1000., 0., 800., 600.).unwrap(),
        };
        let media = wire::Media {
            id: "3".repeat(32),
            title: "Synthetic lesson".into(),
            artist: String::new(),
            playing: true,
            position_sec: 4.,
            can_next: false,
            can_previous: false,
            artwork: None,
        };
        let window = wire::Window {
            id: 99,
            focused: false,
            incognito: false,
            left: -1000.,
            top: 0.,
            width: 800.,
            height: 600.,
            tab: wire::Tab {
                id: 8,
                url: "https://example.com/lesson".into(),
                title: "Lesson".into(),
                document_id: "2".repeat(32),
            },
        };
        assert!(matches_bounds(&window, &target));
        Track {
            app: target.process.bundle_id.clone(),
            pid: 42,
            launch: "978308200".into(),
            track: media.id.clone(),
            title: media.title.clone(),
            artist: String::new(),
            playing: true,
            browser: None,
            companion: Some(Identity {
                target,
                connection: "1".repeat(32),
                window,
                media,
            }),
            ipc: None,
            art: None,
            artwork_url: None,
        }
    }
    #[test]
    fn retained_media_scope_never_inherits_another_window_tab_or_document() {
        let track = companion_track();
        let original = &track.companion.as_ref().unwrap().window;
        assert!(same_media_scope(original, original));
        for mutation in 0..4 {
            let mut changed = original.clone();
            match mutation {
                0 => changed.id += 1,
                1 => changed.tab.id += 1,
                2 => changed.tab.document_id = "7".repeat(32),
                _ => changed.tab.url = "https://example.com/replacement".into(),
            }
            assert!(!same_media_scope(original, &changed));
        }
        // Focus may change while music stays in its original inactive browser tab.
        let mut unfocused = original.clone();
        unfocused.focused = !original.focused;
        assert!(same_media_scope(original, &unfocused));
    }
    #[test]
    fn browser_track_requires_native_owned_exact_player_and_process_identity() {
        let mut track = companion_track();
        assert!(accepts(&track));
        assert!(track.view().is_some());
        assert_eq!(capabilities(&track), Some((false, false)));
        for mutation in 0..4 {
            let mut changed = track.clone();
            match mutation {
                0 => changed.pid += 1,
                1 => changed.track = "4".repeat(32),
                2 => changed.launch = "978308201".into(),
                _ => changed.playing = false,
            }
            assert!(!accepts(&changed));
            assert!(changed.view().is_none());
        }
        track.companion = None;
        assert!(!accepts(&track));
        assert!(track.view().is_none());
    }
    #[test]
    fn paired_youtube_and_legacy_player_compare_native_launch_identity_across_epochs() {
        for app in ["com.google.Chrome", "com.brave.Browser"] {
            let mut paired = companion_track();
            paired.app = app.into();
            let binding = paired.companion.as_mut().unwrap();
            binding.target.process.bundle_id = app.into();
            binding.window.tab.url = "https://www.youtube.com/watch?v=aZ09_-bcDEF&t=9".into();
            // The companion uses Unix seconds; the native AX adapter uses NSDate reference
            // seconds for the same live process. They must not be compared as raw strings.
            assert_eq!(paired.launch, "978308200");
            let mut legacy = paired.clone();
            legacy.launch = "1000".into();
            legacy.track = "https://www.youtube.com/watch?v=aZ09_-bcDEF".into();
            legacy.companion = None;
            legacy.browser = Some(
                serde_json::from_value(serde_json::json!({
                    "window":4, "bounds":[-1000.,0.,800.,600.],
                    "can_next":true, "can_previous":false
                }))
                .unwrap(),
            );
            assert!(accepts(&paired));
            assert!(super::super::browser::accepts(&legacy));
            assert_eq!(
                prefer_inspected_player(Some(paired.clone()), Some(legacy.clone()))
                    .unwrap()
                    .unwrap()
                    .track,
                paired.track
            );
            for mutation in 0..4 {
                let mut replaced = legacy.clone();
                match mutation {
                    0 => replaced.pid += 1,
                    1 => replaced.app = "com.google.Chrome.evil".into(),
                    2 => replaced.launch = "1001".into(),
                    _ => replaced.track = "https://www.youtube.com/watch?v=ZZ09_-bcDEF".into(),
                }
                assert!(prefer_inspected_player(Some(paired.clone()), Some(replaced)).is_err());
            }
        }
    }
    #[test]
    fn distinct_active_and_inactive_players_in_one_window_keep_independent_authority() {
        let mut paired = companion_track();
        paired.app = "com.google.Chrome".into();
        let binding = paired.companion.as_mut().unwrap();
        binding.target.process.bundle_id = paired.app.clone();
        binding.window.tab.url = "https://www.youtube.com/watch?v=aZ09_-bcDEF".into();
        let mut legacy = paired.clone();
        legacy.companion = None;
        legacy.launch = "1000".into();
        legacy.track = "https://www.youtube.com/watch?v=ZZ09_-bcDEF".into();
        legacy.browser = Some(
            serde_json::from_value(serde_json::json!({
                "window":4,"bounds":[-1000.,0.,800.,600.],
                "can_next":false,"can_previous":false
            }))
            .unwrap(),
        );
        // The active tab is paused; the separately discovered inactive tab is playing.
        legacy.playing = false;
        let chosen = prefer_inspected_player(Some(paired.clone()), Some(legacy.clone()))
            .unwrap()
            .unwrap();
        assert_eq!(chosen.track, paired.track);
        assert!(chosen.companion.is_some());
        // Two playing sources stay ambiguous even though their native window is shared.
        legacy.playing = true;
        assert_eq!(
            prefer_inspected_player(Some(paired.clone()), Some(legacy.clone())),
            Err(Failure::Ambiguous)
        );
        paired.playing = false;
        paired.companion.as_mut().unwrap().media.playing = false;
        let chosen = prefer_inspected_player(Some(paired), Some(legacy.clone()))
            .unwrap()
            .unwrap();
        assert_eq!(chosen.track, legacy.track);
        assert!(chosen.browser.is_some());
    }
    #[test]
    fn same_video_url_cannot_replace_a_scoped_tab_with_an_active_tab_player() {
        for (paired_playing, legacy_playing) in
            [(true, false), (false, true), (true, true), (false, false)]
        {
            let mut paired = companion_track();
            paired.app = "com.google.Chrome".into();
            paired.playing = paired_playing;
            let binding = paired.companion.as_mut().unwrap();
            binding.target.process.bundle_id = paired.app.clone();
            binding.window.tab.url = "https://www.youtube.com/watch?v=aZ09_-bcDEF".into();
            binding.media.playing = paired_playing;
            let mut legacy = paired.clone();
            legacy.companion = None;
            legacy.playing = legacy_playing;
            legacy.launch = "1000".into();
            legacy.track = "https://www.youtube.com/watch?v=aZ09_-bcDEF".into();
            legacy.browser = Some(
                serde_json::from_value(serde_json::json!({
                    "window":4,"bounds":[-1000.,0.,800.,600.],
                    "can_next":true,"can_previous":false
                }))
                .unwrap(),
            );
            let chosen = prefer_inspected_player(Some(paired.clone()), Some(legacy))
                .unwrap()
                .unwrap();
            assert_eq!(chosen.track, paired.track);
            assert_eq!(chosen.playing, paired_playing);
            assert!(chosen.companion.is_some());
            assert_eq!(capabilities(&chosen), Some((false, false)));
        }
    }
    #[test]
    fn unrelated_windows_keep_separate_players_even_for_the_same_video() {
        let mut paired = companion_track();
        paired.app = "com.google.Chrome".into();
        let binding = paired.companion.as_mut().unwrap();
        binding.target.process.bundle_id = paired.app.clone();
        binding.window.tab.url = "https://www.youtube.com/watch?v=aZ09_-bcDEF".into();
        let mut legacy = paired.clone();
        legacy.companion = None;
        legacy.launch = "1000".into();
        legacy.track = "https://www.youtube.com/watch?v=aZ09_-bcDEF".into();
        legacy.browser = Some(
            serde_json::from_value(serde_json::json!({
                "window":5,"bounds":[0.,0.,800.,600.],"can_next":false,"can_previous":false
            }))
            .unwrap(),
        );
        legacy.playing = false;
        let chosen = prefer_inspected_player(Some(paired.clone()), Some(legacy.clone()))
            .unwrap()
            .unwrap();
        assert!(chosen.companion.is_some());
        legacy.playing = true;
        assert_eq!(
            prefer_inspected_player(Some(paired.clone()), Some(legacy.clone())),
            Err(Failure::Ambiguous)
        );
        paired.playing = false;
        paired.companion.as_mut().unwrap().media.playing = false;
        assert!(
            prefer_inspected_player(Some(paired.clone()), Some(legacy.clone()))
                .unwrap()
                .unwrap()
                .browser
                .is_some()
        );
        legacy.playing = false;
        assert_eq!(
            prefer_inspected_player(Some(paired), Some(legacy)),
            Err(Failure::Ambiguous)
        );
    }
}
