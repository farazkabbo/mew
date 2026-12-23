//! Bounded native Hand and document writing. Model output is a proposal, validated by the
//! shared protocol and independently authorized at every native input event.
use super::{
    actions::{self, BoundTarget},
    capture_session::{self, NativeFrame},
    overlay::{self, Surface},
    pipeline, runtime, service_call, target,
};
use crate::screen::{
    action_log::{self, Kind as LogKind, Outcome, Source, Step},
    cursor::copilot::{self, Gate, Level, StepKind},
    hand_protocol::{self as hand, Action, Memory, Mode},
    intent::{self, Intent},
    page, protocol,
    sign_in::SignIn,
    write_protocol::{self as write, WriteEvent},
};
use serde_json::json;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc, Mutex,
};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
#[path = "hand_controls.rs"]
mod controls;
#[path = "hand_lifecycle.rs"]
mod lifecycle;
use controls::{approve_step, borrowing, mouse_position, record, step_policy, watch_for_stop};
#[path = "hand_policy.rs"]
pub(crate) mod policy;

#[derive(Default)]
struct State {
    running: bool,
    epoch: u64,
    account: Option<[u8; 32]>,
    motion: lifecycle::Motion,
    log: u64,
    started: Option<Instant>,
}
impl State {
    fn owns(&self, ticket: Ticket) -> bool {
        self.running && self.epoch == ticket.epoch && self.account == Some(ticket.account)
    }
    fn finish(&mut self) -> u64 {
        self.running = false;
        self.epoch = self.epoch.wrapping_add(1);
        self.account = None;
        self.epoch
    }
}
#[derive(Default)]
struct Hand(Mutex<State>);
#[derive(Clone, Copy)]
struct Ticket {
    epoch: u64,
    generation: u64,
    account: [u8; 32],
}
pub fn setup(app: &AppHandle) -> Result<(), String> {
    if !app.manage(Hand::default()) {
        return Err("Native Hand already initialized.".into());
    }
    Ok(())
}
fn account(app: &AppHandle) -> Option<[u8; 32]> {
    service_call::credential_stamp(app).ok()
}
pub fn engaged(app: &AppHandle) -> bool {
    app.try_state::<Hand>()
        .is_some_and(|h| h.0.lock().unwrap_or_else(|p| p.into_inner()).running)
}
pub fn stop_all(app: &AppHandle) {
    crate::ide_companion::cancel(app);
    if let Some(h) = app.try_state::<Hand>() {
        let mut s = h.0.lock().unwrap_or_else(|p| p.into_inner());
        action_log::global().end(s.log, Outcome::Stopped);
        s.epoch = s.epoch.wrapping_add(1);
        s.account = None;
    }
    if let Some(w) = app.get_webview_window(Surface::Hand.label()) {
        let _ = overlay::hide(&w);
    }
}
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceKeyState(state: i32, key: u16) -> bool;
}
pub(super) fn escaped() -> bool {
    unsafe { CGEventSourceKeyState(1, 53) }
}
fn current(app: &AppHandle, t: Ticket) -> bool {
    local_current(app, t) && account(app) == Some(t.account)
}
// Metadata-only enumeration checks local cancellation and consent without reading Keychain
// or resampling the screen for each directory entry. Dispatch still calls full `current`.
fn settings_current(app: &AppHandle, t: Ticket) -> bool {
    let Ok(runtime) = runtime::of(app) else {
        return false;
    };
    let (c, reset) = runtime.snapshot();
    !reset
        && c.is_on()
        && !c.paused
        && c.privacy.let_neb_click
        && c.privacy.show_in_captures
        && runtime.generation.load(Ordering::Acquire) == t.generation
}
fn local_current(app: &AppHandle, t: Ticket) -> bool {
    settings_current(app, t)
        && app.try_state::<Hand>().is_some_and(|h| {
            let s = h.0.lock().unwrap_or_else(|p| p.into_inner());
            s.owns(t) && s.motion.current(escaped(), mouse_position())
        })
}
fn begin(app: &AppHandle, goal: &str) -> Result<Ticket, String> {
    let runtime = runtime::of(app)?;
    let (c, reset) = runtime.snapshot();
    if reset || !c.is_on() || c.paused || !c.privacy.let_neb_click || !c.privacy.show_in_captures {
        return Err(
            "Enable Screen Coach, visible overlays and Let Neb click in local settings first."
                .into(),
        );
    }
    let owner = account(app).ok_or("Connect Screen Coach to your Neb account first.")?;
    let hand = app
        .try_state::<Hand>()
        .ok_or("Native Hand isn't initialized.")?;
    let mut s = hand.0.lock().unwrap_or_else(|p| p.into_inner());
    if s.running {
        return Err("Neb is still working. Press Esc to stop it first.".into());
    }
    crate::ide_companion::cancel(app);
    s.epoch = s.epoch.wrapping_add(1);
    s.running = true;
    s.account = Some(owner);
    s.motion.start(mouse_position());
    s.log = action_log::global().begin(Source::Hand, goal);
    s.started = Some(Instant::now());
    Ok(Ticket {
        epoch: s.epoch,
        generation: runtime.generation.load(Ordering::Acquire),
        account: owner,
    })
}
fn say(app: &AppHandle, text: &str, t: Ticket) {
    let handle = app.clone();
    let text = text.to_owned();
    let _ = app.run_on_main_thread(move || {
        if !current(&handle, t) {
            return;
        }
        if let (Some(window), Some(signin)) = (
            handle.get_webview_window(crate::MAIN),
            handle.try_state::<SignIn>(),
        ) {
            if page::require_app_page(&window, signin.app_url()).is_ok() {
                page::dispatch(&handle, page::SAY, json!({"text":text}));
            }
        }
    });
}
pub fn route_words(app: &AppHandle, text: &str) -> Result<bool, String> {
    route_intent(app, text, intent::intent_of(text, false))
}
pub fn route_intent(app: &AppHandle, text: &str, requested: Intent) -> Result<bool, String> {
    let text = protocol::clean_transcript(text);
    let mode = match requested {
        Intent::Write => None,
        Intent::Act => Some(Mode::Do),
        Intent::Show | Intent::ShowMe => Some(Mode::Show),
        _ => return Ok(false),
    };
    let ticket = begin(app, &text)?;
    watch_for_stop(app, ticket);
    let handle = app.clone();
    if std::thread::Builder::new()
        .name("neb-mac-hand".into())
        .spawn(move || {
            let result = if let Some(mode) = mode {
                run(&handle, ticket, &text, mode)
            } else {
                let result = if let Some(target) = super::source_access::candidate(&handle) {
                    write_source_only(&handle, ticket, &text, target)
                } else {
                    capture_session::capture_window(
                        &handle,
                        pipeline::Intent::Ask,
                        ticket.generation,
                    )
                    .and_then(|frame| {
                        approve_step(
                            &handle,
                            ticket,
                            &frame,
                            &Action::Write {
                                request: text.clone(),
                            },
                            false,
                            None,
                        )?;
                        write_document(&handle, ticket, &text, None, &frame)
                    })
                };
                record(
                    &handle,
                    ticket,
                    if crate::ide_companion::has_pending(&handle, ticket.generation, ticket.account)
                    {
                        LogKind::Wait
                    } else {
                        LogKind::Type
                    },
                    "",
                    if result.is_ok() {
                        Outcome::Done
                    } else {
                        Outcome::Failed
                    },
                );
                result
            };
            controls::complete_run(&handle, ticket, result, None);
        })
        .is_err()
    {
        if let Some(h) = app.try_state::<Hand>() {
            let mut state = h.0.lock().unwrap_or_else(|p| p.into_inner());
            action_log::global().end(state.log, Outcome::Failed);
            state.finish();
        }
        return Err("Couldn't start native Hand.".into());
    }
    Ok(true)
}
fn pause(app: &AppHandle, t: Ticket, duration: Duration) -> Result<(), String> {
    let end = Instant::now() + duration;
    while Instant::now() < end {
        if !current(app, t) {
            return Err("Stopped.".into());
        }
        std::thread::park_timeout(Duration::from_millis(30));
    }
    Ok(())
}
fn bound(frame: &NativeFrame) -> BoundTarget {
    BoundTarget {
        process: frame.target.process.clone(),
        window_id: frame.target.window_id,
        bounds: frame.target.quartz_points,
        generation: frame.generation,
    }
}
fn arm_command(
    app: &AppHandle,
    t: Ticket,
    frame: &NativeFrame,
    action: &actions::Action,
) -> Result<super::app_commands::SourceLease, String> {
    if !current(app, t) || !capture_session::is_current(app, frame) {
        return Err("The command source changed.".into());
    }
    let target = bound(frame);
    let action = action.clone();
    let grant = super::native_apps::grant(app, &target.process, true)
        .map(|grant| policy::NativeLease::after_verified_target(&target, grant));
    let active = Arc::new(AtomicBool::new(true));
    let live = active.clone();
    let handle = app.clone();
    let deadline = Instant::now() + Duration::from_millis(450);
    let (send, receive) = mpsc::sync_channel(1);
    app.run_on_main_thread(move || {
        if !live.load(Ordering::Acquire) || Instant::now() >= deadline {
            return;
        }
        let probe = super::app_commands::context_probe(&action);
        let result = super::app_commands::arm(&handle, &target, &action, || {
            live.load(Ordering::Acquire)
                && Instant::now() < deadline
                && current(&handle, t)
                && policy::authorize(&handle, &target, &probe, None, None, grant.as_ref()).is_ok()
                && current(&handle, t)
                && Instant::now() < deadline
                && live.load(Ordering::Acquire)
        });
        let _ = send.send(result);
    })
    .map_err(|_| "Couldn't verify the command source.")?;
    let result = receive.recv_timeout(deadline.saturating_duration_since(Instant::now()));
    active.store(false, Ordering::Release);
    match result {
        Ok(Ok(lease)) => Ok(lease),
        _ => Err(
            "Leave the original writable source focused before requesting this app command.".into(),
        ),
    }
}

