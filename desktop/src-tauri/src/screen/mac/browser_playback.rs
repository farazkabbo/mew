//! Read-only media for an immutable captured document. Panel discovery is not authority.
use super::display::{refresh_display_source, DisplaySourceUse};
use super::*;
use crate::screen::mac::media::{PlaybackBinding, PlaybackSnapshot};

fn snapshot(
    source: &CapturedSource,
    window: &wire::Window,
    media: &wire::Media,
) -> Option<PlaybackSnapshot> {
    media.validate().ok()?;
    if !same_source(&source.binding.window, window) || window.incognito {
        return None;
    }
    Some(PlaybackSnapshot {
        playing: media.playing,
        position_sec: Some(media.position_sec.floor() as u32),
        source_url: crate::screen::source::sanitize_url(&window.tab.url)?.to_string(),
        binding: Some(PlaybackBinding {
            connection: source.binding.connection.clone(),
            window: window.id,
            tab: window.tab.id,
            document: window.tab.document_id.clone(),
            media: media.id.clone(),
        }),
    })
}

/// Exact active-document Probe brackets Media because the panel's Media operation may read
/// inactive tabs. No discovery, fallback profile, activation or mutation is allowed here.
#[allow(clippy::too_many_arguments)]
pub(crate) fn captured_playback(
    app: &AppHandle,
    source: &CapturedSource,
    primary: &Target,
    expected: &Target,
    generation: u64,
    retained: bool,
    deadline: Instant,
) -> Option<PlaybackSnapshot> {
    if objc2::MainThreadMarker::new().is_some() || Instant::now() >= deadline {
        return None;
    }
    let refresh = || {
        if primary == expected {
            source::refresh_source_before(app, source, expected, generation, retained, deadline)
        } else {
            refresh_display_source(
                app,
                source,
                primary,
                expected,
                generation,
                if retained {
                    DisplaySourceUse::StoredMetadata
                } else {
                    DisplaySourceUse::Capture
                },
                deadline,
                &|| Instant::now() < deadline,
            )
        }
    };
    refresh()?;
    let bridge = app.try_state::<Bridge>()?;
    let response = bridge
        .server
        .request_before(
            &source.binding.connection,
            generation,
            wire::Operation::Media,
            source_scope(&source.binding.window),
            deadline,
        )
        .ok()?;
    if response.status != wire::Status::Ok {
        return None;
    }
    let window = response.window?;
    if !source.matches(
        expected,
        generation,
        crate::screen::mac::service_call::credential_stamp(app).ok(),
        &window,
    ) {
        return None;
    }
    let result = snapshot(source, &window, &response.media?)?;
    refresh()?;
    (Instant::now() < deadline).then_some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (CapturedSource, wire::Media) {
        let source = CapturedSource {
            generation: 7,
            binding: Binding {
                connection: "captured-profile".into(),
                profile: "a".repeat(32),
                account: Some([1; 32]),
                target: Target {
                    window_id: 1,
                    process: crate::screen::mac::privacy::ProcessIdentity {
                        pid: 42,
                        bundle_id: "org.mozilla.firefox".into(),
                        launch_time_bits: 1f64.to_bits(),
                    },
                    quartz_points: target::Rect::new(0., 0., 800., 600.).unwrap(),
                },
                window: wire::Window {
                    id: 3,
                    focused: false,
                    incognito: false,
                    left: 0.,
                    top: 0.,
                    width: 800.,
                    height: 600.,
                    tab: wire::Tab {
                        id: 4,
                        document_id: "b".repeat(32),
                        url: "https://www.youtube.com/watch?v=abcdefghijk".into(),
                        title: "Lesson".into(),
                    },
                },
            },
        };
        let media = wire::Media {
            id: "c".repeat(32),
            title: "Lesson".into(),
            artist: "".into(),
            playing: false,
            position_sec: 42.9,
            can_next: false,
            can_previous: false,
            artwork: None,
        };
        (source, media)
    }
    #[test]
    fn playback_binds_connection_window_document_and_player_without_retargeting() {
        let (source, media) = fixture();
        let captured = snapshot(&source, &source.binding.window, &media).unwrap();
        assert_eq!(captured.position_sec, Some(42));
        for change in 0..6 {
            let mut window = source.binding.window.clone();
            match change {
                0 => window.id += 1,
                1 => window.tab.id += 1,
                2 => window.tab.document_id = "d".repeat(32),
                3 => window.incognito = true,
                4 => window.tab.url = "https://example.com/other".into(),
                _ => window.tab.url.clear(),
            }
            assert!(snapshot(&source, &window, &media).is_none());
        }
        let mut other = media.clone();
        other.id = "d".repeat(32);
        assert!(!captured.same_source(&snapshot(&source, &source.binding.window, &other).unwrap()));
    }
    #[test]
    fn malformed_or_unbounded_media_cannot_supply_a_capture_clock() {
        let (source, media) = fixture();
        for value in [f64::NAN, f64::INFINITY, -1., 86401.] {
            let mut changed = media.clone();
            changed.position_sec = value;
            assert!(snapshot(&source, &source.binding.window, &changed).is_none());
        }
        let mut changed = media;
        changed.id = "guessed-player".into();
        assert!(snapshot(&source, &source.binding.window, &changed).is_none());
    }
}
