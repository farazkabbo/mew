//! Native Hand lifecycle, visible step confirmation and privacy-safe action recording.
use super::*;

pub(super) fn mouse_position() -> Option<(i32, i32)> {
    let p = crate::screen::mac::input::cursor()?;
    Some((p.x.round() as i32, p.y.round() as i32))
}
pub(super) fn watch_for_stop(app: &AppHandle, t: Ticket) {
    let handle = app.clone();
    let _ = std::thread::Builder::new()
        .name("neb-mac-hand-stop".into())
        .spawn(move || loop {
            std::thread::park_timeout(Duration::from_millis(crate::screen::stop::WATCH_EVERY_MS));
            let running = handle.try_state::<Hand>().is_some_and(|h| {
                let state = h.0.lock().unwrap_or_else(|p| p.into_inner());
                state.running && state.epoch == t.epoch
            });
            if !running {
                return;
            }
            if !local_current(&handle, t) {
                // A completed worker can hand ownership to a new run between these checks.
                // The old watcher must never cancel that replacement run.
                let stopped = handle.try_state::<Hand>().is_some_and(|h| {
                    let mut state = h.0.lock().unwrap_or_else(|p| p.into_inner());
                    if !state.running || state.epoch != t.epoch {
                        return false;
                    }
                    action_log::global().end(state.log, Outcome::Stopped);
                    state.epoch = state.epoch.wrapping_add(1);
                    state.account = None;
                    true
                });
                if stopped {
                    page::dispatch(
                        &handle,
                        page::SAY,
                        json!({"text":"Stopped. You've got it."}),
                    );
                }
                return;
            }
        });
}
/// Typing and ordinary keys leave the physical pointer watch live throughout policy checks.
pub(super) fn borrows_pointer(action: &actions::Action) -> bool {
    matches!(
        action,
        actions::Action::Move(_)
            | actions::Action::Click { .. }
            | actions::Action::Scroll { .. }
            | actions::Action::Key(actions::PlainKey::Escape)
    )
}
pub(super) fn borrowing<T>(app: &AppHandle, t: Ticket, f: impl FnOnce() -> T) -> Result<T, String> {
    if !current(app, t) {
        return Err("Stopped.".into());
    }
    let h = app
        .try_state::<Hand>()
        .ok_or("Native Hand isn't initialized.")?;
    {
        let mut state = h.0.lock().unwrap_or_else(|p| p.into_inner());
        if state.epoch != t.epoch || !state.motion.current(escaped(), mouse_position()) {
            return Err("Stopped.".into());
        }
        state.motion.borrow();
    }
    let result = f();
    let mut state = h.0.lock().unwrap_or_else(|p| p.into_inner());
    if state.epoch == t.epoch {
        state.motion.give_back(mouse_position());
    }
    Ok(result)
}
pub(super) fn record(app: &AppHandle, t: Ticket, kind: LogKind, label: &str, outcome: Outcome) {
    if let Some(h) = app.try_state::<Hand>() {
        let state = h.0.lock().unwrap_or_else(|p| p.into_inner());
        if state.epoch != t.epoch {
            return;
        }
        let step = Step {
            kind,
            label: label.into(),
            at: None,
            announced: true,
            outcome,
            at_ms: state
                .started
                .map_or(0, |at| at.elapsed().as_millis() as u64),
            undoable: false,
        };
        eprintln!("{}", action_log::log_line(Source::Hand, &step));
        action_log::global().step(state.log, step);
    }
}
pub(super) fn step_policy(action: &Action) -> (StepKind, LogKind, String) {
    match action {
        Action::Click { label, .. } => (StepKind::Click, LogKind::Click, label.clone()),
        Action::Scroll { .. } => (StepKind::Scroll, LogKind::Scroll, String::new()),
        Action::Type { .. } | Action::Write { .. } => {
            (StepKind::Type, LogKind::Type, String::new())
        }
        Action::Key { key } => (StepKind::Key, LogKind::Key, key.name().into()),
        Action::Open { target, .. } => (StepKind::Open, LogKind::Open, target.clone()),
        Action::Point { label, .. } => (StepKind::Point, LogKind::Point, label.clone()),
        _ => (StepKind::Wait, LogKind::Wait, String::new()),
    }
}
pub(super) fn approve_step(
    app: &AppHandle,
    t: Ticket,
    frame: &NativeFrame,
    action: &Action,
    just_typed: bool,
    intent: Option<(Mode, &str)>,
) -> Result<Option<crate::screen::mac::app_commands::Permit>, String> {
    let (kind, _, label) = step_policy(action);
    let irreversible =
        matches!(action, Action::Key { key } if hand::enter_needs_confirming(*key, just_typed));
    let level = if runtime::of(app)?.snapshot().0.cursor.step_by_step {
        Level::CoPilot
    } else {
        Level::DoIt
    };
    let command_action = match action {
        Action::Key { key: k } => key(*k).ok(),
        Action::Click {
            point: p,
            button: hand::Button::Right,
            double: false,
            ..
        } => Some(actions::Action::Click {
            point: point(frame, *p),
            button: actions::Button::Secondary,
            click_count: 1,
        }),
        _ => None,
    }
    .filter(|value| {
        crate::screen::mac::app_commands::requested(&frame.target.process.bundle_id, value)
            .is_some()
    });
    let menu_command = command_action.as_ref().and_then(|value| {
        crate::screen::mac::app_commands::requested(&frame.target.process.bundle_id, value)
    });
    if menu_command.is_some_and(|command| {
        !intent.is_some_and(|(mode, goal)| command.explicitly_requested(goal, mode == Mode::Do))
    }) {
        return Err(
            "This command needs your explicit request in Do mode. Show mode cannot execute it."
                .into(),
        );
    }
    let source_lease = command_action
        .as_ref()
        .map(|action| arm_command(app, t, frame, action))
        .transpose()?;
    let (line, button, detail) = if let Some(command) = menu_command {
        (format!("{} in the focused app?",command.title()),command.title(),
         "Use this app's verified standard menu command once. Saving or opening app menus can run behavior configured in that app. Cancel leaves this step to you.")
    } else {
        match copilot::gate(level, kind, &label, irreversible) {
            Gate::Go => return Ok(None),
            Gate::AskNext(line) => (line, "Next", "Step by step: I do one step at a time."),
            Gate::Confirm(_) => (
                "Press Enter?".into(),
                "Press Enter",
                "This may send or submit what I just typed. Cancel if you're not sure.",
            ),
        }
    };
    let response = borrowing(app, t, || {
        crate::screen::mac::chores::native(
            &[
                "hand_confirm".into(),
                line,
                detail.into(),
                button.into(),
                frame.target.process.pid.to_string(),
                frame.target.process.bundle_id.clone(),
                f64::from_bits(frame.target.process.launch_time_bits).to_string(),
            ],
            &|| current(app, t),
            Duration::from_secs(125),
        )
    })??;
    let confirmed = serde_json::from_slice::<serde_json::Value>(&response)
        .ok()
        .and_then(|value| value.get("confirmed").and_then(|v| v.as_bool()))
        == Some(true);
    record(
        app,
        t,
        LogKind::Confirm,
        button,
        if confirmed {
            Outcome::Done
        } else {
            Outcome::Cancelled
        },
    );
    if !confirmed {
        return Err("Cancelled. You've got it from here.".into());
    }
    // Dialog consent is not capture or account authority: verify the restored original source.
    pause(app, t, Duration::from_millis(60))?;
    if !current(app, t) || !capture_session::is_current(app, frame) {
        return Err("The source or account changed during confirmation. Stopped.".into());
    }
    Ok(command_action.zip(source_lease).map(|(action, source)| {
        crate::screen::mac::app_commands::Permit::confirmed(bound(frame), action, source)
    }))
}