fn perform(
    app: &AppHandle,
    t: Ticket,
    target: BoundTarget,
    action: actions::Action,
    label: Option<String>,
) -> Result<(), String> {
    perform_approved(app, t, target, action, label, None)
}
fn perform_approved(
    app: &AppHandle,
    t: Ticket,
    target: BoundTarget,
    action: actions::Action,
    label: Option<String>,
    permit: Option<&super::app_commands::Permit>,
) -> Result<(), String> {
    let command = super::app_commands::requested(&target.process.bundle_id, &action);
    let command_expires = permit.map(|permit| permit.expires());
    let source_id = permit.and_then(|permit| permit.claim(&target, &action));
    if command.is_some() && source_id.is_none() {
        return Err("This app command needs its own explicit native confirmation.".into());
    }
    if !current(app, t)
        || !capture_session::is_target_current(
            app,
            &pipeline::Target {
                window_id: target.window_id,
                process: target.process.clone(),
                quartz_points: target.bounds,
            },
            t.generation,
        )
    {
        return Err(
            "The target or privacy settings changed. Stopped before the next input.".into(),
        );
    }
    let browser = (super::app_policy::classify_app(&target.process.bundle_id)
        == super::app_policy::AppClass::Browser)
        .then(|| policy::BrowserLease::after_verified_target(&target));
    let native = super::native_apps::grant(app, &target.process, true)
        .map(|grant| policy::NativeLease::after_verified_target(&target, grant));
    let live = Arc::new(AtomicBool::new(true));
    let active = live.clone();
    let handle = app.clone();
    let deadline = Instant::now() + Duration::from_millis(450);
    let (tx, rx) = mpsc::sync_channel(1);
    app.run_on_main_thread(move || {
        if !active.load(Ordering::Acquire) || Instant::now() >= deadline {
            return;
        }
        let input = || {
            if command.is_some() {
                let probe = super::app_commands::context_probe(&action);
                super::app_commands::dispatch(
                    &target,
                    &action,
                    source_id.unwrap_or(0),
                    || {
                        active.load(Ordering::Acquire)
                            && Instant::now() < deadline
                            && current(&handle, t)
                            && command_expires.is_some_and(|expires| Instant::now() < expires)
                            && policy::authorize(
                                &handle,
                                &target,
                                &probe,
                                None,
                                browser.as_ref(),
                                native.as_ref(),
                            )
                            .is_ok()
                            && current(&handle, t)
                            && command_expires.is_some_and(|expires| Instant::now() < expires)
                            && Instant::now() < deadline
                            && active.load(Ordering::Acquire)
                    },
                    || {
                        current(&handle, t)
                            && command_expires.is_some_and(|expires| Instant::now() < expires)
                            && Instant::now() < deadline
                            && active.load(Ordering::Acquire)
                    },
                )
            } else {
                actions::perform(&target, &action, |expected, action| {
                    if !active.load(Ordering::Acquire)
                        || Instant::now() >= deadline
                        || !current(&handle, t)
                    {
                        return Err(actions::Error::Cancelled);
                    }
                    policy::authorize(
                        &handle,
                        expected,
                        action,
                        label.as_deref(),
                        browser.as_ref(),
                        native.as_ref(),
                    )
                })
                .map(|_| ())
            }
        };
        let result = if controls::borrows_pointer(&action) {
            borrowing(&handle, t, input)
                .map_err(|_| actions::Error::Cancelled)
                .and_then(|r| r)
        } else {
            input()
        };
        let _ = tx.send(result);
    })
    .map_err(|_| "Couldn't schedule native input.")?;
    let result = rx.recv_timeout(deadline.saturating_duration_since(Instant::now()));
    live.store(false, Ordering::Release);
    match result {
        Ok(Ok(()))=>Ok(()),
        _ if command.is_some()=>Err("The app command could not be confirmed. Inspect the app before requesting it again; this command will not be retried.".into()),
        _=>Err("Native input stopped because the app, focus or privacy check couldn't be verified. Any partial input stays in your document; use Undo if needed.".into()),
    }
}
fn type_text(app: &AppHandle, t: Ticket, target: &BoundTarget, text: &str) -> Result<(), String> {
    type_text_until(
        app,
        t,
        target,
        text,
        Instant::now() + Duration::from_secs(15 * 60),
    )
}
fn type_text_until(
    app: &AppHandle,
    t: Ticket,
    target: &BoundTarget,
    text: &str,
    deadline: Instant,
) -> Result<(), String> {
    let mut roll = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0x9e37_79b9, |t| t.subsec_nanos())
        | 1;
    for chunk in text_chunks(text) {
        if Instant::now() >= deadline {
            return Err("Typing reached its time limit. Any partial text stays in the document; use Undo if needed.".into());
        }
        let character = chunk.chars().next().ok_or("Empty typing piece.")?;
        perform(app, t, target.clone(), actions::Action::Text(chunk), None)?;
        roll ^= roll << 13;
        roll ^= roll >> 17;
        roll ^= roll << 5;
        pause(app, t, typing_pause(character, roll))?;
    }
    Ok(())
}
/// Same human cadence as win::typing::pause_after; every Unicode scalar receives a fresh
/// native authorization, and an emoji's UTF-16 surrogate pair remains in one event quantum.
fn typing_pause(c: char, roll: u32) -> Duration {
    let key = 8 + roll % 14;
    let breath = match c {
        '\n' => 160 + (roll >> 8) % 120,
        '.' | '!' | '?' => 80 + (roll >> 8) % 90,
        ',' | ';' | ':' => 35 + (roll >> 8) % 40,
        ' ' if (roll >> 4).is_multiple_of(19) => 90 + (roll >> 8) % 110,
        _ => 0,
    };
    Duration::from_millis(u64::from(key + breath))
}
fn text_chunks(text: &str) -> impl Iterator<Item = String> + '_ {
    text.chars().map(|c| c.to_string())
}
fn show_pointer(app: &AppHandle, t: Ticket, point: target::Point, label: &str) {
    let handle = app.clone();
    let label = label.to_owned();
    let _ = app.run_on_main_thread(move || {
        if !current(&handle, t) {
            return;
        }
        if let Ok(window) = overlay::ensure(&handle, Surface::Hand) {
            if let Some(rect) = target::Rect::new(point.x - 4., point.y - 4., 40., 40.) {
                let _ = overlay::place(&window, rect);
            }
            let _ = overlay::dispatch(
                &handle,
                Surface::Hand,
                "mew:hand-look",
                &json!({"look":"here","label":label}),
            );
            let _ = overlay::show_quietly(&window);
        }
    });
}
/// Clamp the start to the verified target: native cursor movement never traverses another
/// application's window. Every emitted point still receives the ordinary Move policy proof.
fn glide_path(
    bounds: target::Rect,
    from: target::Point,
    to: target::Point,
) -> Option<Vec<target::Point>> {
    if !bounds.contains(to) || !from.x.is_finite() || !from.y.is_finite() {
        return None;
    }
    let clamp = |p: target::Point| target::Point {
        x: p.x.clamp(
            bounds.x,
            bounds.x + bounds.width - (bounds.width / 2.).min(0.5),
        ),
        y: p.y.clamp(
            bounds.y,
            bounds.y + bounds.height - (bounds.height / 2.).min(0.5),
        ),
    };
    let from = clamp(from);
    let mut path = (1..=22)
        .map(|step| {
            let (x, y) = hand::glide_point(
                (from.x as i32, from.y as i32),
                (to.x as i32, to.y as i32),
                step,
                22,
            );
            clamp(target::Point {
                x: f64::from(x),
                y: f64::from(y),
            })
        })
        .collect::<Vec<_>>();
    *path.last_mut()? = to;
    Some(path)
}
fn glide(
    app: &AppHandle,
    t: Ticket,
    target: &BoundTarget,
    to: target::Point,
    label: &str,
) -> Result<(), String> {
    let from = super::input::cursor().ok_or("The cursor position is unavailable.")?;
    let path = glide_path(target.bounds, from, to)
        .ok_or("The pointer target is outside the verified document.")?;
    let deadline = Instant::now() + Duration::from_secs(3);
    for point in path {
        if Instant::now() >= deadline || !current(app, t) {
            return Err("The pointer movement was cancelled or timed out.".into());
        }
        perform(app, t, target.clone(), actions::Action::Move(point), None)?;
        show_pointer(app, t, point, label);
        pause(app, t, Duration::from_millis(16))?;
    }
    Ok(())
}
fn point(frame: &NativeFrame, p: protocol::Point) -> target::Point {
    let bounds = frame.target.quartz_points;
    target::Point {
        x: bounds.x + (f64::from(p.x) / 1000. * bounds.width).min(bounds.width - 0.5),
        y: bounds.y + (f64::from(p.y) / 1000. * bounds.height).min(bounds.height - 0.5),
    }
}
fn key(key: hand::PlainKey) -> Result<actions::Action, String> {
    use actions::{PlainKey as K, Shortcut as S};
    use hand::PlainKey as W;
    Ok(match key {
        W::Enter => actions::Action::Key(K::Enter),
        W::Escape => actions::Action::Key(K::Escape),
        W::Tab => actions::Action::Key(K::Tab),
        W::Backspace => actions::Action::Key(K::Backspace),
        W::Up => actions::Action::Key(K::Up),
        W::Down => actions::Action::Key(K::Down),
        W::Left => actions::Action::Key(K::Left),
        W::Right => actions::Action::Key(K::Right),
        W::PageUp => actions::Action::Key(K::PageUp),
        W::PageDown => actions::Action::Key(K::PageDown),
        W::Home => actions::Action::Key(K::Home),
        W::End => actions::Action::Key(K::End),
        W::F5 => actions::Action::Key(K::Refresh),
        W::ShiftTab => actions::Action::Shortcut(S::ShiftTab),
        W::AltLeft => actions::Action::Shortcut(S::Back),
        W::CtrlHome => actions::Action::Shortcut(S::DocumentStart),
        W::CtrlEnd => actions::Action::Shortcut(S::DocumentEnd),
        W::CtrlL => actions::Action::Shortcut(S::AddressBar),
        W::CtrlT => actions::Action::Shortcut(S::NewTab),
        W::CtrlF => actions::Action::Shortcut(S::Find),
        W::CtrlN => actions::Action::Shortcut(S::NewDocument),
        W::CtrlS => actions::Action::Shortcut(S::Save),
        W::Windows => {
            return Err("That Windows-only key has no equivalent in this Mac workflow.".into())
        }
    })
}
fn run(app: &AppHandle, t: Ticket, goal: &str, mode: Mode) -> Result<(), String> {
    let started = Instant::now();
    let mut history = Vec::new();
    let mut plan = String::new();
    let mut notes = Vec::new();
    let mut just_typed = false;
    let mac_goal = protocol::clean_transcript(&format!("On macOS: {goal}"));
    for step in 0..hand::MAX_STEPS {
        if !current(app, t) || !hand::within_limits(step, started.elapsed()) {
            return Err("Stopped at the native Hand limit.".into());
        }
        let frame = capture_session::capture_window(app, pipeline::Intent::Ask, t.generation)?;
        let body = hand::act_body(
            &mac_goal,
            mode,
            &frame.server_meta(),
            Memory {
                history: &history,
                plan: &plan,
                notes: &notes,
            },
            frame.captured.jpeg.as_slice(),
        );
        let cancelled = || !current(app, t) || !capture_session::is_current(app, &frame);
        let mut reply = None;
        for retry in 0..4 {
            match service_call::post_bound(
                app,
                "api/screen/act",
                body.as_slice(),
                &t.account,
                &cancelled,
            ) {
                Ok(bytes) => {
                    reply = hand::parse_act_reply(bytes.as_slice());
                    if reply.is_some() {
                        break;
                    }
                }
                Err(service_call::CallError::Account(e) | service_call::CallError::Limited(e)) => {
                    return Err(e)
                }
                Err(service_call::CallError::Cancelled) => return Err("Stopped.".into()),
                _ => {}
            }
            if retry < 3 {
                pause(app, t, Duration::from_secs(8))?;
            }
        }
        let reply =
            reply.ok_or("I couldn't plan the next step. Stopped without taking an action.")?;
        if cancelled() {
            return Err("The screen changed. Stopped.".into());
        }
        if let Some(next) = reply.plan {
            plan = next;
        }
        if let Some(note) = reply.note {
            notes.push(note);
            if notes.len() > 30 {
                notes.remove(0);
            }
        }
        say(app, &reply.speech, t);
        let target = bound(&frame);
        let command_permit = approve_step(
            app,
            t,
            &frame,
            &reply.action,
            just_typed,
            Some((mode, goal)),
        )?;
        let ends_command_run = command_permit.is_some()
            && !matches!(
                &reply.action,
                Action::Key {
                    key: hand::PlainKey::CtrlF
                }
            );
        if crate::ide_companion::supports(&frame.target.process.bundle_id) {
            match &reply.action {
                Action::Type { text } => {
                    if mode == Mode::Show {
                        return Err("Show mode does not prepare source edits.".into());
                    }
                    prepare_source(app, t, &frame, text.clone())?;
                    record(app, t, LogKind::Wait, "Source edit prepared", Outcome::Done);
                    return Ok(());
                }
                Action::Write { request } => {
                    if mode == Mode::Show {
                        return Err("Show mode does not prepare source edits.".into());
                    }
                    write_document(app, t, request, Some(&notes.join("\n")), &frame)?;
                    record(app, t, LogKind::Wait, "Source edit prepared", Outcome::Done);
                    return Ok(());
                }
                _ => {}
            }
        }
        let (_, mut log_kind, log_label) = step_policy(&reply.action);
        let mut explicit_outcome = None;
        let typed = matches!(&reply.action, Action::Type { .. } | Action::Write { .. });
        let result = (|| -> Result<String, String> {
            Ok(match reply.action {
                Action::Done | Action::Stop => return Ok(String::new()),
                Action::Wait => {
                    pause(app, t, Duration::from_millis(1500))?;
                    "Waited for the app.".to_owned()
                }
                Action::Point { point: p, label } => {
                    glide(app, t, &target, point(&frame, p), &label)?;
                    pause(app, t, Duration::from_secs(8))?;
                    return Ok(String::new());
                }
                Action::Click {
                    point: p,
                    label,
                    button,
                    double,
                } => {
                    let p = point(&frame, p);
                    glide(app, t, &target, p, &label)?;
                    if hand::risky_label(&label) {
                        log_kind = LogKind::Point;
                        explicit_outcome = Some(Outcome::Refused);
                        return Err("That control needs your own click. I've pointed to it.".into());
                    }
                    let action = actions::Action::Click {
                        point: p,
                        click_count: 1,
                        button: if button == hand::Button::Left {
                            actions::Button::Primary
                        } else {
                            actions::Button::Secondary
                        },
                    };
                    perform_approved(
                        app,
                        t,
                        target.clone(),
                        action.clone(),
                        Some(label.clone()),
                        command_permit.as_ref(),
                    )?;
                    if double {
                        pause(app, t, Duration::from_millis(45))?;
                        let second = match action {
                            actions::Action::Click { point, button, .. } => {
                                actions::Action::Click {
                                    point,
                                    button,
                                    click_count: 2,
                                }
                            }
                            _ => unreachable!(),
                        };
                        perform_approved(
                            app,
                            t,
                            target,
                            second,
                            Some(label.clone()),
                            command_permit.as_ref(),
                        )?;
                    }
                    format!("Clicked {label}.")
                }
                Action::Scroll {
                    point: p,
                    direction,
                    amount,
                } => {
                    let p = point(&frame, p);
                    glide(app, t, &target, p, "")?;
                    perform(
                        app,
                        t,
                        target,
                        actions::Action::Scroll {
                            point: p,
                            vertical: if direction == hand::Direction::Up {
                                amount * 120
                            } else {
                                -amount * 120
                            },
                            horizontal: 0,
                        },
                        None,
                    )?;
                    "Scrolled.".into()
                }
                Action::Type { text } => {
                    type_text(app, t, &target, &text)?;
                    "Typed a short line.".into()
                }
                Action::Key { key: k } => {
                    perform_approved(app, t, target, key(k)?, None, command_permit.as_ref())?;
                    format!("Pressed {}.", k.name())
                }
                Action::Write { request } => {
                    write_document(app, t, &request, Some(&notes.join("\n")), &frame)?;
                    "Wrote the requested text.".into()
                }
                Action::Open {
                    what,
                    target: requested,
                } => {
                    let opened = open(app, t, &frame, what, &requested);
                    if opened.is_err() {
                        explicit_outcome = Some(Outcome::Failed);
                    }
                    // Cancellation/target invalidation must stop; a safe unresolved destination
                    // is feedback for the next bounded planner step, as on Windows.
                    if !current(app, t)
                        || !capture_session::is_current(app, &frame) && opened.is_err()
                    {
                        return Err("Stopped before trying another destination.".into());
                    }
                    open_history(&requested, opened)
                }
            })
        })();
        record(
            app,
            t,
            log_kind,
            &log_label,
            explicit_outcome.unwrap_or(if result.is_ok() {
                Outcome::Done
            } else {
                Outcome::Failed
            }),
        );
        let description = result?;
        // Menu opening, saving and creating are one operation. A new model plan cannot
        // inherit this consent or select an executable item in the resulting menu.
        if ends_command_run {
            return Ok(());
        }
        just_typed = typed;
        if description.is_empty() {
            return Ok(());
        }
        history.push(description);
        if history.len() > 20 {
            history.remove(0);
        }
        pause(app, t, Duration::from_millis(500))?;
    }
    Err("Stopped after 80 actions. Review what changed before continuing.".into())
}
fn open_history(requested: &str, result: Result<(), String>) -> String {
    let requested: String = requested.chars().take(100).collect();
    match result { Ok(()) => format!("Opened {requested}."), Err(_) => format!("Couldn't open {requested}: no matching installed application or safe destination was available. Try another route.") }
}
fn open(
    app: &AppHandle,
    t: Ticket,
    frame: &NativeFrame,
    what: hand::OpenWhat,
    requested: &str,
) -> Result<(), String> {
    if !current(app, t) || !capture_session::is_current(app, frame) {
        return Err("Stopped before opening the requested destination.".into());
    }
    let result = match what {
        hand::OpenWhat::Site => {
            if !hand::safe_url(requested) {
                return Err("That address isn't safe to open.".into());
            }
            std::process::Command::new("/usr/bin/open")
                .arg("--")
                .arg(requested)
                .status()
        }
        hand::OpenWhat::App => {
            // Enumeration only reads bundle metadata. Keep its per-entry cancellation
            // check cheap; repeat the full native frame/privacy proof before opening.
            let found = super::installed_apps::resolve(requested, &|| local_current(app, t))?;
            let valid = || current(app, t) && capture_session::is_current(app, frame);
            let path = found.checked_path(&valid)?;
            std::process::Command::new("/usr/bin/open")
                .arg("-a")
                .arg(path)
                .status()
        }
    };
    if !result.is_ok_and(|r| r.success()) {
        return Err("The requested destination couldn't be opened.".into());
    }
    pause(app, t, Duration::from_millis(2500))
}

