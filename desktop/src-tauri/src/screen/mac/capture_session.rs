//! Worker-only production capture orchestration. Metadata is sampled freshly and bounded on
//! AppKit's main queue. No permission requests, IPC, persistence, provider calls or raw previews.
use super::{
    app_policy, call_signals, capture,
    indicator::{Indicator, IndicatorCheck},
    pipeline::{self, Evidence, Intent, PolicyProof, Request, Target},
    privacy, runtime,
    target::{self, Display, PixelRect, Rect},
};
use crate::screen::{
    config::{CaptureScope, ScreenConfig},
    frame::{FrameMeta, ScreenRect, TargetKind, Timings},
    screen_text::ScreenText,
};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
        mpsc, Arc, Weak,
    },
    time::{Duration, Instant, SystemTime},
};
use tauri::{AppHandle, Manager};
#[path = "capture_session_binding.rs"]
pub(crate) mod binding;

const SAMPLE_BUDGET: Duration = Duration::from_millis(450);
const REQUEST_BUDGET: Duration = Duration::from_secs(15);
unsafe extern "C" {
    fn pthread_main_np() -> i32;
    fn CGEventSourceCounterForEventType(state: i32, event: u32) -> u32;
}

/// Passive event counters contain no keys, text, locations or event payloads. They only
/// invalidate stale visual context; they are never affirmative privacy authorization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ContentStamp(pub(crate) [u32; 4]);
pub(crate) fn content_stamp() -> ContentStamp {
    ContentStamp([10, 22, 1, 3].map(|kind| unsafe { CGEventSourceCounterForEventType(0, kind) }))
}

#[derive(Default)]
pub struct CaptureSession {
    serial: AtomicU64,
}
pub fn setup(app: &AppHandle) -> Result<(), String> {
    if app.manage(CaptureSession::default()) {
        Ok(())
    } else {
        Err("Mac capture is already initialized.".into())
    }
}
fn worker() -> Result<(), String> {
    // SAFETY: pthread_main_np is a scalar thread query, with no permission side effects.
    if unsafe { pthread_main_np() } == 0 {
        Ok(())
    } else {
        Err("Mac capture must run on a worker.".into())
    }
}

/// Owned pixels stay exclusively in Rust, and are wiped with the frame. The private request
/// binds subsequent uses to the original intent and target. The capture indicator is released
/// before returning; later uses recheck metadata only and cannot acquire new pixels.
pub struct NativeFrame {
    pub captured: pipeline::Captured,
    pub target: Target,
    pub generation: u64,
    request: Request,
    displays: Vec<Display>,
    content_stamp: ContentStamp,
    playback: Option<super::media::PlaybackSnapshot>,
    browser_source: Option<super::browser_bridge::CapturedSource>,
    display_sources: Vec<(Target, super::browser_bridge::CapturedSource)>,
    source_metadata: Vec<super::capture_provenance::SourceMetadata>,
    captured_at: SystemTime,
    tutor_position: AtomicU32,
}
/// A lease is minted only while native Circle takes ownership of a fresh redacted frame.
/// Weak consumers cannot extend ownership; dropping the session revokes all retained uses.
pub struct CircleRetention {
    state: Arc<RetainedCircle>,
}
struct RetainedCircle {
    frame: Arc<NativeFrame>,
    credential: [u8; 32],
    alive: AtomicBool,
}
pub struct CircleGrant(Weak<RetainedCircle>);
impl Clone for CircleGrant {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
impl Drop for CircleRetention {
    fn drop(&mut self) {
        self.state.alive.store(false, Ordering::Release);
    }
}
impl CircleRetention {
    pub fn grant(&self) -> CircleGrant {
        CircleGrant(Arc::downgrade(&self.state))
    }
}
impl CircleGrant {
    pub fn live(&self) -> bool {
        self.0
            .upgrade()
            .is_some_and(|s| s.alive.load(Ordering::Acquire))
    }
    pub fn matches(&self, frame: &NativeFrame) -> bool {
        self.0.upgrade().is_some_and(|s| {
            s.alive.load(Ordering::Acquire) && std::ptr::eq(s.frame.as_ref(), frame)
        })
    }
}
pub fn retain_circle(
    app: &AppHandle,
    frame: Arc<NativeFrame>,
    credential: [u8; 32],
) -> Result<CircleRetention, String> {
    if frame.request.intent != Intent::Circle
        || !is_current(app, &frame)
        || super::service_call::credential_stamp(app).ok() != Some(credential)
    {
        return Err("The Circle capture cannot be retained.".into());
    }
    Ok(CircleRetention {
        state: Arc::new(RetainedCircle {
            frame,
            credential,
            alive: AtomicBool::new(true),
        }),
    })
}
/// Time alone never extends an ordinary frame. A retained use must carry its explicit exact-
/// frame weak grant, which becomes invalid immediately when its native owner is dropped.
pub fn frame_time_live(frame: &NativeFrame, grant: Option<&CircleGrant>, now: Instant) -> bool {
    grant.map_or(now < frame.expires_at(), |g| g.matches(frame))
}
pub fn retained_current(app: &AppHandle, frame: &NativeFrame, grant: &CircleGrant) -> bool {
    retained_current_with(app, frame, grant, false)
}
/// Exact local Clip metadata/save use; never a presentation or new-capture grant.
pub(crate) fn retained_metadata_current(
    app: &AppHandle,
    frame: &NativeFrame,
    grant: &CircleGrant,
) -> bool {
    retained_current_with(app, frame, grant, true)
}
fn retained_current_with(
    app: &AppHandle,
    frame: &NativeFrame,
    grant: &CircleGrant,
    allow_clip: bool,
) -> bool {
    if worker().is_err() {
        return false;
    }
    let Some(owned) = grant
        .0
        .upgrade()
        .filter(|s| s.alive.load(Ordering::Acquire) && std::ptr::eq(s.frame.as_ref(), frame))
    else {
        return false;
    };
    let current = || {
        owned.alive.load(Ordering::Acquire)
            && super::service_call::credential_stamp(app).ok() == Some(owned.credential)
            && current_config(app, frame.generation).is_ok()
    };
    if !current() || !frame.browser_source_current(app, true) {
        return false;
    }
    let mut request = frame.request.clone();
    request.issued_at = Instant::now();
    // This path performs metadata validation only: no indicator/capture service is reachable.
    if let Ok(runtime) = runtime::of(app) {
        if pipeline::revalidate_metadata(&request, &runtime.generation, &mut |r, _| {
            sample(app, r, &frame.displays, None).map_err(|_| pipeline::Error::PolicyUnavailable)
        })
        .is_ok()
            && current()
            && frame.browser_source_current(app, true)
        {
            return true;
        }
    }
    retained_stored_current(app, owned.clone(), &current, allow_clip)
        && frame.browser_source_current(app, true)
        && current()
}
fn retained_stored_current(
    app: &AppHandle,
    owned: Arc<RetainedCircle>,
    current: &dyn Fn() -> bool,
    allow_clip: bool,
) -> bool {
    stored_frame_current(app, &owned.frame, Some(owned.clone()), current, allow_clip)
}
fn stored_frame_current(
    app: &AppHandle,
    frame: &NativeFrame,
    owner: Option<Arc<RetainedCircle>>,
    current: &dyn Fn() -> bool,
    allow_clip: bool,
) -> bool {
    if !current() {
        return false;
    }
    let browser =
        app_policy::classify_app(&frame.target.process.bundle_id) == app_policy::AppClass::Browser;
    let companion = frame.browser_source.as_ref().is_some_and(|source| {
        super::browser_bridge::refresh_source(app, source, &frame.target, frame.generation, true)
            .is_some()
    });
    let browser_mode = if companion {
        super::browser_mode::Mode::Normal
    } else if app_policy::has_inspected_browser_dictionary(&frame.target.process.bundle_id) {
        super::browser_mode::sample_native(
            &super::browser_mode::FocusRequest {
                pid: frame.target.process.pid,
                bundle: frame.target.process.bundle_id.clone(),
                launch: f64::from_bits(frame.target.process.launch_time_bits).to_string(),
                cg_window_id: frame.target.window_id,
                generation: frame.generation,
            },
            frame.target.quartz_points,
            current,
        )
    } else {
        super::browser_mode::Mode::Unknown
    };
    let mut request = frame.request.clone();
    request.issued_at = Instant::now();
    if !background_sources_for(app, &request, true) {
        return false;
    }
    let credential = match owner.as_ref() {
        Some(owner) => owner.credential,
        None => match super::service_call::credential_stamp(app) {
            Ok(stamp) => stamp,
            Err(_) => return false,
        },
    };
    let target = frame.target.clone();
    let generation = frame.generation;
    let displays = frame.displays.clone();
    let expires_at = frame.expires_at();
    let result = on_main(app, move |app, deadline| {
        let lease_live = || {
            owner.as_ref().map_or(Instant::now() < expires_at, |owner| {
                owner.alive.load(Ordering::Acquire)
            })
        };
        let target_current = if allow_clip {
            stored_metadata_target_current_main
        } else {
            stored_target_current_main
        };
        let config = current_config(app, generation)?;
        if !lease_live()
            || super::service_call::credential_stamp(app).ok() != Some(credential)
            || config.privacy.redaction != request.rules
            || config.privacy.pause_during_calls != request.pause_during_calls
            || !target_current(app, &target, generation)
            || target::displays().as_ref() != Some(&displays)
        {
            return Ok(false);
        }
        if let Some(expected) = request.monitor.as_ref() {
            let fresh = monitor_snapshot(
                app,
                &target,
                &displays,
                &config,
                Some(&expected.approved),
                deadline,
            )?;
            if &fresh != expected {
                return Ok(false);
            }
        }
        let additional = super::native_support::window(app, &target, deadline);
        if app_policy::blocked_app(&target.process.bundle_id, &config.privacy.blocked_apps)
            .is_some()
            || !(additional.is_some()
                || app_policy::is_capture_native(&target.process.bundle_id)
                || browser && browser_mode == super::browser_mode::Mode::Normal)
        {
            return Ok(false);
        }
        // App-specific focused metadata remains inspectable while a local card owns the key
        // window. Unknown/protected fields and unknown browser modes refuse retained use.
        if !binding::focused_window_matches(target.process.pid, target.quartz_points) {
            return Ok(false);
        }
        let focus = if let Some(grant) = &additional {
            privacy::approved_focus(&target.process, grant, true)
        } else if companion {
            privacy::companion_focus(&target.process, true)
        } else {
            privacy::retained_focus(&target.process)
        };
        if focus.focus != crate::screen::privacy::Focus::Ordinary {
            return Ok(false);
        }
        if browser && browser_mode != super::browser_mode::Mode::Normal {
            return Ok(false);
        }
        let valid =
            || lease_live() && Instant::now() < deadline && current_config(app, generation).is_ok();
        if config.privacy.pause_during_calls
            && call_signals::sample(deadline, &valid).state
                != call_signals::SignalState::KnownSignalsIdle
        {
            return Ok(false);
        }
        Ok(valid()
            && additional.as_ref().is_none_or(|grant| {
                super::native_support::still_current(app, grant, &target, deadline)
            })
            && target_current(app, &target, generation))
    })
    .unwrap_or(false);
    result && current()
}
impl NativeFrame {
    pub(crate) fn captured_at(&self) -> SystemTime {
        self.captured_at
    }
    pub(crate) fn owner_captured_at(&self, owner: &Target) -> SystemTime {
        self.source_metadata
            .iter()
            .find(|m| m.target == *owner)
            .map_or(self.captured_at, |m| m.captured_at)
    }
    pub(crate) fn owner_playback(&self, owner: &Target) -> Option<&super::media::PlaybackSnapshot> {
        self.source_metadata
            .iter()
            .find(|m| m.target == *owner)
            .and_then(|m| m.playback.as_ref())
    }
    pub(crate) fn primary_title(&self) -> Option<String> {
        let title = self
            .source_metadata
            .iter()
            .find(|m| m.target == self.target)?
            .title
            .as_ref()?;
        std::str::from_utf8(title.as_slice())
            .ok()
            .map(str::to_owned)
    }

