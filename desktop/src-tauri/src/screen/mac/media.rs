//! Fixed public native-player dictionaries and exact foreground YouTube AX controls.
//! Idle setup never starts osascript. Only the local island's explicit panel/control intent
//! enables AppleEvents. Unknown or ambiguous browser/player evidence always refuses.
use super::overlay;
use crate::screen::{
    music::{Control, MusicView, NowPlaying},
    surfaces::Surface,
};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc::{self, SyncSender},
    Arc, Mutex,
};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

#[path = "apple_art.rs"]
mod apple_art;
#[path = "browser_media.rs"]
mod browser;
#[path = "companion_media.rs"]
mod companion;
#[path = "media_ipc.rs"]
mod ipc;
#[path = "media_read.rs"]
mod read_policy;

const SCRIPT: &str = include_str!("media.js");
const LIMIT: u64 = 8192;
const TIMEOUT: Duration = Duration::from_secs(3);
const REFRESH: Duration = Duration::from_secs(1);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Failure {
    Unavailable,
    Denied,
    Timeout,
    Cancelled,
    Ambiguous,
    Changed,
}
impl Failure {
    fn pause_polling(self) -> bool {
        matches!(self, Self::Denied | Self::Timeout)
    }

    fn notice(self) -> &'static str {
        match self {
        Self::Denied => "Allow Neb to control your music player in System Settings → Privacy & Security → Automation.",
        Self::Timeout => "The music player took too long to respond.",
        Self::Ambiguous => "More than one player is available. Leave one playing to choose it.",
        Self::Changed => "The player or track changed. Try the control again.",
        _ => "Play media in a supported native player, configured mpv/IINA, a permitted website in a paired browser, or a normal Chrome/Brave YouTube watch page.",
    }
    }
    fn native_read_notice(self) -> &'static str {
        match self {
            Self::Denied => "Some native player access was denied. Showing available media. Allow Automation in macOS settings, then reopen Music to retry those players.",
            Self::Timeout => "Some native players did not respond. Showing available media. Reopen Music to retry those players.",
            _ => self.notice(),
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Track {
    app: String,
    pid: i32,
    launch: String,
    track: String,
    title: String,
    artist: String,
    playing: bool,
    #[serde(skip)]
    browser: Option<browser::Identity>,
    #[serde(skip)]
    companion: Option<companion::Identity>,
    #[serde(skip)]
    ipc: Option<ipc::Identity>,
    #[serde(skip)]
    art: Option<String>,
    #[serde(default)]
    artwork_url: Option<String>,
}
impl Track {
    fn view(&self) -> Option<NowPlaying> {
        if self.pid <= 0
            || !self
                .launch
                .parse::<f64>()
                .is_ok_and(|value| value.is_finite() && value > 0.)
            || self.launch.len() > 64
            || self.track.is_empty()
            || self.track.len() > 2048
        {
            return None;
        }
        let player = match self.app.as_str() {
            "com.spotify.client" => "Spotify",
            "com.apple.Music" => "Apple Music",
            "com.apple.TV" => "Apple TV",
            "org.cogx.cog" if hashed_native_key(&self.track, "cog:") => "Cog",
            "com.swinsian.Swinsian" if hashed_native_key(&self.track, "swinsian:") => "Swinsian",
            "com.coppertino.Vox" if hashed_native_key(&self.track, "vox:") => "VOX",
            "org.videolan.vlc" if hashed_native_key(&self.track, "vlc:") => "VLC",
            "com.apple.QuickTimePlayerX" if hashed_native_key(&self.track, "quicktime:") => {
                "QuickTime Player"
            }
            _ if ipc::accepts(self) => ipc::label(self)?,
            _ if companion::accepts(self) => "Browser",
            "com.google.Chrome" if browser::accepts(self) => "Chrome",
            "com.brave.Browser" if browser::accepts(self) => "Brave",
            _ => return None,
        };
        let mut now = NowPlaying::new(&self.title, &self.artist, &self.app)?;
        now.player = Some(player);
        now.playing = self.playing;
        now.can_next = true;
        now.can_previous = true;
        // These public dictionaries define skip commands, not current enabled flags.
        // Preserve useful commands while the panel clearly labels this limitation.
        now.skip_capabilities_reported = Some(false);
        if self.app == "com.apple.QuickTimePlayerX" {
            now.can_next = false;
            now.can_previous = false;
            now.skip_capabilities_reported = Some(true);
        }
        if let Some(browser) = &self.browser {
            now.can_next = browser.can_next;
            now.can_previous = browser.can_previous;
            now.skip_capabilities_reported = Some(true);
        }
        if let Some((next, previous)) = companion::capabilities(self) {
            now.can_next = next;
            now.can_previous = previous;
            now.skip_capabilities_reported = Some(true);
        }
        if let Some((next, previous, reported)) = ipc::capabilities(self) {
            now.can_next = next;
            now.can_previous = previous;
            now.skip_capabilities_reported = Some(reported);
        }
        now.art = self.art.clone();
        Some(now)
    }
}
fn hashed_native_key(key: &str, prefix: &str) -> bool {
    key.strip_prefix(prefix).is_some_and(|hash| {
        hash.len() == 64
            && hash
                .bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    })
}
/// AppKit's thread-safe running-application metadata sends no AppleEvents and cannot
/// launch a player. This is only a polling optimization: JXA still checks PID/launch
/// and source twice immediately before a control, including after an app relaunch.
fn running_native_players() -> Result<Vec<&'static str>, Failure> {
    use objc2::{class, msg_send, runtime::AnyObject};
    use objc2_foundation::NSString;
    objc2::rc::autoreleasepool(|_| unsafe {
        let mut running = Vec::new();
        for id in read_policy::NATIVE_IDS {
            let identifier = NSString::from_str(id);
            let applications: *mut AnyObject = msg_send![class!(NSRunningApplication),
                runningApplicationsWithBundleIdentifier: &*identifier];
            if applications.is_null() {
                return Err(Failure::Unavailable);
            }
            let count: usize = msg_send![applications, count];
            if count > 1 {
                return Err(Failure::Ambiguous);
            }
            if count == 1 {
                running.push(id);
            }
        }
        Ok(running)
    })
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    now: Option<Track>,
    error: Option<String>,
}
fn parse(bytes: &[u8]) -> Result<Option<Track>, Failure> {
    if bytes.len() as u64 > LIMIT {
        return Err(Failure::Unavailable);
    }
    let reply: Reply = serde_json::from_slice(bytes).map_err(|_| Failure::Unavailable)?;
    if let Some(error) = reply.error {
        return Err(match error.as_str() {
            "denied" => Failure::Denied,
            "timeout" => Failure::Timeout,
            "ambiguous" => Failure::Ambiguous,
            "changed" => Failure::Changed,
            _ => Failure::Unavailable,
        });
    }
    if reply
        .now
        .as_ref()
        .is_some_and(|track| track.view().is_none())
    {
        return Err(Failure::Unavailable);
    }
    Ok(reply.now)
}
fn cached_art(
    previous: Option<&Track>,
    track: &Track,
    fetch: &dyn Fn() -> Option<String>,
) -> Option<String> {
    // Cache absence too, until the selected process or track changes.
    match previous.filter(|p| {
        p.app == track.app
            && p.pid == track.pid
            && p.launch == track.launch
            && p.track == track.track
    }) {
        Some(previous) => previous.art.clone(),
        None => fetch(),
    }
}
fn select(native: Option<Track>, browser: Option<Track>) -> Result<Option<Track>, Failure> {
    match (native, browser) {
        (Some(a), Some(b)) if a.playing != b.playing => Ok(Some(if a.playing { a } else { b })),
        (Some(_), Some(_)) => Err(Failure::Ambiguous),
        (a, b) => Ok(a.or(b)),
    }
}
fn read_arguments(provider: &str, previous: Option<&Track>) -> Vec<String> {
    let mut args = vec!["read".into(), provider.into()];
    if let Some(movie) = previous.filter(|track| {
        provider == track.app && track.app == "com.apple.QuickTimePlayerX" && track.view().is_some()
    }) {
        // This approval is native-owned panel memory, never a webview-supplied identity.
        if let Ok(identity) = serde_json::to_string(
            &serde_json::json!({"app":movie.app,"pid":movie.pid,"launch":movie.launch,"track":movie.track,"playing":movie.playing}),
        ) {
            args.push(identity);
        }
    }
    args
}
trait Runner: Send + 'static {
    fn run(&mut self, args: &[String], valid: &dyn Fn() -> bool) -> Result<Vec<u8>, Failure>;
    fn run_before(
        &mut self,
        args: &[String],
        valid: &dyn Fn() -> bool,
        deadline: Instant,
    ) -> Result<Vec<u8>, Failure> {
        if !valid() {
            return Err(Failure::Cancelled);
        }
        if Instant::now() >= deadline {
            return Err(Failure::Timeout);
        }
        self.run(args, valid)
    }
}
struct Osascript;
impl Runner for Osascript {
    fn run(&mut self, args: &[String], valid: &dyn Fn() -> bool) -> Result<Vec<u8>, Failure> {
        self.run_before(args, valid, Instant::now() + TIMEOUT)
    }
    fn run_before(
        &mut self,
        args: &[String],
        valid: &dyn Fn() -> bool,
        deadline: Instant,
    ) -> Result<Vec<u8>, Failure> {
        if !valid() {
            return Err(Failure::Cancelled);
        }
        let timeout = deadline.saturating_duration_since(Instant::now());
        if timeout.is_zero() {
            return Err(Failure::Timeout);
        }
        // Source is fixed. argv values are never reinterpreted as shell or JavaScript source.
        let mut command = Command::new("/usr/bin/osascript");
        command.args(["-l", "JavaScript", "-e", SCRIPT]).args(args);
        run_command_before(command, valid, deadline)
    }
}
fn run_command_before(
    mut command: Command,
    valid: &dyn Fn() -> bool,
    deadline: Instant,
) -> Result<Vec<u8>, Failure> {
    if !valid() {
        return Err(Failure::Cancelled);
    }
    if Instant::now() >= deadline {
        return Err(Failure::Timeout);
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Failure::Unavailable)?;
    let stdout = child.stdout.take().ok_or(Failure::Unavailable)?;
    // Read concurrently to avoid filling a pipe, retaining at most LIMIT+1 bytes.
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.take(LIMIT + 1).read_to_end(&mut bytes);
        bytes
    });
    let status = loop {
        if !valid() {
            break Err(Failure::Cancelled);
        }
        if Instant::now() >= deadline {
            break Err(Failure::Timeout);
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                break if status.success() {
                    Ok(())
                } else {
                    Err(Failure::Unavailable)
                }
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => break Err(Failure::Unavailable),
        }
    };
    // Always kill/reap on timeout/cancellation, including an outstanding TCC request.
    if status.is_err() {
        let _ = child.kill();
    }
    let _ = child.wait();
    let bytes = reader.join().map_err(|_| Failure::Unavailable)?;
    status?;
    Ok(bytes)
}
struct Shared {
    open: AtomicBool,
    generation: AtomicU64,
    runtime_generation: AtomicU64,
    target: Mutex<Option<Track>>,
    last_failure: Mutex<Option<Failure>>,
    native_warning: Mutex<Option<(u64, Failure)>>,
}
impl Shared {
    // ResizeObserver also sends MusicPanel(open=true). Only an actual visibility edge
    // authorizes a new session; retaining generation also retains a worker's refusal.
    fn transition(&self, open: bool) -> Option<u64> {
        if self.open.swap(open, Ordering::AcqRel) == open {
            return None;
        }
        let generation = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        *self.target.lock().unwrap_or_else(|p| p.into_inner()) = None;
        *self.last_failure.lock().unwrap_or_else(|p| p.into_inner()) = None;
        *self
            .native_warning
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = None;
        Some(generation)
    }
    // A pin/status refresh is not a successful media query. Keep the last refusal until
    // another actual query succeeds or a visibility edge resets the session.
    fn presentation(
        &self,
        query: Option<Result<Option<Track>, Failure>>,
    ) -> Result<Option<Track>, Failure> {
        if let Some(result) = query {
            if result != Err(Failure::Cancelled) {
                *self.last_failure.lock().unwrap_or_else(|p| p.into_inner()) =
                    result.as_ref().err().copied();
            }
            result
        } else if let Some(failure) = *self.last_failure.lock().unwrap_or_else(|p| p.into_inner()) {
            Err(failure)
        } else {
            Ok(self
                .target
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone())
        }
    }
    fn valid(&self, generation: u64) -> bool {
        self.open.load(Ordering::Acquire) && self.generation.load(Ordering::Acquire) == generation
    }
    fn valid_for_runtime(&self, generation: u64, runtime_generation: u64) -> bool {
        self.valid(generation)
            && self.runtime_generation.load(Ordering::Acquire) == runtime_generation
    }
}
enum Work {
    Panel(u64),
    Control(u64, Box<Track>, Control),
}
pub struct Service {
    shared: Arc<Shared>,
    tx: SyncSender<Work>,
}
fn consent_flags(paused: bool, visible_overlays: bool) -> bool {
    !paused && visible_overlays
}
// Read the currently published configuration at every asynchronous boundary. The
// generation can remain valid briefly while runtime::update is applying revocation.
fn consent(app: &AppHandle) -> bool {
    super::runtime::of(app).is_ok_and(|runtime| {
        let (config, _) = runtime.snapshot();
        consent_flags(config.paused, config.privacy.show_in_captures)
    })
}
fn current(app: &AppHandle, state: &Shared, generation: u64) -> bool {
    super::runtime::of(app).is_ok_and(|runtime| {
        let (config, reset) = runtime.snapshot();
        !reset
            && consent_flags(config.paused, config.privacy.show_in_captures)
            && state.valid_for_runtime(generation, runtime.generation.load(Ordering::Acquire))
    })
}
/// Registers an idle worker. Does not discover players or request permission.
pub fn setup(app: &AppHandle) -> Result<(), String> {
    if app.try_state::<Service>().is_some() {
        return Err("Music is already initialized.".into());
    }
    let shared = Arc::new(Shared {
        open: AtomicBool::new(false),
        generation: AtomicU64::new(0),
        runtime_generation: AtomicU64::new(0),
        target: Mutex::new(None),
        last_failure: Mutex::new(None),
        native_warning: Mutex::new(None),
    });
    let (tx, rx) = mpsc::sync_channel(8);
    let state = shared.clone();
    let worker_app = app.clone();
    std::thread::Builder::new()
        .name("neb-mac-music".into())
        .spawn(move || {
            let mut runner = Osascript;
            let mut failed_generation = None;
            let mut readers = read_policy::Providers::default();
            let mut dedicated = ipc::Providers::default();
            loop {
                let work = match rx.recv_timeout(REFRESH) {
                    Ok(work) => Some(work),
                    Err(mpsc::RecvTimeoutError::Timeout) => None,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                };
                let generation = state.generation.load(Ordering::Acquire);
                if !current(&worker_app, &state, generation)
                    || (work.is_none() && failed_generation == Some(generation))
                {
                    continue;
                }
                let valid = || current(&worker_app, &state, generation);
                let result = match work {
                    Some(Work::Panel(token)) if token != generation => continue,
                    Some(Work::Control(token, target, control)) => {
                        if token != generation {
                            continue;
                        }
                        if target.ipc.is_some() {
                            ipc::control(&target, control, &valid)
                        } else if target.companion.is_some() {
                            let control_state = state.clone();
                            let control_app = worker_app.clone();
                            let gate = Arc::new(move || current(&control_app, &control_state, generation));
                            companion::control(&worker_app, generation, &target, control, &valid, gate)
                        } else if target.browser.is_some() {
                            browser::query(&worker_app, generation, Some((*target, control)), None).map(|_| ())
                        } else {
                        let command = match control {
                            Control::PlayPause => "play_pause",
                            Control::Next => "next",
                            Control::Previous => "previous",
                        };
                        let expected = match serde_json::to_string(&serde_json::json!({"app": target.app, "pid":target.pid, "launch":target.launch, "track":target.track, "playing":target.playing})) {
                            Ok(value) => value,
                            Err(_) => continue,
                        };
                        runner
                            .run(&["control".into(), expected, command.into()], &valid)
                            .and_then(|bytes| parse(&bytes))
                            .map(|_| ())
                        }
                    }
                    _ => Ok(()),
                };
                // Only a failed mutation latches the complete session. Read-only native
                // permission/timeouts suspend that provider, while permitted browser reads continue.
                let control_failed = result
                    .as_ref()
                    .err()
                    .is_some_and(|error| error.pause_polling());
                let previous = state
                    .target
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .clone();
                let reading = readers.refresh_with_ipc(
                    generation,
                    result,
                    running_native_players,
                    |provider, deadline| {
                        runner
                            .run_before(&read_arguments(provider, previous.as_ref()), &valid, deadline)
                            .and_then(|bytes| parse(&bytes))
                    },
                    (ipc::configured(), |deadline| dedicated.query_before(generation, &valid, deadline)),
                    || {
                        let retained = previous.clone().filter(|track| track.browser.is_some());
                        let prior_companion = previous
                            .as_ref()
                            .filter(|track| track.companion.is_some());
                        let paired = companion::query(
                            &worker_app, generation, prior_companion, &valid,
                        )?;
                        let legacy = browser::query(&worker_app, generation, None, retained)?;
                        companion::prefer_inspected_player(paired, legacy)
                    },
                    valid,
                );
                let native_warning = reading
                    .as_ref()
                    .ok()
                    .and_then(|reading| reading.native_warning);
                let result = reading.map(|reading| reading.track);
                let result = result.map(|track| track.map(|mut track| {
                    if track.companion.is_some() {
                        track.art = companion::artwork(&worker_app, generation, &track, &valid);
                    } else if track.browser.is_some() || track.artwork_url.is_some() || matches!(track.app.as_str(), "com.apple.Music" | "com.apple.TV") {
                        let previous = state.target.lock().unwrap_or_else(|p| p.into_inner()).clone();
                        track.art = cached_art(previous.as_ref(), &track, &|| if matches!(track.app.as_str(), "com.apple.Music" | "com.apple.TV") { apple_art::read(&worker_app, generation, &track, &valid) } else { browser::artwork(&track, &valid) });
                    }
                    track
                }));
                if !valid() {
                    continue;
                }
                // Read-only discovery never repeats the command from Work::Control.
                failed_generation = control_failed.then_some(generation);
                publish(
                    &worker_app, state.clone(), generation, Some(result), native_warning,
                );
            }
        })
        .map_err(|_| "Couldn't start music controls.".to_owned())?;
    if !app.manage(Service { shared, tx }) {
        return Err("Music is already initialized.".into());
    }
    Ok(())
}
fn publish(
    app: &AppHandle,
    state: Arc<Shared>,
    generation: u64,
    query: Option<Result<Option<Track>, Failure>>,
    native_warning: Option<Failure>,
) {
    let app_handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if !current(&app_handle, &state, generation) {
            return;
        }
        if query
            .as_ref()
            .is_some_and(|result| !matches!(result, Err(Failure::Cancelled)))
        {
            *state
                .native_warning
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) =
                native_warning.map(|warning| (generation, warning));
        }
        let (track, notice) = match state.presentation(query) {
            Ok(track) => (track, None),
            Err(Failure::Cancelled) => return,
            Err(error) => (None, Some(error.notice().to_owned())),
        };
        let notice = notice.or_else(|| {
            state
                .native_warning
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .filter(|(token, _)| *token == generation)
                .map(|(_, failure)| failure.native_read_notice().to_owned())
        });
        let pins = super::media_pins::snapshot(&app_handle);
        let (pin_notice, pinning) = super::media_pins::status(&app_handle);
        let view = MusicView::new(
            track.as_ref().and_then(Track::view),
            &pins,
            notice.or(pin_notice),
            pinning,
        );
        // Bind controls to the identity actually sent to the local page, not a later query.
        if overlay::dispatch(
            &app_handle,
            Surface::Island,
            "mew:island-music",
            &serde_json::to_value(view).unwrap_or_default(),
        )
        .is_ok()
        {
            *state.target.lock().unwrap_or_else(|p| p.into_inner()) = track;
        } else {
            *state.target.lock().unwrap_or_else(|p| p.into_inner()) = None;
        }
    });
}
fn service(app: &AppHandle) -> Result<tauri::State<'_, Service>, String> {
    app.try_state::<Service>()
        .ok_or_else(|| "Music controls are unavailable.".into())
}
/// Called only after the local island's explicit music-panel action.
pub fn panel(app: &AppHandle, open: bool) -> Result<(), String> {
    if open && !consent(app) {
        return Err("Music controls require unpaused visible Mac overlays.".into());
    }
    let state = service(app)?;
    let runtime_generation = super::runtime::of(app)?.generation.load(Ordering::Acquire);
    let Some(generation) = state.shared.transition(open) else {
        return Ok(());
    };
    state
        .shared
        .runtime_generation
        .store(runtime_generation, Ordering::Release);
    // Clear metadata immediately on open/close. Main-queue completion checks prevent an
    // older clear from overwriting a newer session after close/reopen.
    let shared = state.shared.clone();
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if shared.generation.load(Ordering::Acquire) != generation {
            return;
        }
        let view = MusicView::new(None, &[], None, false);
        let _ = overlay::dispatch(
            &handle,
            Surface::Island,
            "mew:island-music",
            &serde_json::to_value(view).unwrap_or_default(),
        );
    });
    if open {
        state.tx.try_send(Work::Panel(generation)).map_err(|_| {
            state.shared.open.store(false, Ordering::Release);
            "Music controls are busy. Try again.".to_owned()
        })?;
    }
    Ok(())
}
/// Hiding/closing the island must call this before native hide. Clears cached identity.
pub fn close(app: &AppHandle) -> Result<(), String> {
    panel(app, false)
}
pub fn control(app: &AppHandle, control: Control) -> Result<(), String> {
    let state = service(app)?;
    let generation = state.shared.generation.load(Ordering::Acquire);
    if !current(app, &state.shared, generation) {
        return Err("Open the music panel with unpaused visible Mac overlays first.".into());
    }
    let target = state
        .shared
        .target
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone()
        .ok_or("No single music player is selected.")?;
    state
        .tx
        .try_send(Work::Control(generation, Box::new(target), control))
        .map_err(|_| "Music controls are busy. Try again.".into())
}
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PlaybackSnapshot {
    pub playing: bool,
    pub position_sec: Option<u32>,
    pub source_url: String,
    pub binding: Option<PlaybackBinding>,
}
/// Native-only identity for generic website media. A URL alone cannot identify a player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PlaybackBinding {
    pub connection: String,
    pub window: i64,
    pub tab: i64,
    pub document: String,
    pub media: String,
}
impl PlaybackSnapshot {
    pub fn same_source(&self, other: &Self) -> bool {
        match (&self.binding, &other.binding) {
            (Some(a), Some(b)) => a == b && self.source_url == other.source_url,
            (None, None) => {
                crate::screen::source::same_video(Some(&self.source_url), Some(&other.source_url))
            }
            _ => false,
        }
    }
}
pub fn intent_generation(app: &AppHandle) -> Option<u64> {
    let state = service(app).ok()?;
    let token = state.shared.generation.load(Ordering::Acquire);
    current(app, &state.shared, token).then_some(token)
}
pub fn is_current(app: &AppHandle, token: u64) -> bool {
    service(app).is_ok_and(|s| current(app, &s.shared, token))
}
/// Republish pins/current metadata without sending another AppleEvent.
pub fn refresh(app: &AppHandle) {
    let Ok(state) = service(app) else {
        return;
    };
    let Some(generation) = intent_generation(app) else {
        return;
    };
    publish(app, state.shared.clone(), generation, None, None);
}
pub fn pin(app: &AppHandle) -> Result<(), String> {
    super::media_pins::pin(app)
}
pub fn open_pin(app: &AppHandle, id: &str) -> Result<(), String> {
    super::media_pins::open(app, id)
}
pub fn unpin(app: &AppHandle, id: &str) -> Result<(), String> {
    super::media_pins::unpin(app, id)
}