/// Validate every stream event before dispatching that piece. A later failure retains an
/// explicit partial-input result; a malformed piece itself never reaches native input.
#[derive(Default)]
pub(super) struct Writing {
    started: bool,
    kind: Option<write::WriteKind>,
    done: bool,
    text: String,
    speech: Option<String>,
    error: Option<String>,
}
impl Drop for Writing {
    fn drop(&mut self) {
        crate::screen::secret::wipe(unsafe { self.text.as_bytes_mut() });
    }
}
impl Writing {
    pub(super) fn feed(&mut self, line: &str) {
        if self.error.is_some() {
            return;
        }
        match write::parse_write_event(line) {
            Some(WriteEvent::Start { speech, kind, .. }) if !self.started && !self.done => {
                self.started = true;
                self.kind = Some(kind);
                self.speech = Some(speech);
            }
            Some(WriteEvent::Text { text }) if self.started && !self.done => {
                if self.text.chars().count() + text.chars().count() > write::TEXT_CHARS {
                    self.error = Some("The writing exceeded its size limit.".into());
                } else {
                    self.text.push_str(&text);
                }
            }
            Some(WriteEvent::Done) if self.started && !self.done => self.done = true,
            Some(WriteEvent::Error { message }) => self.error = Some(message),
            _ => self.error = Some("The writing reply was incomplete or malformed.".into()),
        }
    }
    fn feed_live(
        &mut self,
        line: &str,
        deliver: &mut impl FnMut(Option<&str>, Option<&str>) -> Result<(), String>,
    ) -> Result<(), String> {
        let previous = self.text.len();
        self.feed(line);
        if let Some(error) = &self.error {
            return Err(error.clone());
        }
        let speech = self.speech.take();
        let text = (self.text.len() > previous).then(|| &self.text[previous..]);
        if let Err(error) = deliver(speech.as_deref(), text) {
            self.error = Some(error.clone());
            return Err(error);
        }
        Ok(())
    }
    // A source companion receives only the complete validated result, never stream pieces.
    fn feed_for_source(
        &mut self,
        line: &str,
        deferred: bool,
        deliver: &mut impl FnMut(Option<&str>, Option<&str>) -> Result<(), String>,
    ) -> Result<(), String> {
        if !deferred {
            return self.feed_live(line, deliver);
        }
        self.feed(line);
        if let Some(error) = &self.error {
            return Err(error.clone());
        }
        if let Some(speech) = self.speech.take() {
            deliver(Some(&speech), None)?;
        }
        Ok(())
    }
    pub(super) fn take_prepared(&mut self) -> Result<String, String> {
        self.validate()?;
        Ok(std::mem::take(&mut self.text))
    }
    pub(super) fn take_prepared_kind(
        &mut self,
        expected: write::WriteKind,
    ) -> Result<String, String> {
        self.validate()?;
        if self.kind != Some(expected) {
            return Err("The writing reply did not match the requested source operation.".into());
        }
        self.take_prepared()
    }
    pub(super) fn validate(&self) -> Result<(), String> {
        if let Some(error) = &self.error {
            Err(error.clone())
        } else if !self.started || !self.done || self.text.is_empty() {
            Err("The writing reply ended before it was complete.".into())
        } else {
            Ok(())
        }
    }
}
enum WriteDelivery {
    Line(String),
    Finished(Result<(), String>),
}
fn write_document(
    app: &AppHandle,
    t: Ticket,
    request: &str,
    material: Option<&str>,
    frame: &NativeFrame,
) -> Result<(), String> {
    let body = write::write_body(
        request,
        material,
        &frame.server_meta(),
        frame.captured.jpeg.as_slice(),
    );
    let stopped = Arc::new(AtomicBool::new(false));
    let network_stop = stopped.clone();
    let handle = app.clone();
    let target = frame.target.clone();
    // Producer validation bounds the entire queue to at most TEXT_CHARS nonempty text
    // events (+Start/Done), regardless of network chunking. Native typing never stalls the
    // HTTP reader or consumes its 90-second network deadline.
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("neb-mac-write-stream".into())
        .spawn(move || {
            let mut lines = protocol::LineSplitter::default();
            let mut checked = Writing::default();
            let mut failure = None;
            let cancelled = || {
                network_stop.load(Ordering::Acquire)
                    || !current(&handle, t)
                    || !capture_session::is_target_current(&handle, &target, t.generation)
            };
            let response = service_call::post_stream_bound(
                &handle,
                "api/screen/write",
                body.as_slice(),
                &t.account,
                &cancelled,
                |chunk| {
                    if network_stop.load(Ordering::Acquire) {
                        return;
                    }
                    for line in lines.push(chunk) {
                        checked.feed(&line);
                        if let Some(error) = &checked.error {
                            failure = Some(error.clone());
                            network_stop.store(true, Ordering::Release);
                            break;
                        }
                        if tx.send(WriteDelivery::Line(line)).is_err() {
                            network_stop.store(true, Ordering::Release);
                            break;
                        }
                    }
                },
            );
            if failure.is_none() && response.is_ok() {
                if let Some(line) = lines.finish() {
                    checked.feed(&line);
                    if let Some(error) = &checked.error {
                        failure = Some(error.clone());
                    } else {
                        let _ = tx.send(WriteDelivery::Line(line));
                    }
                }
            }
            let result = failure.map_or_else(
                || {
                    response
                        .map_err(|e| e.to_string())
                        .and_then(|_| checked.validate())
                },
                Err,
            );
            let _ = tx.send(WriteDelivery::Finished(result));
        })
        .map_err(|_| "Couldn't start the writing stream.".to_owned())?;
    let mut writing = Writing::default();
    let deferred = crate::ide_companion::supports(&frame.target.process.bundle_id);
    let mut typed = 0usize;
    let target = bound(frame);
    let deadline = Instant::now() + Duration::from_secs(15 * 60);
    let mut deliver = |speech: Option<&str>, text: Option<&str>| {
        if !current(app, t) {
            return Err("Stopped.".into());
        }
        if let Some(speech) = speech {
            say(app, speech, t);
        }
        if let Some(text) = text {
            type_text_until(app, t, &target, text, deadline)?;
            typed += text.chars().count();
        }
        Ok(())
    };
    let result = loop {
        if !current(app, t) || Instant::now() >= deadline {
            break Err("Writing was cancelled or reached its time limit.".into());
        }
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(WriteDelivery::Line(line)) => {
                if let Err(error) = writing.feed_for_source(&line, deferred, &mut deliver) {
                    break Err(error);
                }
            }
            Ok(WriteDelivery::Finished(result)) => break result.and_then(|_| writing.validate()),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                break Err("The writing stream ended before it was complete.".into())
            }
        }
    };
    stopped.store(true, Ordering::Release);
    result.map_err(|message| partial_write_message(&message, typed))?;
    if deferred {
        prepare_source(app, t, frame, writing.take_prepared()?)?;
    }
    Ok(())
}

