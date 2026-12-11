//! Bounded provenance for explicit screen questions, notes checks and saves. Never read at installation.
use super::{
    capture_session::{self, NativeFrame},
    hand_policy_ax as ax, runtime,
};
use crate::screen::{protocol::ClipSource, source};
use std::{
    sync::mpsc,
    time::{Duration, Instant, SystemTime},
};
use tauri::AppHandle;
pub fn read(app: &AppHandle, frame: &NativeFrame) -> ClipSource {
    read_context(app, frame, false)
}
pub fn notes_source(
    app: &AppHandle,
    frame: &NativeFrame,
) -> crate::screen::notes_marks::NotesSource {
    let source = read_context(app, frame, true);
    crate::screen::notes_marks::NotesSource {
        title: source.url.as_ref().and(source.title),
        timestamp_sec: source.url.as_ref().and(source.timestamp_sec),
        url: source.url,
    }
}
fn read_context(app: &AppHandle, frame: &NativeFrame, notes: bool) -> ClipSource {
    let mut out = ClipSource {
        app: frame
            .server_meta()
            .app
            .unwrap_or_else(|| "unknown.exe".into()),
        title: None,
        url: None,
        timestamp_sec: None,
        captured_at: super::clip::rfc3339(SystemTime::now()),
    };
    // A composite has several source owners. Without an exact crop-to-owner proof, a
    // foreground URL or playback moment could falsely attribute another window's content.
    if frame.has_multiple_sources() {
        out.app = "display.exe".into();
        return out;
    }
    let retained = super::circle::retained_grant(app, frame);
    if retained
        .as_ref()
        .is_some_and(|grant| !capture_session::retained_current(app, frame, grant))
    {
        return out;
    }
    // The frame owns browser provenance. A mutable discovery mapping for a newer tab is
    // never a substitute; a source-less legacy capture keeps generic attribution only.
    let companion_source = if super::app_policy::classify_app(&frame.target.process.bundle_id)
        == super::app_policy::AppClass::Browser
    {
        let Some(source) = frame.browser_source() else {
            return out;
        };
        let Some(window) = super::browser_bridge::refresh_source(
            app,
            source,
            &frame.target,
            frame.generation,
            retained.is_some(),
        ) else {
            return out;
        };
        Some((Some(window.tab.title), Some(window.tab.url)))
    } else {
        None
    };
    let generic_playback_current = if frame
        .media_source_url()
        .is_some_and(|url| !source::sanitize_url(url).is_some_and(|u| source::is_video_page(&u)))
    {
        super::browser_bridge::playback(app, &frame.target, frame.generation, retained.is_some())
            .is_some_and(|fresh| frame.same_playback_source(&fresh))
    } else {
        true
    };
    if frame.browser_source().is_some_and(|source| {
        super::browser_bridge::refresh_source(
            app,
            source,
            &frame.target,
            frame.generation,
            retained.is_some(),
        )
        .is_none()
    }) {
        return out;
    }
    let retained_use = retained.is_some();
    let target = frame.target.clone();
    let generation = frame.generation;
    let app = app.clone();
    let handle = app.clone();
    let (tx, rx) = mpsc::sync_channel(1);
    let deadline = Instant::now() + Duration::from_millis(450);
    let _ = app.run_on_main_thread(move || {
        let valid = || {
            Instant::now() < deadline
                && retained.as_ref().is_none_or(|grant| grant.live())
                && (capture_session::target_is_current_main(&handle, &target, generation)
                    || capture_session::stored_target_current_main(&handle, &target, generation))
        };
        if !valid() {
            return;
        }
        let result = if companion_source.is_some() {
            companion_source
        } else {
            let title = (|| {
                let app = ax::application(target.process.pid)?;
                let window = ax::attr(app.0, "AXFocusedWindow", deadline)?;
                let p = ax::pair(ax::attr(window.0, "AXPosition", deadline)?.0, 1)?;
                let size = ax::pair(ax::attr(window.0, "AXSize", deadline)?.0, 2)?;
                if super::target::Rect::new(p.a, p.b, size.a, size.b) != Some(target.quartz_points)
                {
                    return None;
                }
                ax::string_bounded(ax::attr(window.0, "AXTitle", deadline)?.0, 200)
            })();
            Some((title, None))
        };
        if valid() {
            let _ = tx.send(result);
        }
    });
    if let Ok(Some((title, url))) = rx.recv_timeout(Duration::from_millis(500)) {
        if frame.browser_source().is_some_and(|source| {
            super::browser_bridge::refresh_source(
                &app,
                source,
                &frame.target,
                frame.generation,
                retained_use,
            )
            .is_none()
        }) {
            return out;
        }
        let current_video = url
            .as_deref()
            .and_then(source::sanitize_url)
            .is_some_and(|url| source::is_video_page(&url));
        let captured_video = frame
            .media_source_url()
            .and_then(source::sanitize_url)
            .is_some_and(|u| source::is_video_page(&u));
        if !generic_playback_current
            || (current_video || captured_video)
                && !source::same_video(frame.media_source_url(), url.as_deref())
        {
            // A retained image's moment must never be attached to a different tab/video.
            return out;
        }
        let rules = runtime::of(&app)
            .map(|r| r.snapshot().0.privacy.redaction)
            .unwrap_or_default();
        out.title = title
            .and_then(|title| source::clean_title(&title, &out.app))
            .filter(|title| {
                crate::screen::privacy::detect::find_sensitive(title, &rules).is_empty()
            });
        let include_link =
            notes || runtime::of(&app).is_ok_and(|r| r.snapshot().0.circle.include_source_link);
        let redacted_text = crate::screen::secret::SecretBytes::from_vec(
            frame
                .text()
                .text_in(frame.server_meta().bounds, &rules)
                .into_bytes(),
        );
        (out.url, out.timestamp_sec) = source::saved_link(
            url.as_deref(),
            std::str::from_utf8(redacted_text.as_slice()).unwrap_or(""),
            frame.player_position(),
            frame.tutor_position(),
            include_link,
        );
    }
    out
}