/// Explicit owner-run local pairing, before any app/Keychain/runtime initialization.
pub(crate) fn configure_local_roon() -> Result<(), String> {
    ipc::configure_roon().map_err(|_| "Local Roon configuration refused. Verify the private code pin, local server, approval and zone selection.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    struct FakeRunner(Result<Vec<u8>, Failure>);
    impl Runner for FakeRunner {
        fn run(&mut self, _: &[String], valid: &dyn Fn() -> bool) -> Result<Vec<u8>, Failure> {
            if !valid() {
                Err(Failure::Cancelled)
            } else {
                self.0.clone()
            }
        }
    }
    fn fixture() -> Track {
        Track {
            app: "com.apple.Music".into(),
            pid: 123,
            launch: "100.5".into(),
            track: "ABC123".into(),
            title: "Song\nTitle".into(),
            artist: "Artist".into(),
            playing: false,
            browser: None,
            companion: None,
            ipc: None,
            art: None,
            artwork_url: None,
        }
    }
    #[test]
    fn media_polling_recovers_after_source_changes_without_repeating_mutations() {
        for failure in [
            Failure::Changed,
            Failure::Ambiguous,
            Failure::Unavailable,
            Failure::Cancelled,
        ] {
            assert!(!failure.pause_polling());
        }
        assert!(Failure::Denied.pause_polling());
        assert!(Failure::Timeout.pause_polling());
    }
    #[test]
    fn generic_playback_requires_the_same_native_connection_document_and_player() {
        let first = PlaybackSnapshot {
            playing: true,
            position_sec: Some(3),
            source_url: "https://example.com/lesson".into(),
            binding: Some(PlaybackBinding {
                connection: "c".into(),
                window: 1,
                tab: 2,
                document: "d".into(),
                media: "m".into(),
            }),
        };
        assert!(first.same_source(&first.clone()));
        for part in 0..5 {
            let mut changed = first.clone();
            let b = changed.binding.as_mut().unwrap();
            match part {
                0 => b.connection = "other".into(),
                1 => b.window = 9,
                2 => b.tab = 9,
                3 => b.document = "new".into(),
                _ => b.media = "new".into(),
            }
            assert!(!first.same_source(&changed));
        }
        let mut unbound = first.clone();
        unbound.binding = None;
        assert!(!first.same_source(&unbound));
        assert!(!unbound.same_source(&unbound));
    }
    #[test]
    fn artwork_absence_is_cached_until_process_or_track_changes() {
        let track = fixture();
        let calls = std::cell::Cell::new(0);
        let fetch = || {
            calls.set(calls.get() + 1);
            None
        };
        assert_eq!(cached_art(None, &track, &fetch), None);
        for _ in 0..5 {
            assert_eq!(cached_art(Some(&track), &track, &fetch), None);
        }
        assert_eq!(calls.get(), 1);
        let mut newer = track.clone();
        newer.launch = "101.5".into();
        cached_art(Some(&track), &newer, &fetch);
        assert_eq!(calls.get(), 2);
    }
    #[test]
    fn combined_players_never_silently_choose_between_two_playing_or_paused_tracks() {
        let a = fixture();
        let mut b = fixture();
        b.pid += 1;
        assert_eq!(
            select(Some(a.clone()), Some(b.clone())),
            Err(Failure::Ambiguous)
        );
        b.playing = true;
        assert_eq!(
            select(Some(a.clone()), Some(b.clone())),
            Ok(Some(b.clone()))
        );
        let mut a = a;
        a.playing = true;
        assert_eq!(select(Some(a), Some(b)), Err(Failure::Ambiguous));
    }
    #[test]
    fn only_the_displayed_exact_quicktime_movie_receives_paused_playback_approval() {
        assert_eq!(
            read_arguments("com.apple.QuickTimePlayerX", None),
            vec!["read", "com.apple.QuickTimePlayerX"]
        );
        let mut movie = fixture();
        assert_eq!(
            read_arguments("com.apple.QuickTimePlayerX", Some(&movie)),
            vec!["read", "com.apple.QuickTimePlayerX"]
        );
        movie.app = "com.apple.QuickTimePlayerX".into();
        assert_eq!(
            read_arguments("com.apple.QuickTimePlayerX", Some(&movie)),
            vec!["read", "com.apple.QuickTimePlayerX"]
        );
        movie.track = format!("quicktime:{}", "a".repeat(64));
        let args = read_arguments("com.apple.QuickTimePlayerX", Some(&movie));
        let expected: serde_json::Value = serde_json::from_str(&args[2]).unwrap();
        assert_eq!(expected["app"], movie.app);
        assert_eq!(expected["pid"], movie.pid);
        assert_eq!(expected["launch"], movie.launch);
        assert_eq!(expected["track"], movie.track);
        assert!(expected.get("title").is_none());
        assert!(expected.get("artist").is_none());
    }
    #[test]
    fn native_player_names_and_capabilities_require_real_adapter_identities() {
        let mut track = fixture();
        track.app = "com.apple.TV".into();
        assert_eq!(track.view().unwrap().player, Some("Apple TV"));
        track.app = "com.apple.QuickTimePlayerX".into();
        assert!(track.view().is_none());
        track.track = format!("quicktime:{}", "a".repeat(64));
        let now = track.view().unwrap();
        assert_eq!(now.player, Some("QuickTime Player"));
        assert!(!now.can_next && !now.can_previous);
        assert_eq!(now.skip_capabilities_reported, Some(true));
        track.app = "org.videolan.vlc".into();
        assert!(track.view().is_none());
        track.track = format!("vlc:{}", "b".repeat(64));
        let now = track.view().unwrap();
        assert_eq!(now.player, Some("VLC"));
        assert!(now.can_next && now.can_previous);
        assert_eq!(now.skip_capabilities_reported, Some(false));
        assert!(!hashed_native_key(
            "vlc:/Users/synthetic/private.mov",
            "vlc:"
        ));
        track.app = "org.cogx.cog".into();
        assert!(track.view().is_none());
        track.track = format!("cog:{}", "c".repeat(64));
        let now = track.view().unwrap();
        assert_eq!(now.player, Some("Cog"));
        assert!(now.can_next && now.can_previous);
        assert_eq!(now.skip_capabilities_reported, Some(false));
        track.track = "cog:/Users/synthetic/private.flac".into();
        assert!(track.view().is_none());
        for (app, prefix, player) in [
            ("com.swinsian.Swinsian", "swinsian:", "Swinsian"),
            ("com.coppertino.Vox", "vox:", "VOX"),
        ] {
            track.app = app.into();
            assert!(track.view().is_none());
            track.track = format!("{prefix}{}", "c".repeat(64));
            let now = track.view().unwrap();
            assert_eq!(now.player, Some(player));
            assert!(now.can_next && now.can_previous);
            assert_eq!(now.skip_capabilities_reported, Some(false));
            for key in [
                format!("{prefix}/Users/synthetic/private.flac"),
                format!("{prefix}{}", "C".repeat(64)),
            ] {
                track.track = key;
                assert!(track.view().is_none());
            }
        }
    }
    #[test]
    fn parses_actual_state_and_names_apple_music() {
        let track = fixture();
        let reply = serde_json::json!({"now":track});
        let parsed = parse(&serde_json::to_vec(&reply).unwrap())
            .unwrap()
            .unwrap();
        let now = parsed.view().unwrap();
        assert!(!now.playing);
        assert_eq!(now.player, Some("Apple Music"));
        assert_eq!(now.skip_capabilities_reported, Some(false));
        assert_eq!(now.title, "Song Title");
        assert!(now.art.is_none());
        assert!(parse(br#"{"now":null}"#).unwrap().is_none());
    }
    #[test]
    fn rejects_malformed_unsupported_and_oversized_replies() {
        assert_eq!(parse(b"not json"), Err(Failure::Unavailable));
        assert_eq!(
            parse(&vec![b' '; LIMIT as usize + 1]),
            Err(Failure::Unavailable)
        );
        for bad in ["org.browser", "com.spotify.client.evil"] {
            let mut track = fixture();
            track.app = bad.into();
            assert_eq!(
                parse(&serde_json::to_vec(&serde_json::json!({"now":track})).unwrap()),
                Err(Failure::Unavailable)
            );
        }
    }
    #[test]
    fn denial_timeout_and_cancellation_are_truthful() {
        assert_eq!(parse(br#"{"error":"denied"}"#), Err(Failure::Denied));
        assert_eq!(parse(br#"{"error":"ambiguous"}"#), Err(Failure::Ambiguous));
        let mut runner = FakeRunner(Err(Failure::Timeout));
        assert_eq!(runner.run(&[], &|| true), Err(Failure::Timeout));
        assert_eq!(runner.run(&[], &|| false), Err(Failure::Cancelled));
    }
    #[test]
    fn metadata_and_identity_never_become_executable_source() {
        let mut track = fixture();
        track.track = "\"; target.playpause(); //\n$(touch /tmp/x)".into();
        let argument = serde_json::to_string(&track).unwrap();
        let decoded: Track = serde_json::from_str(&argument).unwrap();
        assert_eq!(decoded, track);
        assert!(!SCRIPT.contains(&track.track));
        assert!(!SCRIPT.contains("eval("));
        assert!(SCRIPT.contains("Application(selected.pid)"));
        assert!(!SCRIPT.contains("Application(selected.app)"));
    }
    #[test]
    fn expired_absolute_deadline_refuses_before_spawning_a_process() {
        let command = Command::new("/nonexistent-neb-synthetic-media-child");
        assert_eq!(
            run_command_before(command, &|| true, Instant::now() - Duration::from_millis(1)),
            Err(Failure::Timeout)
        );
    }
    #[test]
    fn owned_synthetic_child_is_killed_and_reaped_on_timeout_or_cancel() {
        // /bin/sleep is owned by this test; no player, AppleEvents or permissions involved.
        let mut command = Command::new("/bin/sleep");
        command.arg("5");
        let start = Instant::now();
        assert_eq!(
            run_command_before(
                command,
                &|| true,
                Instant::now() + Duration::from_millis(30)
            ),
            Err(Failure::Timeout)
        );
        assert!(start.elapsed() < Duration::from_secs(2));
        let mut command = Command::new("/bin/sleep");
        command.arg("5");
        assert_eq!(
            run_command_before(command, &|| false, Instant::now() + Duration::from_secs(1)),
            Err(Failure::Cancelled)
        );
    }
    #[test]
    fn panel_resizes_never_restart_refused_session_or_clear_target() {
        let state = Shared {
            open: AtomicBool::new(false),
            generation: AtomicU64::new(0),
            runtime_generation: AtomicU64::new(0),
            target: Mutex::new(None),
            last_failure: Mutex::new(None),
            native_warning: Mutex::new(None),
        };
        assert_eq!(state.transition(false), None);
        let generation = state.transition(true).unwrap();
        *state.target.lock().unwrap() = Some(fixture());
        // The worker records refusal for this generation; resize notifications must not
        // produce another work item, clear the notice or invalidate the displayed target.
        let refused_generation = generation;
        for _ in 0..10 {
            assert_eq!(state.transition(true), None);
            assert_eq!(state.generation.load(Ordering::Acquire), refused_generation);
            assert_eq!(*state.target.lock().unwrap(), Some(fixture()));
        }
        assert_eq!(state.transition(false), Some(generation + 1));
        assert!(state.target.lock().unwrap().is_none());
        assert_eq!(state.transition(false), None);
        // Closing then reopening explicitly grants a fresh session and retry.
        assert_eq!(state.transition(true), Some(generation + 2));
        assert!(!state.valid(refused_generation));
    }
    #[test]
    fn live_consent_revocation_refuses_even_a_current_generation() {
        let state = Shared {
            open: AtomicBool::new(true),
            generation: AtomicU64::new(8),
            runtime_generation: AtomicU64::new(0),
            target: Mutex::new(Some(fixture())),
            last_failure: Mutex::new(None),
            native_warning: Mutex::new(None),
        };
        for (paused, visible, allowed) in [
            (false, true, true),
            (true, true, false),
            (false, false, false),
            (true, false, false),
        ] {
            // Simulate the interval after new config is published and before close has
            // invalidated this generation: token validity alone must never authorize work.
            assert!(state.valid(8));
            assert_eq!(state.valid(8) && consent_flags(paused, visible), allowed);
        }
    }
    #[test]
    fn pin_refresh_preserves_media_failure_until_query_success_or_reopen() {
        let state = Shared {
            open: AtomicBool::new(false),
            generation: AtomicU64::new(0),
            runtime_generation: AtomicU64::new(0),
            target: Mutex::new(None),
            last_failure: Mutex::new(None),
            native_warning: Mutex::new(None),
        };
        state.transition(true).unwrap();
        for failure in [Failure::Denied, Failure::Timeout] {
            assert_eq!(state.presentation(Some(Err(failure))), Err(failure));
            // Even a stale previously displayed track cannot hide the refusal when pins
            // or their loading status change, and ResizeObserver does not reset it.
            *state.target.lock().unwrap() = Some(fixture());
            for _ in 0..3 {
                assert_eq!(state.transition(true), None);
                assert_eq!(state.presentation(None), Err(failure));
            }
            assert_eq!(
                state.presentation(Some(Err(Failure::Cancelled))),
                Err(Failure::Cancelled)
            );
            assert_eq!(state.presentation(None), Err(failure));
            assert_eq!(state.presentation(Some(Ok(None))), Ok(None));
            *state.target.lock().unwrap() = None;
            assert_eq!(state.presentation(None), Ok(None));
        }
        state.presentation(Some(Err(Failure::Denied))).unwrap_err();
        state.transition(false).unwrap();
        state.transition(true).unwrap();
        assert_eq!(state.presentation(None), Ok(None));
    }
    #[test]
    fn closing_invalidates_old_completions_and_controls() {
        let state = Shared {
            open: AtomicBool::new(true),
            generation: AtomicU64::new(4),
            runtime_generation: AtomicU64::new(0),
            target: Mutex::new(Some(fixture())),
            last_failure: Mutex::new(None),
            native_warning: Mutex::new(None),
        };
        assert!(state.valid(4));
        state.generation.fetch_add(1, Ordering::AcqRel);
        assert!(!state.valid(4));
        assert!(state.valid(5));
        state.open.store(false, Ordering::Release);
        assert!(!state.valid(5));
    }
    #[test]
    fn account_reset_invalidates_media_before_the_close_callback_runs() {
        let state = Shared {
            open: AtomicBool::new(true),
            generation: AtomicU64::new(4),
            runtime_generation: AtomicU64::new(9),
            target: Mutex::new(Some(fixture())),
            last_failure: Mutex::new(None),
            native_warning: Mutex::new(None),
        };
        assert!(state.valid_for_runtime(4, 9));
        assert!(!state.valid_for_runtime(4, 10));
        assert!(state.valid(4));
    }
}