fn prepare_source(
    app: &AppHandle,
    t: Ticket,
    frame: &NativeFrame,
    text: String,
) -> Result<(), String> {
    if !current(app, t) || !capture_session::is_current(app, frame) {
        return Err("Stopped before preparing the source edit.".into());
    }
    crate::ide_companion::prepare(
        app,
        &frame.target,
        t.generation,
        t.account,
        text,
        frame.content_stamp(),
    )?;
    if !current(app, t) {
        crate::ide_companion::cancel(app);
        return Err("The source edit was cancelled.".into());
    }
    Ok(())
}
fn write_source_only(
    app: &AppHandle,
    t: Ticket,
    request: &str,
    target: pipeline::Target,
) -> Result<(), String> {
    if !current(app, t) || !super::source_access::current(app, &target) {
        return Err("Approve this signed app for reading in Privacy → Other native apps, enable Let Neb click, and leave exactly one writable source window focused.".into());
    }
    let stamp = capture_session::content_stamp();
    let valid = || current(app, t);
    if super::markedit_source::supports(&target.process.bundle_id) {
        let snapshot = super::markedit_source::snapshot(app, &target, &valid)?;
        if !snapshot.is_insertion() {
            return Err("Source-only writing inserts new content at an empty caret. Remove the selection and describe the new content to write.".into());
        }
        let mut text = super::source_write::generate(
            app,
            &t.account,
            request,
            &target.process.bundle_id,
            &valid,
        )?;
        let outcome = if super::source_access::current(app, &target)
            && super::markedit_source::current(app, &target, &snapshot, &valid)
        {
            super::markedit_source::apply(app, &target, snapshot, &text, &valid)
        } else {
            Err("The source or privacy settings changed before applying the edit.".into())
        };
        crate::screen::secret::wipe(unsafe { text.as_bytes_mut() });
        outcome?;
        say(
            app,
            "Source edit applied. Use Undo in MarkEdit to reverse it.",
            t,
        );
    } else {
        let text = super::source_write::generate(
            app,
            &t.account,
            request,
            &target.process.bundle_id,
            &valid,
        )?;
        if !valid() || !super::source_access::current(app, &target) {
            return Err("The source or privacy settings changed before preparing the edit.".into());
        }
        crate::ide_companion::prepare(app, &target, t.generation, t.account, text, stamp)?;
        say(
            app,
            "Source edit prepared. Use Apply Neb's Prepared Edit in your editor.",
            t,
        );
    }
    Ok(())
}