    pub(crate) fn browser_source(&self) -> Option<&super::browser_bridge::CapturedSource> {
        self.browser_source.as_ref()
    }
    /// Geometry only: this grants no metadata or pixel access.
    pub(crate) fn crop_owner(
        &self,
        crop: crate::screen::privacy::redact::PixelRect,
    ) -> Option<&Target> {
        let monitor = self.request.monitor.as_ref()?;
        pipeline::display_composite::crop_owner(
            monitor,
            &monitor.approved,
            &self.target,
            self.captured.pixels.width,
            self.captured.pixels.height,
            crop,
        )
    }
    pub(crate) fn display_source(
        &self,
        target: &Target,
    ) -> Option<&super::browser_bridge::CapturedSource> {
        self.display_sources
            .iter()
            .find(|(owner, _)| owner == target)
            .map(|(_, source)| source)
    }
    fn browser_source_current(&self, app: &AppHandle, retained: bool) -> bool {
        // One metadata budget for the batch, rather than one full timeout per window.
        let deadline = Instant::now() + SAMPLE_BUDGET;
        let display_current = self.display_sources.iter().all(|(target, source)| {
            super::browser_bridge::refresh_display_source(
                app,
                source,
                &self.target,
                target,
                self.generation,
                if retained {
                    super::browser_bridge::DisplaySourceUse::StoredMetadata
                } else {
                    super::browser_bridge::DisplaySourceUse::Capture
                },
                deadline,
                &|| Instant::now() < deadline,
            )
            .is_some()
        });
        display_current
            && self.browser_source.as_ref().is_none_or(|source| {
                super::browser_bridge::refresh_source(
                    app,
                    source,
                    &self.target,
                    self.generation,
                    retained,
                )
                .is_some()
            })
    }
    /// True only when the sampled input counters match. This is an invalidation hint,
    /// not proof against animations, remote updates, or every application content change.
    pub fn input_is_unchanged(&self) -> bool {
        self.content_stamp == content_stamp()
    }
    pub(crate) fn content_stamp(&self) -> ContentStamp {
        self.content_stamp
    }
    pub fn expires_at(&self) -> Instant {
        self.request.issued_at + crate::screen::frame::FRAME_TTL
    }
    pub(crate) fn is_display_capture(&self) -> bool {
        self.request.monitor.is_some()
    }
    pub fn tutor_position(&self) -> Option<u32> {
        self.tutor_position.load(Ordering::Acquire).checked_sub(1)
    }
    pub fn set_tutor_position(&self, position: Option<u32>) {
        self.tutor_position.store(
            position
                .filter(|seconds| *seconds <= 86_400)
                .map_or(0, |seconds| seconds + 1),
            Ordering::Release,
        );
    }
    pub fn text(&self) -> &ScreenText {
        self.captured.text.in_image_pixels()
    }
    /// This protocol metadata is explicitly IMAGE LOCAL. Never pass its rectangles into
    /// Windows global-physical-pixel positioning. macOS overlay placement uses Quartz below.
    pub fn server_meta(&self) -> FrameMeta {
        let (w, h) = self.captured.metadata.captured_pixels;
        let (width, height) = self.captured.metadata.encoded_pixels;
        let bounds = ScreenRect {
            left: 0,
            top: 0,
            right: w as i32,
            bottom: h as i32,
        };
        let owner = if self.is_display_capture() {
            self.crop_owner(crate::screen::privacy::redact::PixelRect {
                left: 0,
                top: 0,
                right: w,
                bottom: h,
            })
        } else {
            Some(&self.target)
        };
        FrameMeta {
            kind: if self.request.monitor.is_some() {
                TargetKind::Monitor
            } else {
                TargetKind::Window
            },
            app: owner
                .and_then(|owner| app_policy::wire_name(&owner.process.bundle_id))
                .map(str::to_owned),
            bounds,
            monitor: bounds,
            dpi: 96,
            width,
            height,
            timings: Timings::default(),
            video_playing: owner
                .and_then(|owner| {
                    self.owner_playback(owner).or_else(|| {
                        (*owner == self.target)
                            .then_some(self.playback.as_ref())
                            .flatten()
                    })
                })
                .map(|snapshot| snapshot.playing),
            window: None,
        }
    }
    pub fn image_rect_to_quartz(&self, rect: PixelRect) -> Option<Rect> {
        image_rect_to_quartz(
            self.captured.metadata.quartz_points,
            self.captured.metadata.captured_pixels,
            rect,
        )
    }
    /// Normalized model coordinates refer to the entire image regardless of JPEG downscale.
    pub fn normalized_rect_to_quartz(
        &self,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) -> Option<Rect> {
        normalized_rect_to_quartz(self.captured.metadata.quartz_points, x, y, width, height)
    }
}
fn normalized_rect_to_quartz(
    bounds: Rect,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Option<Rect> {
    Rect::new(x, y, width, height)?;
    if x < 0. || y < 0. || x + width > 1. || y + height > 1. {
        return None;
    }
    Rect::new(
        bounds.x + x * bounds.width,
        bounds.y + y * bounds.height,
        width * bounds.width,
        height * bounds.height,
    )
}
fn image_rect_to_quartz(
    bounds: Rect,
    (width, height): (u32, u32),
    rect: PixelRect,
) -> Option<Rect> {
    if width == 0
        || height == 0
        || rect.left >= rect.right
        || rect.top >= rect.bottom
        || rect.right > width
        || rect.bottom > height
    {
        return None;
    }
    normalized_rect_to_quartz(
        bounds,
        f64::from(rect.left) / f64::from(width),
        f64::from(rect.top) / f64::from(height),
        f64::from(rect.right - rect.left) / f64::from(width),
        f64::from(rect.bottom - rect.top) / f64::from(height),
    )
}

/// Bounded main-queue dispatch. A timed-out queued closure cannot later acquire pixels or
/// authorize anything; it checks revocation before and after read-only metadata work.
fn on_main<T: Send + 'static>(
    app: &AppHandle,
    read: impl FnOnce(&AppHandle, Instant) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    worker()?;
    let deadline = Instant::now() + SAMPLE_BUDGET;
    let live = Arc::new(AtomicBool::new(true));
    let active = live.clone();
    let handle = app.clone();
    let (tx, rx) = mpsc::sync_channel(1);
    app.run_on_main_thread(move || {
        if !active.load(Ordering::Acquire) || Instant::now() >= deadline {
            return;
        }
        let result = read(&handle, deadline);
        if active.load(Ordering::Acquire) && Instant::now() < deadline {
            let _ = tx.send(result);
        }
    })
    .map_err(|_| "Couldn't sample Mac privacy policy.".to_owned())?;
    let result = rx
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .map_err(|_| "Mac privacy checks timed out.".to_owned());
    live.store(false, Ordering::Release);
    result?
}
fn current_config(app: &AppHandle, generation: u64) -> Result<ScreenConfig, String> {
    let runtime = runtime::of(app)?;
    if runtime.generation.load(Ordering::Acquire) != generation {
        return Err("The screen request was cancelled.".into());
    }
    let (config, reset) = runtime.snapshot();
    if reset || !config.is_on() || config.paused {
        return Err("Screen Coach is disabled or paused.".into());
    }
    Ok(config)
}
fn allow_scope(_: &ScreenConfig) -> Result<(), String> {
    Ok(())
}
fn monitor_snapshot(
    app: &AppHandle,
    target: &Target,
    displays: &[Display],
    config: &ScreenConfig,
    allowed: Option<&[Target]>,
    deadline: Instant,
) -> Result<pipeline::Monitor, String> {
    let candidates = super::browser_bridge::display_candidates(app);
    super::display_policy::snapshot(
        app,
        target,
        displays,
        config,
        allowed,
        &candidates,
        deadline,
    )
}
fn filter_monitor(
    app: &AppHandle,
    monitor: &mut Option<pipeline::Monitor>,
    generation: u64,
) -> bool {
    monitor.as_mut().is_none_or(|m| {
        let Some(primary) = m.approved.first().cloned() else {
            return false;
        };
        let current = || current_config(app, generation).is_ok();
        super::display_policy::filter_browsers(m, generation, &current, &|source, deadline| {
            super::browser_bridge::display_capture_probe(
                app, &primary, source, generation, deadline, &current,
            )
        })
    })
}
fn background_sources_current(app: &AppHandle, request: &Request) -> bool {
    background_sources_for(app, request, false)
}
/// Only the already-verified retained-frame path may request stored metadata evidence. The
/// capture sampler always calls background_sources_current, which requires foreground intent.
fn background_sources_for(app: &AppHandle, request: &Request, stored_metadata: bool) -> bool {
    let current = || {
        current_config(app, request.generation).is_ok()
            && request.issued_at.elapsed() < request.timeout
    };
    request.monitor.as_ref().is_none_or(|m| {
        super::display_policy::browsers_current(
            m,
            &request.target,
            request.generation,
            &current,
            &|source, deadline| {
                if stored_metadata {
                    super::browser_bridge::display_stored_probe(
                        app,
                        &request.target,
                        source,
                        request.generation,
                        deadline,
                        &current,
                    )
                } else {
                    super::browser_bridge::display_capture_probe(
                        app,
                        &request.target,
                        source,
                        request.generation,
                        deadline,
                        &current,
                    )
                }
            },
        )
    })
}

fn same_target(
    expected: &Target,
    actual: &Target,
    displays: &[Display],
    actual_displays: &[Display],
) -> bool {
    expected == actual && displays == actual_displays
}
fn discover() -> Result<(Target, Vec<Display>), String> {
    let process = privacy::frontmost_process_identity()
        .ok_or("The foreground application is unavailable.")?;
    let app = target::AppIdentity {
        pid: process.pid,
        bundle_id: Some(process.bundle_id.clone()),
    };
    let window =
        target::frontmost_window_candidate(&app).ok_or("The foreground window is unavailable.")?;
    if !binding::focused_window_matches(process.pid, window.bounds) {
        return Err("The focused window could not be verified.".into());
    }
    // Ambiguous coincident windows cannot be bound with the public AX geometry contract.
    let windows =
        target::visible_windows().ok_or("The visible window inventory is unavailable.")?;
    if windows
        .iter()
        .filter(|w| w.pid == process.pid && w.layer == 0 && w.bounds == window.bounds)
        .count()
        != 1
    {
        return Err("The focused window is ambiguous.".into());
    }
    let displays = target::displays()
        .filter(|d| !d.is_empty())
        .ok_or("Display geometry is unavailable.")?;
    if privacy::frontmost_process_identity().as_ref() != Some(&process) {
        return Err("The foreground application changed.".into());
    }
    Ok((
        Target {
            window_id: window.id,
            process,
            quartz_points: window.bounds,
        },
        displays,
    ))
}
/// Lightweight final positioning guard, main-thread only. Full privacy authorization is
/// sampled on the worker immediately before queuing this final native UI operation.
pub(crate) fn target_is_current_main(app: &AppHandle, expected: &Target, generation: u64) -> bool {
    if unsafe { pthread_main_np() } == 0 || current_config(app, generation).is_err() {
        return false;
    }
    capture::permission_granted()
        && privacy::accessibility_trusted()
        && discover().is_ok_and(|(actual, _)| actual == *expected)
}

/// New display capture authority requires the original foreground source and explicit local
/// multi-window consent. It is separate from retained Card/Draw metadata ownership.
pub(crate) fn display_capture_target_current_main(
    app: &AppHandle,
    primary: &Target,
    source: &Target,
    generation: u64,
) -> bool {
    display_source_current_main(app, primary, source, generation, target_is_current_main)
}
/// Metadata-only companion revalidation for an already-owned redacted Circle frame. This
/// function cannot acquire pixels or be used by the normal capture sampler.
pub(crate) fn display_stored_target_current_main(
    app: &AppHandle,
    primary: &Target,
    source: &Target,
    generation: u64,
) -> bool {
    display_source_current_main(
        app,
        primary,
        source,
        generation,
        stored_metadata_target_current_main,
    )
}
fn display_source_current_main(
    app: &AppHandle,
    primary: &Target,
    source: &Target,
    generation: u64,
    primary_current: fn(&AppHandle, &Target, u64) -> bool,
) -> bool {
    let Ok(config) = current_config(app, generation) else {
        return false;
    };
    if unsafe { pthread_main_np() } == 0
        || !config.privacy.expanded_windows_on()
        || config.privacy.ask_scope != CaptureScope::Monitor
        || primary == source
        || !crate::browser_companion_auth::browser_identifier(&source.process.bundle_id)
        || app_policy::blocked_app(&source.process.bundle_id, &config.privacy.blocked_apps)
            .is_some()
        || !primary_current(app, primary, generation)
        || privacy::process_identity(source.process.pid).as_ref() != Some(&source.process)
    {
        return false;
    }
    let ordinary = super::display_policy::window_current(source, Instant::now() + SAMPLE_BUDGET);
    let expected = primary.quartz_points;
    let display = target::displays().and_then(|displays| {
        displays.into_iter().find(|display| {
            display.points.contains(target::Point {
                x: expected.x + expected.width / 2.,
                y: expected.y + expected.height / 2.,
            })
        })
    });
    let on_display = display.is_some_and(|display| {
        let a = source.quartz_points;
        let b = display.points;
        a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
    });
    on_display
        && ordinary
        && target::visible_windows().is_some_and(|windows| unique_window(source, &windows))
        && privacy::process_identity(source.process.pid).as_ref() == Some(&source.process)
        && current_config(app, generation).is_ok_and(|latest| latest.privacy == config.privacy)
        && primary_current(app, primary, generation)
}

/// Already-captured-frame grant while the student types into the exact bundled Circle card.
/// This never enters the pixel pipeline and cannot authorize a capture or another surface.
pub fn is_stored_current(app: &AppHandle, frame: &NativeFrame) -> bool {
    stored_current(app, frame, false)
}
pub(crate) fn is_preview_current(app: &AppHandle, frame: &NativeFrame) -> bool {
    stored_current(app, frame, true)
}
fn stored_current(app: &AppHandle, frame: &NativeFrame, allow_clip: bool) -> bool {
    if worker().is_err()
        || Instant::now() >= frame.expires_at()
        || frame.target != frame.request.target
        || frame.generation != frame.request.generation
    {
        return false;
    }
    let current =
        || Instant::now() < frame.expires_at() && current_config(app, frame.generation).is_ok();
    current()
        && frame.browser_source_current(app, true)
        && stored_frame_current(app, frame, None, &current, allow_clip)
        && frame.browser_source_current(app, true)
        && current()
}
pub(crate) fn stored_target_current_main(
    app: &AppHandle,
    target: &Target,
    generation: u64,
) -> bool {
    stored_target_main(app, target, generation, false)
}
pub(crate) fn stored_metadata_target_current_main(
    app: &AppHandle,
    target: &Target,
    generation: u64,
) -> bool {
    stored_target_main(app, target, generation, true)
}
fn stored_focus_allowed(
    surface: super::overlay::Surface,
    drawing_keyboard: bool,
    allow_clip: bool,
) -> bool {
    match surface {
        super::overlay::Surface::Card => true,
        super::overlay::Surface::Draw => drawing_keyboard,
        super::overlay::Surface::Clip => allow_clip,
        _ => false,
    }
}
fn stored_target_main(app: &AppHandle, target: &Target, generation: u64, allow_clip: bool) -> bool {
    if unsafe { pthread_main_np() } == 0
        || current_config(app, generation).is_err()
        || !capture::permission_granted()
        || !privacy::accessibility_trusted()
    {
        return false;
    }
    let owns_focus = [
        super::overlay::Surface::Card,
        super::overlay::Surface::Draw,
        super::overlay::Surface::Clip,
    ]
    .into_iter()
    .any(|surface| {
        let drawing_keyboard = !matches!(surface, super::overlay::Surface::Draw)
            || super::drawing::keyboard_active(app);
        if !stored_focus_allowed(surface, drawing_keyboard, allow_clip) {
            return false;
        }
        let Some(window) = app.get_webview_window(surface.label()) else {
            return false;
        };
        if super::overlay::require_surface(&window, surface).is_err() {
            return false;
        }
        let mut key = false;
        super::panel::with_window(&window, |native| {
            key = native.isKeyWindow() && native.isVisible();
        });
        key
    });
    if !owns_focus {
        return false;
    }
    let additional_current =
        if app_policy::classify_app(&target.process.bundle_id) == app_policy::AppClass::Unknown {
            let deadline = Instant::now() + SAMPLE_BUDGET;
            super::native_support::window(app, target, deadline).is_some_and(|grant| {
                privacy::approved_focus(&target.process, &grant, true).focus
                    == crate::screen::privacy::Focus::Ordinary
                    && super::native_support::still_current(app, &grant, target, deadline)
            })
        } else {
            true
        };
    owns_focus
        && additional_current
        && privacy::process_identity(target.process.pid).as_ref() == Some(&target.process)
        && target::visible_windows().is_some_and(|windows| unique_window(target, &windows))
}

fn unique_window(target: &Target, windows: &[target::WindowSnapshot]) -> bool {
    let mut matching = windows.iter().filter(|window| {
        window.pid == target.process.pid
            && window.bounds == target.quartz_points
            && window.layer == 0
    });
    matching
        .next()
        .is_some_and(|window| window.id == target.window_id)
        && matching.next().is_none()
}
fn call_evidence(pause: bool, state: call_signals::SignalState) -> Evidence {
    if !pause {
        return Evidence::DisabledByLocalPolicy;
    }
    match state {
        call_signals::SignalState::KnownSignalsIdle => Evidence::KnownSignalsIdle,
        call_signals::SignalState::Active => Evidence::Present,
        call_signals::SignalState::Unknown => Evidence::Unknown,
    }
}
fn browser_mode_for_request(app: &AppHandle, request: &Request) -> super::browser_mode::Mode {
    use super::browser_mode::{self, FocusRequest, Mode};
    if super::browser_bridge::probe(app, &request.target, request.generation, false).is_some() {
        return Mode::Normal;
    }
    if !app_policy::has_inspected_browser_dictionary(&request.target.process.bundle_id) {
        return Mode::Unknown;
    }
    let target = request.target.clone();
    let generation = request.generation;
    if !on_main(app, move |app, _| {
        Ok(target_is_current_main(app, &target, generation))
    })
    .unwrap_or(false)
    {
        return Mode::Unknown;
    }
    let valid = || {
        current_config(app, request.generation).is_ok()
            && request.issued_at.elapsed() < request.timeout
    };
    let focus = FocusRequest {
        pid: request.target.process.pid,
        bundle: request.target.process.bundle_id.clone(),
        launch: (f64::from_bits(request.target.process.launch_time_bits) + 978307200.).to_string(),
        cg_window_id: request.target.window_id,
        generation: request.generation,
    };
    let mode = browser_mode::sample_native(&focus, request.target.quartz_points, &valid);
    let target = request.target.clone();
    let generation = request.generation;
    if !valid()
        || !on_main(app, move |app, _| {
            Ok(target_is_current_main(app, &target, generation))
        })
        .unwrap_or(false)
    {
        return Mode::Unknown;
    }
    mode
}
fn source_request(request: &Request, source_id: Option<u32>) -> Result<Request, String> {
    let mut scoped = request.clone();
    if let Some(id) = source_id {
        let monitor = scoped.monitor.as_mut().ok_or("Missing source inventory.")?;
        if monitor
            .approved
            .iter()
            .filter(|t| t.window_id == id)
            .count()
            != 1
        {
            return Err("The acquired window was not approved.".into());
        }
        monitor
            .approved
            .retain(|t| t == &request.target || t.window_id == id);
    }
    Ok(scoped)
}
fn sample_monitor(
    app: &AppHandle,
    request: &Request,
    actual: &Target,
    displays: &[Display],
    config: &ScreenConfig,
    source_id: Option<u32>,
    deadline: Instant,
) -> Result<pipeline::Monitor, String> {
    let Some(id) = source_id else {
        return monitor_snapshot(
            app,
            actual,
            displays,
            config,
            request.monitor.as_ref().map(|m| m.approved.as_slice()),
            deadline,
        );
    };
    let expected = request
        .monitor
        .as_ref()
        .ok_or("Missing display source inventory.")?;
    let source = expected
        .approved
        .iter()
        .find(|t| t.window_id == id)
        .ok_or("The acquired source changed.")?;
    if expected.approved.len() > 1 && !config.privacy.expanded_windows_on() {
        return Err("Additional-window consent was withdrawn.".into());
    }
    let additional = super::native_support::window(app, source, deadline);
    if !super::display_policy::inventory_current(expected)
        || privacy::process_identity(source.process.pid).as_ref() != Some(&source.process)
        || app_policy::blocked_app(&source.process.bundle_id, &config.privacy.blocked_apps)
            .is_some()
        || !(additional.is_some()
            || app_policy::is_capture_native(&source.process.bundle_id)
            || app_policy::classify_app(&source.process.bundle_id) == app_policy::AppClass::Browser)
        || (source != &request.target
            && additional.is_none()
            && !super::display_policy::window_current(source, deadline))
        || Instant::now() >= deadline
    {
        return Err("An acquired window failed its current privacy proof.".into());
    }
    Ok(expected.clone())
}

fn sample(
    app: &AppHandle,
    request: &Request,
    displays: &[Display],
    indicator: Option<IndicatorCheck>,
) -> Result<PolicyProof, String> {
    sample_at(app, request, displays, indicator, None)
}
/// Source callbacks recheck just that source's AX tree. Full policy checks before and after
/// composition still inspect the complete batch before OCR, encoding or delivery.
fn sample_at(
    app: &AppHandle,
    request: &Request,
    displays: &[Display],
    indicator: Option<IndicatorCheck>,
    source_id: Option<u32>,
) -> Result<PolicyProof, String> {
    let scoped = source_request(request, source_id)?;
    if !background_sources_current(app, &scoped) {
        return Err("An included browser window changed or became private.".into());
    }
    let browser_mode = browser_mode_for_request(app, request);
    let req = request.clone();
    let expected_displays = displays.to_vec();
    on_main(app, move |app, deadline| {
        let config = current_config(app, req.generation)?;
        allow_scope(&config)?;
        if config.privacy.redaction != req.rules
            || config.privacy.pause_during_calls != req.pause_during_calls
        {
            return Err("Capture privacy settings changed.".into());
        }
        let screen_permission = capture::permission_granted();
        let accessibility_permission = privacy::accessibility_trusted();
        if !screen_permission || !accessibility_permission {
            return Err("Screen Recording and Accessibility permissions are required.".into());
        }
        let (actual, actual_displays) = discover()?;
        let monitor = if config.privacy.ask_scope == CaptureScope::Monitor {
            Some(sample_monitor(
                app,
                &req,
                &actual,
                &actual_displays,
                &config,
                source_id,
                deadline,
            )?)
        } else {
            None
        };
        if monitor != req.monitor {
            return Err("The visible-window capture inventory changed.".into());
        }
        if !same_target(&req.target, &actual, &expected_displays, &actual_displays) {
            return Err("The capture target changed.".into());
        }
        let additional = super::native_support::window(app, &req.target, deadline);
        let focus = if let Some(grant) = &additional {
            privacy::approved_focus(&req.target.process, grant, false)
        } else if browser_mode == super::browser_mode::Mode::Normal {
            privacy::companion_focus(&req.target.process, false)
        } else {
            privacy::snapshot(&req.target.process)
        };
        let class = app_policy::classify_app(&req.target.process.bundle_id);
        let blocked_application = if class == app_policy::AppClass::Blocked
            || app_policy::blocked_app(&req.target.process.bundle_id, &config.privacy.blocked_apps)
                .is_some()
        {
            Evidence::Present
        } else if additional.is_some()
            || app_policy::is_capture_native(&req.target.process.bundle_id)
            || (class == app_policy::AppClass::Browser
                && browser_mode == super::browser_mode::Mode::Normal)
        {
            Evidence::Clear
        } else {
            Evidence::Unknown
        };
        let private_browsing = match focus.private_browsing {
            app_policy::PrivateState::NotApplicableSupportedNative => Evidence::Clear,
            app_policy::PrivateState::RequiresBrowserEvidence => match browser_mode {
                super::browser_mode::Mode::Normal => Evidence::Clear,
                super::browser_mode::Mode::Private => Evidence::Present,
                _ => Evidence::Unknown,
            },
            _ => Evidence::Unknown,
        };
        let valid = || Instant::now() < deadline && current_config(app, req.generation).is_ok();
        let call_or_share = if req.pause_during_calls {
            call_evidence(true, call_signals::sample(deadline, &valid).state)
        } else {
            Evidence::DisabledByLocalPolicy
        };
        let (after, after_displays) = discover()?;
        if req.monitor.is_some()
            && Some(sample_monitor(
                app,
                &req,
                &after,
                &after_displays,
                &config,
                source_id,
                deadline,
            )?) != req.monitor
        {
            return Err(
                "The visible-window capture inventory changed during privacy checks.".into(),
            );
        }
        if !same_target(&req.target, &after, &expected_displays, &after_displays) || !valid() {
            return Err("The capture target changed during privacy checks.".into());
        }
        if additional.as_ref().is_some_and(|grant| {
            !super::native_support::still_current(app, grant, &req.target, deadline)
        }) {
            return Err("The approved native application changed or lost its window proof.".into());
        }
        let indicator_presented = indicator.map(|i| i.is_presented()).unwrap_or(false);
        // Initial metadata-only preflight has no indicator; it is never handed to pipeline.
        let session = app
            .try_state::<CaptureSession>()
            .ok_or("Mac capture is not initialized.")?;
        // Preserve Rust 1.90 support: the renamed try_update requires Rust 1.95.
        #[allow(deprecated)]
        let serial = session
            .serial
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| n.checked_add(1))
            .map_err(|_| "Mac capture serial exhausted.")?
            + 1;
        Ok(PolicyProof {
            monitor,
            sampled_at: Instant::now(),
            sampled_on_main_queue: true,
            serial,
            target: actual,
            intent: req.intent,
            generation: req.generation,
            opted_in: config.is_on(),
            paused: config.paused,
            screen_permission: capture::permission_granted(),
            accessibility_permission: privacy::accessibility_trusted(),
            indicator_presented,
            focus: focus.focus,
            blocked_application,
            private_browsing,
            call_or_share,
            pause_during_calls: config.privacy.pause_during_calls,
        })
    })
}
fn policy_error(_: pipeline::Error) -> String {
    "Screen capture stopped because a current permission, privacy, target, indicator or session check could not be verified.".into()
}