/// Revoke ordinary tickets before scheduling terminal UI. This completion-only token can hide
/// the old pointer and report an error, but cannot authorize input or show a pointer again.
pub(super) fn complete_run(
    app: &AppHandle,
    ticket: Ticket,
    result: Result<(), String>,
    success: Option<&'static str>,
) {
    let prepared =
        result.is_ok() && crate::ide_companion::has_pending(app, ticket.generation, ticket.account);
    let message = if current(app, ticket) {
        completion_notice(prepared, &result, success)
    } else {
        None
    };
    let Some(h) = app.try_state::<Hand>() else {
        return;
    };
    let completed_epoch = {
        let mut state = h.0.lock().unwrap_or_else(|p| p.into_inner());
        action_log::global().end(
            state.log,
            if result.is_ok() {
                Outcome::Done
            } else {
                Outcome::Stopped
            },
        );
        state.finish()
    };
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(h) = handle.try_state::<Hand>() else {
            return;
        };
        let state = h.0.lock().unwrap_or_else(|p| p.into_inner());
        if state.running || state.epoch != completed_epoch {
            return;
        }
        if let Some(window) = handle.get_webview_window(Surface::Hand.label()) {
            let _ = overlay::hide(&window);
        }
        // Automatic application can consume the edit before this queued ready notice runs.
        if prepared
            && !crate::ide_companion::has_pending(&handle, ticket.generation, ticket.account)
        {
            return;
        }
        // Separate, fresh account/config/page checks preserve intentional terminal speech.
        // Holding the run lock prevents a replacement run from starting during dispatch.
        if let Some(message) = message {
            if !settings_current(&handle, ticket) || account(&handle) != Some(ticket.account) {
                return;
            }
            if let (Some(window), Some(signin)) = (
                handle.get_webview_window(crate::MAIN),
                handle.try_state::<SignIn>(),
            ) {
                if page::require_app_page(&window, signin.app_url()).is_ok() {
                    page::dispatch(&handle, page::SAY, json!({"text": message}));
                }
            }
        }
    });
}

fn completion_notice(
    prepared: bool,
    result: &Result<(), String>,
    success: Option<&'static str>,
) -> Option<String> {
    match result {
        Err(error) => Some(error.clone()),
        Ok(()) if prepared => Some("Source edit prepared. Use Apply Neb's Prepared Edit or the NebApply mapping in your editor within two minutes. JetBrains and MacVim can apply it with automatic editing enabled. Escape cancels it.".into()),
        Ok(()) => success.map(str::to_owned),
    }
}
#[cfg(test)]
mod completion_tests {
    use super::*;
    #[test]
    fn prepared_notice_is_distinct_from_applied_and_errors_take_precedence() {
        let notice = completion_notice(true, &Ok(()), None).unwrap();
        assert!(notice.starts_with("Source edit prepared."));
        assert!(notice.contains("Apply Neb"));
        assert_eq!(completion_notice(false, &Ok(()), None), None);
        assert_eq!(
            completion_notice(false, &Ok(()), Some("Source edit applied.")),
            Some("Source edit applied.".into())
        );
        assert_eq!(
            completion_notice(true, &Err("Stopped".into()), Some("Source edit applied.")),
            Some("Stopped".into())
        );
    }
}