pub(super) fn selected_source(
    app: &AppHandle,
    generation: u64,
    request: super::source_write::SelectedRequest<'_>,
) -> Result<(), String> {
    use super::source_write::SelectedRequest;
    if runtime::of(app)?.generation.load(Ordering::Acquire) != generation {
        return Err("That source request was cancelled.".into());
    }
    let target = super::source_access::candidate(app)
        .ok_or("Focus a supported local editor and select the text you want to replace.")?;
    if matches!(request, SelectedRequest::Rewrite(_))
        && !super::markedit_source::supports(&target.process.bundle_id)
    {
        return Err("Use Rewrite Selected Text from your editor's Neb companion. It shows the selection before sharing it.".into());
    }
    let ticket = begin(app, "Edit selected source")?;
    watch_for_stop(app, ticket);
    let result = selected_source_inner(app, ticket, &target, request);
    let pending = crate::ide_companion::has_pending(app, ticket.generation, ticket.account);
    record(
        app,
        ticket,
        if pending {
            LogKind::Wait
        } else {
            LogKind::Type
        },
        "",
        if result.is_ok() {
            Outcome::Done
        } else {
            Outcome::Failed
        },
    );
    controls::complete_run(
        app,
        ticket,
        result,
        super::markedit_source::supports(&target.process.bundle_id)
            .then_some("Source edit applied. Use Undo to reverse it."),
    );
    Ok(())
}

