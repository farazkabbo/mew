//! Explicit music-panel discovery across approved browser profiles. Window geometry is matched
//! independently to the native PID/launch. No capture bindings or focused-source grants are made.
use super::*;

pub(super) enum Outcome {
    Supported(Option<Box<Track>>),
    Unsupported,
}
fn mapping(
    process: &privacy::ProcessIdentity,
    window: &wire::Window,
    windows: &[target::WindowSnapshot],
) -> Option<Target> {
    if window.incognito || source::sanitize_url(&window.tab.url).is_none() {
        return None;
    }
    let mut matching = windows.iter().filter(|candidate| {
        candidate.pid == process.pid
            && candidate.layer == 0
            && [
                window.left - candidate.bounds.x,
                window.top - candidate.bounds.y,
                window.width - candidate.bounds.width,
                window.height - candidate.bounds.height,
            ]
            .iter()
            .all(|v| v.is_finite() && v.abs() <= 1.)
    });
    let candidate = matching.next()?;
    if matching.next().is_some() {
        return None;
    }
    Some(Target {
        window_id: candidate.id,
        process: process.clone(),
        quartz_points: candidate.bounds,
    })
}
fn native_target(
    app: &AppHandle,
    connection: &broker::ConnectionStatus,
    window: &wire::Window,
    deadline: Instant,
) -> Option<Target> {
    let connection = connection.clone();
    let window = window.clone();
    let (tx, rx) = mpsc::sync_channel(1);
    let native_deadline = deadline.min(Instant::now() + Duration::from_millis(450));
    app.run_on_main_thread(move || {
        let target = (|| {
            if Instant::now() >= native_deadline || !privacy::accessibility_trusted() {
                return None;
            }
            let process = privacy::process_identity(connection.browser_pid)?;
            if process.bundle_id != connection.browser_identifier {
                return None;
            }
            let windows = target::all_windows()?;
            let target = mapping(&process, &window, &windows)?;
            if privacy::process_identity(process.pid).as_ref() != Some(&process)
                || Instant::now() >= native_deadline
            {
                return None;
            }
            Some(target)
        })();
        let _ = tx.send(target);
    })
    .ok()?;
    rx.recv_timeout(native_deadline.saturating_duration_since(Instant::now()))
        .ok()
        .flatten()
}
fn choose(mut tracks: Vec<Track>) -> Result<Option<Track>, Failure> {
    let playing = tracks.iter().filter(|t| t.playing).count();
    if playing > 1 || playing == 0 && tracks.len() > 1 {
        return Err(Failure::Ambiguous);
    }
    if playing == 1 {
        tracks.retain(|t| t.playing);
    }
    Ok(tracks.pop())
}
pub(super) fn read(
    app: &AppHandle,
    generation: u64,
    valid: &dyn Fn() -> bool,
) -> Result<Outcome, Failure> {
    let Some(bridge) = app.try_state::<Bridge>() else {
        return Ok(Outcome::Supported(None));
    };
    let connections = bridge
        .server
        .status()
        .into_iter()
        .filter(|c| c.trusted)
        .collect::<Vec<_>>();
    if connections.len() > 8 {
        return Err(Failure::Ambiguous);
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut tracks = Vec::new();
    let mut unsupported = false;
    for connection in &connections {
        if !valid() {
            return Err(Failure::Cancelled);
        }
        if Instant::now() >= deadline {
            return Err(Failure::Timeout);
        }
        let reply = bridge
            .server
            .request_before(
                &connection.connection_id,
                generation,
                wire::Operation::DiscoverMedia,
                broker::Target::default(),
                deadline,
            )
            .map_err(|_| Failure::Unavailable)?;
        if reply.status != wire::Status::Ok {
            if matches!(
                reply.error,
                Some(wire::ErrorCode::Unsupported | wire::ErrorCode::InvalidRequest)
            ) {
                unsupported = true;
                continue;
            }
            return Err(Failure::Changed);
        }
        for candidate in reply.discovered.ok_or(Failure::Unavailable)? {
            let target = native_target(app, connection, &candidate.window, deadline)
                .ok_or(Failure::Changed)?;
            if !valid() {
                return Err(Failure::Cancelled);
            }
            let mut media = candidate.media;
            if media.title.trim().is_empty() {
                media.title = candidate.window.tab.title.clone();
            }
            let identity = Identity {
                target: target.clone(),
                connection: connection.connection_id.clone(),
                window: candidate.window,
                media: media.clone(),
            };
            tracks.push(Track {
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
            });
        }
    }
    // Older companions retain their original foreground behavior. Never infer an unseen
    // old profile has no player while selecting another profile's background session.
    if unsupported {
        return Ok(Outcome::Unsupported);
    }
    if !valid() || Instant::now() >= deadline {
        return Err(Failure::Cancelled);
    }
    let mut selected = choose(tracks)?;
    if let Some(track) = selected.as_ref() {
        // A different profile/window may have taken time to inspect. Re-read only the
        // selected exact source before publishing; a changed player is never substituted.
        let fresh = super::read_before(
            app,
            generation,
            Some(track),
            &|| valid() && Instant::now() < deadline,
            deadline,
        )?
        .ok_or(Failure::Changed)?;
        let before = track.companion.as_ref().ok_or(Failure::Changed)?;
        let after = fresh.companion.as_ref().ok_or(Failure::Changed)?;
        if before.connection != after.connection
            || before.target != after.target
            || before.window.tab.id != after.window.tab.id
            || before.window.tab.document_id != after.window.tab.document_id
            || before.media.id != after.media.id
        {
            return Err(Failure::Changed);
        }
        selected = Some(fresh);
    }
    Ok(Outcome::Supported(selected.map(Box::new)))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn background_mapping_uses_native_launch_and_unique_window_not_browser_numeric_id() {
        let track = super::super::tests::companion_track();
        let binding = track.companion.as_ref().unwrap();
        let process = &binding.target.process;
        let window = &binding.window;
        let candidate = target::WindowSnapshot {
            id: 4,
            pid: 42,
            bounds: binding.target.quartz_points,
            layer: 0,
            alpha: Some(1.),
        };
        let mapped = mapping(process, window, std::slice::from_ref(&candidate)).unwrap();
        assert_eq!(mapped.window_id, 4);
        assert_ne!(mapped.window_id as i64, window.id);
        assert_eq!(&mapped.process, process);
        assert!(mapping(
            process,
            window,
            &[
                candidate.clone(),
                target::WindowSnapshot {
                    id: 5,
                    ..candidate.clone()
                }
            ]
        )
        .is_none());
        let mut private = window.clone();
        private.incognito = true;
        assert!(mapping(process, &private, std::slice::from_ref(&candidate)).is_none());
        let wrong = target::WindowSnapshot {
            pid: 43,
            ..candidate
        };
        assert!(mapping(process, window, &[wrong]).is_none());
    }
    #[test]
    fn offscreen_media_requires_unique_native_geometry_and_normal_profile() {
        let track = super::super::tests::companion_track();
        let binding = track.companion.as_ref().unwrap();
        let process = &binding.target.process;
        let mut window = binding.window.clone();
        window.left = -9000.;
        window.top = 4000.;
        let candidate = target::WindowSnapshot {
            id: 999,
            pid: process.pid,
            bounds: target::Rect::new(window.left, window.top, window.width, window.height)
                .unwrap(),
            layer: 0,
            alpha: Some(1.),
        };
        let matched = mapping(process, &window, std::slice::from_ref(&candidate)).unwrap();
        assert_eq!(matched.window_id, 999);
        assert_eq!(matched.process, *process);
        assert!(mapping(process, &window, &[]).is_none());
        assert!(mapping(
            process,
            &window,
            &[
                candidate.clone(),
                target::WindowSnapshot {
                    id: 1000,
                    ..candidate.clone()
                }
            ]
        )
        .is_none());
        window.incognito = true;
        assert!(mapping(process, &window, &[candidate]).is_none());
    }

    #[test]
    fn discovery_selects_one_playing_source_and_refuses_ambiguous_players() {
        let playing = super::super::tests::companion_track();
        let mut paused = playing.clone();
        paused.playing = false;
        assert!(
            choose(vec![playing.clone(), paused.clone()])
                .unwrap()
                .unwrap()
                .playing
        );
        assert_eq!(
            choose(vec![playing.clone(), playing]),
            Err(Failure::Ambiguous)
        );
        assert_eq!(
            choose(vec![paused.clone(), paused]),
            Err(Failure::Ambiguous)
        );
        assert!(choose(vec![]).unwrap().is_none());
    }
}
