//! Bounded provenance for explicit screen questions, notes checks and saves. Never read at installation.
use super::{
    capture_session::{self, NativeFrame},
    hand_policy_ax as ax, runtime,
};
use crate::screen::{protocol::ClipSource, source};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};
use tauri::AppHandle;
/// Original explicit capture only. Never enumerate or inspect a background AX window.
pub(super) fn capture_primary_title(
    app: &AppHandle,
    target: &super::pipeline::Target,
    generation: u64,
    deadline: Instant,
) -> Option<crate::screen::secret::SecretBytes> {
    if super::app_policy::classify_app(&target.process.bundle_id)
        == super::app_policy::AppClass::Browser
        || Instant::now() >= deadline
    {
        return None;
    }
    let target = target.clone();
    let handle = app.clone();
    let deadline = deadline.min(Instant::now() + Duration::from_millis(450));
    let (tx, rx) = mpsc::sync_channel(1);
    app.run_on_main_thread(move || {
        let current = || {
            Instant::now() < deadline
                && capture_session::target_is_current_main(&handle, &target, generation)
        };
        if !current() {
            return;
        }
        let title = (|| {
            let app = ax::application(target.process.pid)?;
            let window = ax::attr(app.0, "AXFocusedWindow", deadline)?;
            if !ax::element(window.0, target.process.pid) {
                return None;
            }
            let p = ax::pair(ax::attr(window.0, "AXPosition", deadline)?.0, 1)?;
            let size = ax::pair(ax::attr(window.0, "AXSize", deadline)?.0, 2)?;
            if super::target::Rect::new(p.a, p.b, size.a, size.b) != Some(target.quartz_points) {
                return None;
            }
            let title = ax::string_bounded(ax::attr(window.0, "AXTitle", deadline)?.0, 200)?;
            Some(crate::screen::secret::SecretBytes::from_vec(
                title.into_bytes(),
            ))
        })();
        if current() {
            let _ = tx.send(title);
        }
    })
    .ok()?;
    rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .ok()
        .flatten()
}
fn generic(frame: &NativeFrame, display: bool) -> ClipSource {
    ClipSource {
        app: if display {
            "display.exe".into()
        } else {
            frame
                .server_meta()
                .app
                .unwrap_or_else(|| "unknown.exe".into())
        },
        title: None,
        url: None,
        timestamp_sec: None,
        captured_at: super::clip::rfc3339(frame.captured_at()),
    }
}
pub(super) struct SourceContext {
    pub source: ClipSource,
    pub video: bool,
}
impl From<ClipSource> for SourceContext {
    fn from(source: ClipSource) -> Self {
        Self {
            source,
            video: false,
        }
    }
}
/// A preview does not yet know its final crop. Display previews stay generic.
pub fn read(app: &AppHandle, frame: &NativeFrame) -> ClipSource {
    if frame.is_display_capture() {
        generic(frame, true)
    } else {
        read_owner(app, frame, &frame.target, false).source
    }
}
pub fn read_crop(
    app: &AppHandle,
    frame: &NativeFrame,
    crop: crate::screen::privacy::redact::PixelRect,
) -> ClipSource {
    read_crop_context(app, frame, crop, false).source
}
pub(super) fn question_source(
    app: &AppHandle,
    frame: &NativeFrame,
    crop: crate::screen::privacy::redact::PixelRect,
) -> SourceContext {
    read_crop_context(app, frame, crop, false)
}
fn read_crop_context(
    app: &AppHandle,
    frame: &NativeFrame,
    crop: crate::screen::privacy::redact::PixelRect,
    notes: bool,
) -> SourceContext {
    if !frame.is_display_capture() {
        return read_owner(app, frame, &frame.target, notes);
    }
    match frame.crop_owner(crop) {
        Some(owner) => read_owner(app, frame, owner, notes),
        None => generic(frame, true).into(),
    }
}
/// Whole-frame consumers may use one owner only when every captured pixel proves it.
pub fn read_full(app: &AppHandle, frame: &NativeFrame) -> ClipSource {
    read_crop_context(app, frame, whole_frame(frame), false).source
}
fn whole_frame(frame: &NativeFrame) -> crate::screen::privacy::redact::PixelRect {
    crate::screen::privacy::redact::PixelRect {
        left: 0,
        top: 0,
        right: frame.captured.pixels.width,
        bottom: frame.captured.pixels.height,
    }
}
pub fn notes_source(
    app: &AppHandle,
    frame: &NativeFrame,
) -> (Option<String>, crate::screen::notes_marks::NotesSource) {
    let source = read_crop_context(app, frame, whole_frame(frame), true).source;
    (
        attributed_app(&source),
        crate::screen::notes_marks::NotesSource {
            title: source.url.as_ref().and(source.title),
            timestamp_sec: source.url.as_ref().and(source.timestamp_sec),
            url: source.url,
        },
    )
}
/// Generic labels are not a claim that the crop belongs to the foreground application.
pub(super) fn attributed_app(source: &ClipSource) -> Option<String> {
    (!matches!(source.app.as_str(), "display.exe" | "unknown.exe")).then(|| source.app.clone())
}
fn read_owner(
    app: &AppHandle,
    frame: &NativeFrame,
    owner: &super::pipeline::Target,
    notes: bool,
) -> SourceContext {
    let mut out = generic(frame, frame.is_display_capture());
    let retained = super::circle::retained_grant(app, frame);
    let stored = retained.is_some() || !capture_session::is_current(app, frame);
    let current = || match retained.as_ref() {
        Some(grant) => capture_session::retained_metadata_current(app, frame, grant),
        None if stored => capture_session::is_preview_current(app, frame),
        None => capture_session::is_current(app, frame),
    };
    if !current() {
        return out.into();
    }
    out.captured_at = super::clip::rfc3339(frame.owner_captured_at(owner));
    out.app = super::app_policy::wire_name(&owner.process.bundle_id)
        .unwrap_or("unknown.exe")
        .into();
    let browser = super::app_policy::classify_app(&owner.process.bundle_id)
        == super::app_policy::AppClass::Browser;
    let pinned = if *owner == frame.target {
        frame.browser_source()
    } else {
        frame.display_source(owner)
    };
    let (title, url, position, video) = if browser {
        // Missing captured identity never triggers fresh discovery or another profile.
        let Some(pinned) = pinned else {
            return out.into();
        };
        let deadline = Instant::now() + Duration::from_millis(750);
        let window = if *owner == frame.target {
            super::browser_bridge::refresh_source_before(
                app,
                pinned,
                owner,
                frame.generation,
                stored,
                deadline,
            )
        } else {
            super::browser_bridge::refresh_display_source(
                app,
                pinned,
                &frame.target,
                owner,
                frame.generation,
                if stored {
                    super::browser_bridge::DisplaySourceUse::StoredMetadata
                } else {
                    super::browser_bridge::DisplaySourceUse::Capture
                },
                deadline,
                &|| true,
            )
        };
        let Some(window) = window else {
            return out.into();
        };
        let playback = frame.owner_playback(owner).and_then(|captured| {
            let fresh = super::browser_bridge::captured_playback(
                app,
                pinned,
                &frame.target,
                owner,
                frame.generation,
                stored,
                Instant::now() + Duration::from_millis(750),
            )?;
            captured.same_source(&fresh).then_some(captured)
        });
        let video = playback.is_some_and(|captured| {
            captured.playing
                || source::sanitize_url(&captured.source_url)
                    .is_some_and(|url| source::is_video_page(&url))
        });
        (
            pinned.captured_title(&window),
            Some(window.tab.url),
            playback.and_then(|p| p.position_sec),
            video,
        )
    } else {
        // Only the original foreground title was sampled around acquisition. No title is
        // looked up from a replacement document or an arbitrary background AX window.
        (
            if *owner == frame.target {
                frame.primary_title()
            } else {
                None
            },
            None,
            None,
            false,
        )
    };
    if !current() {
        return generic(frame, frame.is_display_capture()).into();
    }
    let Ok(runtime) = runtime::of(app) else {
        return generic(frame, frame.is_display_capture()).into();
    };
    let config = runtime.snapshot().0;
    out.title = title
        .and_then(|title| source::clean_title(&title, &out.app))
        .filter(|title| {
            crate::screen::privacy::detect::find_sensitive(title, &config.privacy.redaction)
                .is_empty()
        });
    // Per-owner playback is the only composite clock: no other window's OCR or tutor time.
    // Ordinary window captures retain the existing same-video OCR/tutor fallback.
    let text = crate::screen::secret::SecretBytes::from_vec(if frame.is_display_capture() {
        Vec::new()
    } else {
        frame
            .text()
            .text_in(frame.server_meta().bounds, &config.privacy.redaction)
            .into_bytes()
    });
    let tutor = (!frame.is_display_capture())
        .then(|| frame.tutor_position())
        .flatten();
    (out.url, out.timestamp_sec) = source::saved_link(
        url.as_deref(),
        std::str::from_utf8(text.as_slice()).unwrap_or(""),
        position,
        tutor,
        notes || config.circle.include_source_link,
    );
    SourceContext { source: out, video }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crop_app_metadata_never_borrows_the_primary_app_for_generic_pixels() {
        let mut source = ClipSource {
            app: "display.exe".into(),
            title: None,
            url: None,
            timestamp_sec: None,
            captured_at: "1970-01-01T00:00:00Z".into(),
        };
        assert_eq!(attributed_app(&source), None);
        source.app = "unknown.exe".into();
        assert_eq!(attributed_app(&source), None);
        source.app = "firefox.exe".into();
        assert_eq!(attributed_app(&source).as_deref(), Some("firefox.exe"));
    }
}