fn selected_source_inner(
    app: &AppHandle,
    ticket: Ticket,
    target: &pipeline::Target,
    request: super::source_write::SelectedRequest<'_>,
) -> Result<(), String> {
    use super::{markedit_source, source_access, source_write};
    use source_write::SelectedRequest;
    let valid = || current(app, ticket);
    if !valid() || !source_access::current(app, target) {
        return Err("Approve this signed editor in Privacy → Other native apps and leave one writable source editor focused.".into());
    }
    let stamp = capture_session::content_stamp();
    match request {
        SelectedRequest::Literal(text) => {
            if !crate::ide_companion::protocol::valid_text(text) {
                return Err(
                    "Say “Replace selection with” followed by the exact text to insert.".into(),
                );
            }
            if !markedit_source::supports(&target.process.bundle_id) {
                return crate::ide_companion::prepare_literal(
                    app,
                    target,
                    ticket.generation,
                    ticket.account,
                    text.to_owned(),
                    stamp,
                );
            }
            let snapshot = markedit_source::snapshot(app, target, &valid)?;
            if snapshot.is_insertion() {
                return Err("Select the source text you want to replace.".into());
            }
            markedit_source::apply(app, target, snapshot, text, &valid)?;
        }
        SelectedRequest::Rewrite(instruction) => {
            let (snapshot, excerpt) = markedit_source::selection(app, target, &valid)?;
            let excerpt = std::str::from_utf8(excerpt.as_slice())
                .map_err(|_| "Couldn't verify the selected text.")?;
            let units = excerpt.encode_utf16().count() as u32;
            source_write::reviewed_excerpt(app, excerpt, units)?;
            borrowing(app, ticket, || {
                super::source_consent::confirm(
                    app,
                    target,
                    excerpt,
                    &valid,
                    &|| markedit_source::consent_phase(app, target, &snapshot, true, &valid),
                    &|| markedit_source::consent_phase(app, target, &snapshot, false, &valid),
                )
            })??;
            let confirmed_stamp = capture_session::content_stamp();
            let live = || {
                valid()
                    && capture_session::content_stamp() == confirmed_stamp
                    && source_access::current(app, target)
            };
            if !markedit_source::current(app, target, &snapshot, &live) {
                return Err("The selection changed after confirmation.".into());
            }
            let text = crate::screen::secret::SecretBytes::from_vec(
                source_write::rewrite(
                    app,
                    &ticket.account,
                    instruction,
                    &target.process.bundle_id,
                    excerpt,
                    units,
                    &live,
                    &|| markedit_source::current(app, target, &snapshot, &live),
                )?
                .into_bytes(),
            );
            let replacement = std::str::from_utf8(text.as_slice())
                .map_err(|_| "The source rewrite was unavailable.")?;
            markedit_source::apply(app, target, snapshot, replacement, &live)?;
        }
    }
    Ok(())
}
fn partial_write_message(message: &str, typed: usize) -> String {
    if typed == 0 {
        message.to_owned()
    } else {
        format!("{message} Some text was already typed; use Undo to remove it.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn completed_run_tickets_cannot_authorize_queued_callbacks_or_replacement_runs() {
        let ticket = Ticket {
            epoch: 7,
            generation: 1,
            account: [1; 32],
        };
        let mut state = State {
            running: true,
            epoch: 7,
            account: Some(ticket.account),
            ..State::default()
        };
        assert!(state.owns(ticket));
        state.running = false;
        assert!(
            !state.owns(ticket),
            "completion must revoke queued callback authority"
        );
        let completed = state.finish();
        assert!(!state.owns(ticket));
        assert_eq!(completed, 8);
        state.running = true;
        state.epoch += 1;
        state.account = Some(ticket.account);
        assert!(
            !state.owns(ticket),
            "a replacement run cannot inherit an old ticket"
        );
    }
    #[test]
    fn streamed_text_keeps_the_physical_mouse_watch_live() {
        assert!(!controls::borrows_pointer(&actions::Action::Text(
            "hello".into()
        )));
        assert!(!controls::borrows_pointer(&actions::Action::Key(
            actions::PlainKey::Enter
        )));
        assert!(controls::borrows_pointer(&actions::Action::Key(
            actions::PlainKey::Escape
        )));
        assert!(controls::borrows_pointer(&actions::Action::Move(
            target::Point { x: 10., y: 20. }
        )));
    }
    #[test]
    fn step_confirmations_and_logs_never_use_typed_text() {
        for action in [
            Action::Type {
                text: "secret ada@example.com".into(),
            },
            Action::Write {
                request: "private material".into(),
            },
        ] {
            let (kind, log_kind, label) = step_policy(&action);
            assert_eq!(kind, StepKind::Type);
            assert_eq!(log_kind, LogKind::Type);
            assert!(label.is_empty());
            assert_eq!(
                copilot::gate(Level::CoPilot, kind, &label, false),
                Gate::AskNext("Next: type into the box".into())
            );
        }
        let (kind, _, label) = step_policy(&Action::Key {
            key: hand::PlainKey::Enter,
        });
        assert!(matches!(
            copilot::gate(
                Level::DoIt,
                kind,
                &label,
                hand::enter_needs_confirming(hand::PlainKey::Enter, true)
            ),
            Gate::Confirm(_)
        ));
        assert_eq!(
            copilot::gate(Level::CoPilot, StepKind::Wait, "", false),
            Gate::Go
        );
    }
    #[test]
    fn writing_delivers_validated_pieces_before_done_and_reports_later_failure() {
        let mut writing = Writing::default();
        let mut output = Vec::new();
        let mut deliver = |speech: Option<&str>, text: Option<&str>| {
            if let Some(speech) = speech {
                output.push(format!("say:{speech}"));
            }
            if let Some(text) = text {
                output.push(format!("type:{text}"));
            }
            Ok(())
        };
        writing.feed_live(r#"{"type":"start","speech":"Writing now","kind":"insert","turnId":"00000000-0000-4000-8000-000000000001"}"#,&mut deliver).unwrap();
        writing
            .feed_live(r#"{"type":"text","text":"First piece"}"#, &mut deliver)
            .unwrap();
        assert!(!writing.done);
        assert!(writing.validate().is_err());
        writing
            .feed_live(r#"{"type":"text","text":"bad\u0000"}"#, &mut deliver)
            .unwrap_err();
        assert_eq!(output, vec!["say:Writing now", "type:First piece"]);
        assert!(partial_write_message("The stream ended.", 11).contains("Undo"));
        assert_eq!(partial_write_message("Stopped.", 0), "Stopped.");
    }
    #[test]
    fn delivery_failure_stops_all_later_stream_input() {
        let mut writing = Writing::default();
        let mut calls = 0;
        let mut deliver = |_: Option<&str>, _: Option<&str>| {
            calls += 1;
            Err("Target changed".to_owned())
        };
        assert!(writing.feed_live(r#"{"type":"start","speech":"Writing","kind":"insert","turnId":"00000000-0000-4000-8000-000000000001"}"#,&mut deliver).is_err());
        assert!(writing
            .feed_live(r#"{"type":"text","text":"Never typed"}"#, &mut deliver)
            .is_err());
        assert_eq!(calls, 1);
        assert!(writing.text.is_empty());
    }
    #[test]
    fn companion_stream_waits_for_done_and_never_dispatches_partial_source_text() {
        let mut writing = Writing::default();
        let mut typed = Vec::new();
        let mut deliver = |_: Option<&str>, text: Option<&str>| {
            if let Some(text) = text {
                typed.push(text.to_owned());
            }
            Ok(())
        };
        writing.feed_for_source(r#"{"type":"start","speech":"Preparing","kind":"insert","turnId":"00000000-0000-4000-8000-000000000001"}"#, true, &mut deliver).unwrap();
        writing
            .feed_for_source(
                r#"{"type":"text","text":"let a = 1;\n"}"#,
                true,
                &mut deliver,
            )
            .unwrap();
        assert!(writing.take_prepared().is_err());
        writing
            .feed_for_source(r#"{"type":"done"}"#, true, &mut deliver)
            .unwrap();
        assert!(
            typed.is_empty(),
            "deferred edits must never use keyboard delivery"
        );
        assert_eq!(writing.take_prepared().unwrap(), "let a = 1;\n");
        assert!(
            writing.take_prepared().is_err(),
            "preparation is single use"
        );
    }
    #[test]
    fn companion_stream_error_and_truncation_never_produce_a_prepared_edit() {
        for last in [None, Some(r#"{"type":"error","message":"Stopped"}"#)] {
            let mut writing = Writing::default();
            let mut deliver = |_: Option<&str>, text: Option<&str>| {
                assert!(text.is_none());
                Ok(())
            };
            writing.feed_for_source(r#"{"type":"start","speech":"Preparing","kind":"insert","turnId":"00000000-0000-4000-8000-000000000001"}"#, true, &mut deliver).unwrap();
            writing
                .feed_for_source(r#"{"type":"text","text":"partial"}"#, true, &mut deliver)
                .unwrap();
            if let Some(last) = last {
                assert!(writing.feed_for_source(last, true, &mut deliver).is_err());
            }
            assert!(writing.take_prepared().is_err());
        }
    }
    #[test]
    fn unresolved_destinations_are_bounded_planner_feedback() {
        assert_eq!(open_history("Pages", Ok(())), "Opened Pages.");
        let failed = open_history(
            &"x".repeat(2000),
            Err("Internal path must not be repeated".into()),
        );
        assert!(failed.contains("Try another route"));
        assert!(!failed.contains("Internal path"));
        assert!(failed.len() < 250);
    }
    #[test]
    fn glide_uses_shared_easing_and_never_leaves_verified_window() {
        let bounds = target::Rect::new(-1440., -200., 1200., 800.).unwrap();
        let to = target::Point { x: -600., y: 300. };
        let points = glide_path(
            bounds,
            target::Point {
                x: 5000.,
                y: -2000.,
            },
            to,
        )
        .unwrap();
        assert_eq!(points.len(), 22);
        assert!(points.iter().all(|p| bounds.contains(*p)));
        assert_eq!(points.last(), Some(&to));
        assert!(glide_path(bounds, to, target::Point { x: 0., y: 0. }).is_none());
        assert!(glide_path(bounds, target::Point { x: f64::NAN, y: 0. }, to).is_none());
    }
    #[test]
    fn single_scalar_typing_keeps_unicode_and_human_punctuation_pauses() {
        let text = "é😀a\n".repeat(3000);
        let pieces = text_chunks(&text).collect::<Vec<_>>();
        assert_eq!(pieces.len(), 12_000);
        assert!(pieces
            .iter()
            .all(|p| p.chars().count() == 1 && p.encode_utf16().count() <= 2));
        assert_eq!(pieces.concat(), text);
        assert!(typing_pause('a', 0).as_millis() >= 8);
        assert!(typing_pause('.', 0) > typing_pause('a', 0));
        assert!(typing_pause('\n', 0) > typing_pause('.', 0));
    }
    #[test]
    fn chunks_preserve_unicode_without_splitting_surrogates() {
        let text = "A😀".repeat(40);
        let chunks = text_chunks(&text).collect::<Vec<_>>();
        assert!(chunks
            .iter()
            .all(|c| c.chars().count() == 1 && c.encode_utf16().count() <= 2));
        assert_eq!(chunks.concat(), text);
    }
    #[test]
    fn rejects_out_of_order_and_truncated_write_streams() {
        let mut w = Writing::default();
        w.feed(r#"{"type":"text","text":"danger"}"#);
        assert!(w.validate().is_err());
        let mut w = Writing::default();
        w.feed(r#"{"type":"start","speech":"Writing","kind":"insert","turnId":"00000000-0000-4000-8000-000000000001"}"#);
        w.feed(r#"{"type":"text","text":"Good text"}"#);
        assert!(w.validate().is_err());
        w.feed(r#"{"type":"done"}"#);
        assert!(w.validate().is_ok());
        w.feed(r#"{"type":"text","text":"late text"}"#);
        assert!(w.validate().is_err());
    }
    #[test]
    fn maps_only_allowlisted_navigation_keys() {
        assert_eq!(
            key(hand::PlainKey::CtrlL).unwrap(),
            actions::Action::Shortcut(actions::Shortcut::AddressBar)
        );
        assert!(key(hand::PlainKey::Windows).is_err());
    }
    #[test]
    fn stream_malicious_controls_never_reach_typing() {
        let mut w = Writing::default();
        w.feed(r#"{"type":"start","speech":"Writing","kind":"insert","turnId":"00000000-0000-4000-8000-000000000001"}"#);
        w.feed(r#"{"type":"text","text":"hello\u0000"}"#);
        w.feed(r#"{"type":"done"}"#);
        assert!(w.validate().is_err());
        assert!(w.text.is_empty());
    }
}