pub fn capture_window(
    app: &AppHandle,
    intent: Intent,
    generation: u64,
) -> Result<NativeFrame, String> {
    let _timing = crate::mac_log::span(crate::mac_log::Phase::Capture);
    worker()?;
    let issued_at = Instant::now();
    let input_stamp = content_stamp();
    let (config, target, displays, mut monitor) = on_main(app, move |app, deadline| {
        let config = current_config(app, generation)?;
        allow_scope(&config)?;
        if !capture::permission_granted() || !privacy::accessibility_trusted() {
            return Err("Screen Recording and Accessibility permissions are required.".into());
        }
        let (target, displays) = discover()?;
        let monitor = if config.privacy.ask_scope == CaptureScope::Monitor {
            Some(monitor_snapshot(
                app, &target, &displays, &config, None, deadline,
            )?)
        } else {
            None
        };
        Ok((config, target, displays, monitor))
    })?;
    if !filter_monitor(app, &mut monitor, generation) {
        return Err("The display's browser privacy check was cancelled.".into());
    }
    let request = Request {
        target: target.clone(),
        monitor,
        intent,
        generation,
        issued_at,
        timeout: REQUEST_BUDGET,
        rules: config.privacy.redaction,
        pause_during_calls: config.privacy.pause_during_calls,
    };
    let runtime = runtime::of(app)?;
    // Validate before even displaying an indicator. This preflight obtains no pixels.
    pipeline::revalidate_metadata(&request, &runtime.generation, &mut |r, _| {
        sample(app, r, &displays, None).map_err(|_| pipeline::Error::PolicyUnavailable)
    })
    .map_err(policy_error)?;
    let multiple_sources = request
        .monitor
        .as_ref()
        .is_some_and(|m| m.approved.len() > 1);
    // Pin source identity before pixels. A later normal tab in this native window cannot
    // become the provenance or retained authority for the captured document.
    let browser_source =
        if app_policy::classify_app(&target.process.bundle_id) == app_policy::AppClass::Browser {
            super::browser_bridge::capture_source(app, &target, generation)
        } else {
            None
        };
    let display_sources = if multiple_sources {
        request
            .monitor
            .as_ref()
            .into_iter()
            .flat_map(|m| &m.approved)
            .filter(|owner| {
                **owner != target
                    && app_policy::classify_app(&owner.process.bundle_id)
                        == app_policy::AppClass::Browser
            })
            .filter_map(|owner| {
                super::browser_bridge::capture_display_source(
                    app,
                    &target,
                    owner,
                    generation,
                    request.issued_at + request.timeout,
                    &|| true,
                )
                .map(|source| (owner.clone(), source))
            })
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let source_current = |source_id: Option<u32>| {
        display_sources
            .iter()
            .filter(|(owner, _)| source_id.is_none_or(|id| id == owner.window_id))
            .all(|(owner, source)| {
                super::browser_bridge::refresh_display_source(
                    app,
                    source,
                    &target,
                    owner,
                    generation,
                    super::browser_bridge::DisplaySourceUse::Capture,
                    request.issued_at + request.timeout,
                    &|| true,
                )
                .is_some()
            })
            && browser_source
                .as_ref()
                .filter(|_| source_id.is_none_or(|id| id == target.window_id))
                .is_none_or(|source| {
                    super::browser_bridge::refresh_source_before(
                        app,
                        source,
                        &target,
                        generation,
                        false,
                        request.issued_at + request.timeout,
                    )
                    .is_some()
                })
    };
    let indicator = Indicator::begin(
        request
            .monitor
            .as_ref()
            .map(|m| m.bounds)
            .unwrap_or(target.quartz_points),
    )
    .map_err(|_| "The capture indicator could not be shown.")?;
    let check = indicator.check_handle();
    indicator
        .wait_presented(&mut || {
            pipeline::revalidate_metadata(&request, &runtime.generation, &mut |r, _| {
                sample(app, r, &displays, None).map_err(|_| pipeline::Error::PolicyUnavailable)
            })
            .is_ok()
        })
        .map_err(|_| "The capture indicator was not presented in time.")?;
    let mut source_metadata = Vec::new();
    let mut captured_at = SystemTime::now();
    let mut metadata_budget = Duration::from_secs(3);
    let mut sample_source = |owner: &Target| {
        let started = Instant::now();
        let deadline = (started + metadata_budget.min(Duration::from_millis(750)))
            .min(request.issued_at + request.timeout);
        let source = if *owner == target {
            browser_source.as_ref()
        } else {
            display_sources
                .iter()
                .find(|(t, _)| t == owner)
                .map(|(_, s)| s)
        };
        let playback = source.and_then(|source| {
            super::browser_bridge::captured_playback(
                app, source, &target, owner, generation, false, deadline,
            )
        });
        let title = if *owner == target {
            super::source_meta::capture_primary_title(app, owner, generation, deadline)
        } else {
            None
        };
        metadata_budget = metadata_budget.saturating_sub(started.elapsed());
        (playback, title)
    };
    let mut acquire = |owner: &Target, guard: &mut dyn FnMut() -> bool| {
        if !guard() {
            return Err(capture::Error::Cancelled);
        }
        let before = sample_source(owner);
        if !guard() {
            return Err(capture::Error::Cancelled);
        }
        let source_captured_at = SystemTime::now();
        if *owner == target {
            captured_at = source_captured_at;
        }
        let pixels = capture::capture(
            capture::Target::Window {
                id: owner.window_id,
                pid: owner.process.pid,
                bounds: owner.quartz_points,
            },
            guard,
        )?;
        let after = sample_source(owner);
        if !guard() {
            return Err(capture::Error::Cancelled);
        }
        source_metadata.push(super::capture_provenance::SourceMetadata {
            target: owner.clone(),
            captured_at: source_captured_at,
            playback: super::capture_provenance::stable_playback(before.0, after.0),
            title: super::capture_provenance::stable_title(before.1, after.1),
        });
        Ok(pixels)
    };
    let mut service = super::capture_provenance::ObservedService {
        acquire: &mut acquire,
    };
    let captured = pipeline::run(
        &mut service,
        &request,
        &runtime.generation,
        &mut |r, stage| {
            let source_id = match stage {
                pipeline::Checkpoint::DuringSourceCapture(id) => Some(id),
                _ => None,
            };
            if !source_current(source_id) {
                return Err(pipeline::Error::PolicyUnavailable);
            }
            let proof = sample_at(app, r, &displays, Some(check), source_id)
                .map_err(|_| pipeline::Error::PolicyUnavailable)?;
            if !source_current(source_id) {
                return Err(pipeline::Error::PolicyUnavailable);
            }
            Ok(proof)
        },
    )
    .map_err(policy_error)?;
    drop(indicator);
    if content_stamp() != input_stamp {
        return Err("The screen content changed during capture.".into());
    }
    let playback = source_metadata
        .iter()
        .find(|m| m.target == target)
        .and_then(|m| m.playback.clone());
    if content_stamp() != input_stamp || !source_current(None) {
        return Err(
            "The screen content or browser document changed during capture metadata checks.".into(),
        );
    }
    Ok(NativeFrame {
        captured,
        target,
        generation,
        request,
        displays,
        content_stamp: input_stamp,
        playback,
        browser_source,
        display_sources,
        source_metadata,
        captured_at,
        tutor_position: AtomicU32::new(0),
    })
}

/// Call from a worker immediately before transport, persistence, or drawing a delayed result.
/// A prior successful call is never reusable authorization for a later asynchronous use.
pub fn is_current(app: &AppHandle, frame: &NativeFrame) -> bool {
    if worker().is_err()
        || frame.generation != frame.request.generation
        || frame.target != frame.request.target
    {
        return false;
    }
    let Ok(runtime) = runtime::of(app) else {
        return false;
    };
    if frame.request.issued_at.elapsed() >= crate::screen::frame::FRAME_TTL
        || !frame.browser_source_current(app, false)
    {
        return false;
    }
    let mut request = frame.request.clone();
    request.issued_at = Instant::now();
    pipeline::revalidate_metadata(&request, &runtime.generation, &mut |r, _| {
        sample(app, r, &frame.displays, None).map_err(|_| pipeline::Error::PolicyUnavailable)
    })
    .is_ok()
        && frame.browser_source_current(app, false)
        && Instant::now() < frame.expires_at()
}

/// Fresh target/privacy authorization for metadata-only annotation watching. It never grants
/// permission to acquire a new frame; capture_window establishes its own indicator lease.
pub fn is_target_current(app: &AppHandle, target: &Target, generation: u64) -> bool {
    if worker().is_err() {
        return false;
    }
    let expected = target.clone();
    let Ok((config, displays, mut monitor)) = on_main(app, move |app, deadline| {
        let config = current_config(app, generation)?;
        allow_scope(&config)?;
        let (actual, displays) = discover()?;
        if actual != expected {
            return Err("The annotation target changed.".into());
        }
        let monitor = if config.privacy.ask_scope == CaptureScope::Monitor {
            Some(monitor_snapshot(
                app, &actual, &displays, &config, None, deadline,
            )?)
        } else {
            None
        };
        Ok((config, displays, monitor))
    }) else {
        return false;
    };
    if !filter_monitor(app, &mut monitor, generation) {
        return false;
    }
    let request = Request {
        target: target.clone(),
        monitor,
        intent: Intent::Ask,
        generation,
        issued_at: Instant::now(),
        timeout: REQUEST_BUDGET,
        rules: config.privacy.redaction,
        pause_during_calls: config.privacy.pause_during_calls,
    };
    let Ok(runtime) = runtime::of(app) else {
        return false;
    };
    pipeline::revalidate_metadata(&request, &runtime.generation, &mut |r, _| {
        sample(app, r, &displays, None).map_err(|_| pipeline::Error::PolicyUnavailable)
    })
    .is_ok()
}

#[cfg(test)]
mod tests {
    use super::super::privacy::ProcessIdentity;
    use super::*;
    #[test]
    fn clip_focus_is_metadata_only_and_never_extends_circle_presentation() {
        use super::super::overlay::Surface;
        assert!(!stored_focus_allowed(Surface::Clip, true, false));
        assert!(stored_focus_allowed(Surface::Clip, true, true));
        for mode in [false, true] {
            assert!(stored_focus_allowed(Surface::Card, false, mode));
            assert!(!stored_focus_allowed(Surface::Draw, false, mode));
            assert!(stored_focus_allowed(Surface::Draw, true, mode));
            for surface in [
                Surface::Ink,
                Surface::Quiz,
                Surface::Notes,
                Surface::Pointer,
            ] {
                assert!(!stored_focus_allowed(surface, true, mode));
            }
        }
    }
    fn target() -> Target {
        Target {
            window_id: 99,
            process: ProcessIdentity {
                pid: 42,
                bundle_id: "com.apple.TextEdit".into(),
                launch_time_bits: 1000f64.to_bits(),
            },
            quartz_points: Rect::new(-1440., -200., 1000., 500.).unwrap(),
        }
    }
    fn retained_fixture(issued_at: Instant) -> Arc<NativeFrame> {
        let target = target();
        Arc::new(NativeFrame {
            captured: pipeline::Captured {
                jpeg: crate::screen::secret::SecretBytes::zeroed(0),
                pixels: crate::screen::image::Pixels {
                    width: 1,
                    height: 1,
                    channels: 4,
                    data: crate::screen::secret::SecretBytes::zeroed(4),
                },
                blacked_out: vec![],
                text: pipeline::LocalText::default(),
                metadata: pipeline::Metadata {
                    quartz_points: target.quartz_points,
                    captured_pixels: (1, 1),
                    encoded_pixels: (1, 1),
                    generation: 7,
                    intent: Intent::Circle,
                },
            },
            request: Request {
                target: target.clone(),
                monitor: None,
                intent: Intent::Circle,
                generation: 7,
                issued_at,
                timeout: REQUEST_BUDGET,
                rules: Default::default(),
                pause_during_calls: true,
            },
            target,
            generation: 7,
            displays: vec![],
            content_stamp: ContentStamp([0; 4]),
            playback: None,
            browser_source: None,
            display_sources: vec![],
            source_metadata: vec![],
            captured_at: SystemTime::UNIX_EPOCH + Duration::from_secs(100),
            tutor_position: AtomicU32::new(0),
        })
    }
    fn display_crop_fixture() -> NativeFrame {
        let mut frame = Arc::try_unwrap(retained_fixture(Instant::now()))
            .ok()
            .unwrap();
        frame.target.quartz_points = Rect::new(-6., 1., 4., 2.).unwrap();
        frame.request.target = frame.target.clone();
        let bounds = Rect::new(-10., 0., 8., 4.).unwrap();
        frame.request.monitor = Some(pipeline::Monitor {
            id: 1,
            bounds,
            windows: vec![pipeline::VisibleWindow {
                id: frame.target.window_id,
                pid: frame.target.process.pid,
                bounds: frame.target.quartz_points,
                layer: 0,
            }],
            approved: vec![frame.target.clone()],
        });
        frame.captured.pixels.width = 16;
        frame.captured.pixels.height = 8;
        frame.captured.pixels.data = crate::screen::secret::SecretBytes::zeroed(16 * 8 * 4);
        frame.captured.metadata.quartz_points = bounds;
        frame.captured.metadata.captured_pixels = (16, 8);
        frame.captured.metadata.encoded_pixels = (8, 4);
        frame
    }
    fn crop(
        left: u32,
        top: u32,
        right: u32,
        bottom: u32,
    ) -> crate::screen::privacy::redact::PixelRect {
        crate::screen::privacy::redact::PixelRect {
            left,
            top,
            right,
            bottom,
        }
    }
    #[test]
    fn capture_time_and_native_title_belong_to_the_original_source() {
        let mut frame = display_crop_fixture();
        let original = frame.target.clone();
        let original_time = SystemTime::UNIX_EPOCH + Duration::from_secs(200);
        frame
            .source_metadata
            .push(super::super::capture_provenance::SourceMetadata {
                target: original.clone(),
                captured_at: original_time,
                playback: None,
                title: Some(crate::screen::secret::SecretBytes::from_vec(
                    b"Original document".to_vec(),
                )),
            });
        assert_eq!(frame.owner_captured_at(&original), original_time);
        assert_eq!(frame.primary_title().as_deref(), Some("Original document"));
        // Moving to another native target cannot retarget the captured title or date.
        frame.target.window_id += 1;
        assert_eq!(frame.primary_title(), None);
        assert_eq!(frame.owner_captured_at(&frame.target), frame.captured_at());
        assert_eq!(frame.owner_captured_at(&original), original_time);
    }
    #[test]
    fn full_display_metadata_requires_a_single_pixel_owner() {
        let mut frame = display_crop_fixture();
        assert_eq!(frame.server_meta().app, None); // black surrounding pixels
        frame.target.quartz_points = frame.captured.metadata.quartz_points;
        frame.request.target = frame.target.clone();
        let monitor = frame.request.monitor.as_mut().unwrap();
        monitor.windows[0].bounds = frame.target.quartz_points;
        monitor.approved[0] = frame.target.clone();
        assert_eq!(frame.server_meta().app.as_deref(), Some("textedit.exe"));
        monitor_unapproved_occluder(&mut frame);
        assert_eq!(frame.server_meta().app, None);
    }
    fn monitor_unapproved_occluder(frame: &mut NativeFrame) {
        frame.request.monitor.as_mut().unwrap().windows.insert(
            0,
            pipeline::VisibleWindow {
                id: 999,
                pid: 999,
                bounds: Rect::new(-9., 1., 1., 1.).unwrap(),
                layer: 1,
            },
        );
    }
    #[test]
    fn one_source_monitor_stays_display_capture_with_monitor_local_crop_coordinates() {
        let window = retained_fixture(Instant::now());
        assert!(!window.is_display_capture());
        assert!(window.crop_owner(crop(0, 0, 1, 1)).is_none());
        let frame = display_crop_fixture();
        assert!(frame.is_display_capture());
        assert_eq!(frame.request.monitor.as_ref().unwrap().approved.len(), 1);
        // Retina captured-image pixels, offset from monitor origin, not window-local
        // coordinates or the smaller JPEG's encoded dimensions.
        assert_eq!(frame.crop_owner(crop(8, 2, 16, 6)), Some(&frame.target));
        assert!(frame.crop_owner(crop(0, 0, 8, 4)).is_none());
        assert!(frame.crop_owner(crop(0, 0, 16, 8)).is_none());
    }
    #[test]
    fn display_frame_crop_owner_falls_back_for_mixed_or_occluded_pixels() {
        let mut frame = display_crop_fixture();
        frame.target.quartz_points = Rect::new(-6., 0., 4., 4.).unwrap();
        frame.request.target = frame.target.clone();
        let mut other = frame.target.clone();
        other.window_id += 1;
        other.process.pid += 1;
        other.quartz_points = Rect::new(-10., 0., 4., 4.).unwrap();
        let monitor = frame.request.monitor.as_mut().unwrap();
        monitor.approved = vec![frame.target.clone(), other.clone()];
        monitor.windows = vec![
            pipeline::VisibleWindow {
                id: 999,
                pid: 999,
                bounds: Rect::new(-9., 1., 1., 1.).unwrap(),
                layer: 1,
            },
            pipeline::VisibleWindow {
                id: frame.target.window_id,
                pid: frame.target.process.pid,
                bounds: frame.target.quartz_points,
                layer: 0,
            },
            pipeline::VisibleWindow {
                id: other.window_id,
                pid: other.process.pid,
                bounds: other.quartz_points,
                layer: 0,
            },
        ];
        assert!(frame.is_display_capture());
        assert_eq!(frame.request.monitor.as_ref().unwrap().approved.len(), 2);
        assert_eq!(frame.crop_owner(crop(8, 0, 16, 8)), Some(&frame.target));
        assert_eq!(frame.crop_owner(crop(0, 0, 2, 8)), Some(&other));
        assert!(frame.crop_owner(crop(6, 0, 10, 8)).is_none());
        assert!(frame.crop_owner(crop(0, 0, 8, 8)).is_none());
        assert!(frame.crop_owner(crop(2, 2, 4, 4)).is_none());
        assert!(frame.crop_owner(crop(0, 0, 17, 8)).is_none());
    }
    #[test]
    fn source_callbacks_scope_browser_checks_without_mutating_the_original_batch() {
        let frame = retained_fixture(Instant::now());
        let mut request = frame.request.clone();
        let primary = request.target.clone();
        let mut second = primary.clone();
        second.window_id += 1;
        second.quartz_points.x += 100.;
        let mut third = primary.clone();
        third.window_id += 2;
        third.quartz_points.x += 200.;
        let approved = vec![primary.clone(), second.clone(), third.clone()];
        let windows = approved
            .iter()
            .map(|t| pipeline::VisibleWindow {
                id: t.window_id,
                pid: t.process.pid,
                bounds: t.quartz_points,
                layer: 0,
            })
            .collect::<Vec<_>>();
        request.monitor = Some(pipeline::Monitor {
            id: 1,
            bounds: Rect::new(0., 0., 1000., 1000.).unwrap(),
            windows,
            approved,
        });
        let scoped = source_request(&request, Some(second.window_id)).unwrap();
        assert_eq!(scoped.monitor.as_ref().unwrap().approved, [primary, second]);
        assert_eq!(request.monitor.as_ref().unwrap().approved.len(), 3);
        assert_eq!(
            scoped.monitor.as_ref().unwrap().windows,
            request.monitor.as_ref().unwrap().windows
        );
        assert!(source_request(&request, Some(u32::MAX)).is_err());
        request
            .monitor
            .as_mut()
            .unwrap()
            .approved
            .push(third.clone());
        assert!(source_request(&request, Some(third.window_id)).is_err());
        request.monitor = None;
        assert!(source_request(&request, Some(third.window_id)).is_err());
    }

    #[test]
    fn multi_window_frame_never_claims_only_the_foreground_app_as_its_source() {
        let mut frame = Arc::try_unwrap(retained_fixture(Instant::now()))
            .ok()
            .unwrap();
        let mut other = frame.target.clone();
        other.window_id += 1;
        other.process.pid += 1;
        frame.request.monitor = Some(pipeline::Monitor {
            id: 1,
            bounds: frame.target.quartz_points,
            windows: vec![],
            approved: vec![frame.target.clone(), other],
        });
        assert!(frame.server_meta().app.is_none());
    }
    #[test]
    fn retained_circle_is_exact_frame_owned_and_revoked_on_owner_drop() {
        let now = Instant::now();
        let frame = retained_fixture(now - Duration::from_secs(120));
        assert!(!frame_time_live(&frame, None, now));
        let owner = CircleRetention {
            state: Arc::new(RetainedCircle {
                frame: frame.clone(),
                credential: [1; 32],
                alive: AtomicBool::new(true),
            }),
        };
        let grant = owner.grant();
        assert!(frame_time_live(&frame, Some(&grant), now));
        let other = retained_fixture(now);
        assert!(!frame_time_live(&other, Some(&grant), now));
        assert!(frame_time_live(&other, None, now));
        drop(owner);
        assert!(!grant.live());
        assert!(!frame_time_live(&frame, Some(&grant), now));
    }
    #[test]
    fn stored_provenance_refuses_a_coincident_replacement_document() {
        let original = target();
        let window = target::WindowSnapshot {
            id: original.window_id,
            pid: original.process.pid,
            bounds: original.quartz_points,
            layer: 0,
            alpha: Some(1.),
        };
        assert!(unique_window(&original, std::slice::from_ref(&window)));
        let mut replacement = window.clone();
        replacement.id += 1;
        assert!(!unique_window(&original, &[window, replacement.clone()]));
        assert!(!unique_window(&original, &[replacement]));
    }
    #[test]
    fn retina_image_local_mapping_keeps_negative_quartz_origin() {
        let rect = PixelRect {
            left: 100,
            top: 40,
            right: 300,
            bottom: 140,
        };
        assert_eq!(
            image_rect_to_quartz(target().quartz_points, (2000, 1000), rect),
            Rect::new(-1390., -180., 100., 50.)
        );
        assert_eq!(
            image_rect_to_quartz(
                target().quartz_points,
                (2000, 1000),
                PixelRect {
                    left: 0,
                    top: 0,
                    right: 2000,
                    bottom: 1000
                }
            ),
            Some(target().quartz_points)
        );
        assert!(image_rect_to_quartz(
            target().quartz_points,
            (2000, 1000),
            PixelRect {
                left: 0,
                top: 0,
                right: 2001,
                bottom: 1000
            }
        )
        .is_none());
        assert!(normalized_rect_to_quartz(target().quartz_points, f64::NAN, 0., 1., 1.).is_none());
    }
    #[test]
    fn exact_launch_window_bounds_and_display_topology_must_remain_bound() {
        let original = target();
        let display = Display::new(
            1,
            Rect::new(-1440., -200., 1440., 900.).unwrap(),
            2880,
            1800,
        )
        .unwrap();
        assert!(same_target(&original, &target(), &[display], &[display]));
        for variant in 0..5 {
            let mut changed = target();
            match variant {
                0 => changed.window_id += 1,
                1 => changed.process.pid += 1,
                2 => changed.process.launch_time_bits += 1,
                3 => changed.process.bundle_id.push('x'),
                _ => changed.quartz_points.x += 1.,
            }
            assert!(!same_target(&original, &changed, &[display], &[display]));
        }
        let mut changed = display;
        changed.pixel_width /= 2;
        assert!(!same_target(&original, &target(), &[display], &[changed]));
        assert!(!same_target(&original, &target(), &[display], &[]));
    }
    #[test]
    fn local_call_optout_is_distinct_from_limited_idle_and_unknown() {
        use call_signals::SignalState::*;
        assert_eq!(
            call_evidence(true, KnownSignalsIdle),
            Evidence::KnownSignalsIdle
        );
        assert_eq!(call_evidence(true, Active), Evidence::Present);
        assert_eq!(call_evidence(true, Unknown), Evidence::Unknown);
        for state in [KnownSignalsIdle, Active, Unknown] {
            assert_eq!(call_evidence(false, state), Evidence::DisabledByLocalPolicy);
        }
    }
    #[test]
    fn monitor_scope_is_supported_by_explicit_monitor_snapshot() {
        let mut config = ScreenConfig::default();
        assert!(allow_scope(&config).is_ok());
        config.privacy.ask_scope = CaptureScope::Monitor;
        assert!(allow_scope(&config).is_ok());
    }
}
