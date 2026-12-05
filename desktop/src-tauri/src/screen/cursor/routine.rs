//! Teach once (routines, master plan WS-3): the student does a task while neb watches ("remember
//! this as weekly report"); neb keeps it as **semantic steps** (control type, name, AutomationId,
//! the app), never as screen positions, so "do weekly report" still works after a DPI change, on
//! another monitor or with the window moved. Each step is found again with SHOW ME's
//! self-healing lookup (`path::resolve`: AutomationId, then name and type, then a close name);
//! a step that can't be found makes neb stop and ask, never guess.
//!
//! - **Nothing typed is kept.** A typing step is a named slot ("the date"): neb asks for the
//!   text each run, or the student types it themselves. Passwords are never recorded (a click
//!   into a password field ends the recording).
//! - Steps that send, delete, buy… (`risky`) are marked, and confirmed every run (rule 2).
//! - Kept on this computer only (`routines.json`), like SHOW ME's paths.

use serde::{Deserialize, Serialize};

use super::path::{normalise, resolve, Anchor};
use super::target::{Target, TargetSet};

/// At most this many steps in one routine, and routines kept.
pub const MAX_STEPS: usize = 40;
pub const MAX_ROUTINES: usize = 50;
const NAME_CHARS: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase", tag = "type")]
pub enum RoutineAction {
    Click,
    DoubleClick,
    /// The student types here; `slot` names what ("the date"). The text is never kept.
    TypeSlot {
        slot: String,
    },
    /// One of Neb's hand's plain keys, by name ("enter", "tab").
    Key {
        key: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RoutineStep {
    pub anchor: Anchor,
    pub action: RoutineAction,
    /// Sends, deletes, buys… : confirmed on every run.
    #[serde(default)]
    pub risky: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Routine {
    pub name: String,
    pub steps: Vec<RoutineStep>,
    #[serde(default)]
    pub runs: u32,
}

/// What a click seen while watching was on.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub target: Target,
    pub process: String,
    pub double: bool,
    /// The click was into a password field: the recording ends there.
    pub password: bool,
}

/// Recording a routine ("Watch me do it").
#[derive(Debug, Default)]
pub struct Recorder {
    steps: Vec<RoutineStep>,
    /// A password field was clicked: nothing after it is kept.
    stopped: bool,
}

impl Recorder {
    pub fn new() -> Self {
        Self::default()
    }

    /// A click the student made. Repeated clicks on the same control collapse into one.
    pub fn click(&mut self, seen: &Seen, risky: bool) {
        if self.stopped || self.steps.len() >= MAX_STEPS {
            return;
        }
        if seen.password {
            self.stopped = true;
            return;
        }
        let anchor = Anchor {
            control_type: seen.target.control_type.clone(),
            name: seen.target.name.clone(),
            automation_id: seen.target.automation_id.clone(),
            process: seen.process.clone(),
        };
        let action = if seen.double {
            RoutineAction::DoubleClick
        } else {
            RoutineAction::Click
        };
        if let Some(last) = self.steps.last() {
            if last.anchor == anchor && last.action == action {
                return;
            }
        }
        self.steps.push(RoutineStep {
            anchor,
            action,
            risky,
        });
    }

    /// The student typed into the control they last clicked: a slot, never the text.
    pub fn typed(&mut self, slot: &str) {
        if self.stopped || self.steps.len() >= MAX_STEPS {
            return;
        }
        let slot = clip(slot.trim(), NAME_CHARS);
        let slot = if slot.is_empty() {
            "text".to_owned()
        } else {
            slot
        };
        if matches!(
            self.steps.last(),
            Some(RoutineStep {
                action: RoutineAction::TypeSlot { .. },
                ..
            })
        ) {
            return;
        }
        if let Some(anchor) = self.steps.last().map(|s| s.anchor.clone()) {
            self.steps.push(RoutineStep {
                anchor,
                action: RoutineAction::TypeSlot { slot },
                risky: false,
            });
        }
    }

    /// "Done": the routine, if it has steps.
    pub fn finish(self, name: &str) -> Option<Routine> {
        let name = clip(name.trim(), NAME_CHARS);
        (!self.steps.is_empty() && !name.is_empty()).then_some(Routine {
            name,
            steps: self.steps,
            runs: 0,
        })
    }
}

/// Where a step is now.
#[derive(Debug, Clone, PartialEq)]
pub enum Found<'a> {
    Here(&'a Target),
    /// Another app is in front: open or switch to it first.
    OtherApp(String),
    /// Not on screen: neb stops and asks ("I can't find Export. Show me where it is?").
    Missing,
}

/// Finds a routine's step on the screen as it is now (self-healing: no positions).
pub fn find<'a>(step: &RoutineStep, set: &'a TargetSet) -> Found<'a> {
    if !step.anchor.process.is_empty()
        && !set.process.is_empty()
        && step.anchor.process != set.process
    {
        return Found::OtherApp(step.anchor.process.clone());
    }
    resolve(&step.anchor, set).map_or(Found::Missing, Found::Here)
}

/// "do weekly report", "run weekly report", "weekly report": the routine named, if any.
pub fn named<'a>(said: &str, routines: &'a [Routine]) -> Option<&'a Routine> {
    let said = normalise(said);
    let said = ["do ", "run ", "start ", "play "]
        .iter()
        .find_map(|verb| said.strip_prefix(verb))
        .unwrap_or(&said)
        .trim_start_matches("my ")
        .trim_start_matches("the ")
        .to_owned();
    routines.iter().find(|r| normalise(&r.name) == said)
}

/// Adds or replaces a routine by name, keeping at most `MAX_ROUTINES`.
pub fn save(routines: &mut Vec<Routine>, routine: Routine) {
    let key = normalise(&routine.name);
    routines.retain(|r| normalise(&r.name) != key);
    routines.push(routine);
    while routines.len() > MAX_ROUTINES {
        routines.remove(0);
    }
}

fn clip(text: &str, chars: usize) -> String {
    text.chars().take(chars).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::cursor::target::Source;
    use crate::screen::frame::ScreenRect;

    fn target(id: u32, name: &str, kind: &str, aid: &str, left: i32) -> Target {
        Target {
            id,
            name: name.into(),
            control_type: kind.into(),
            automation_id: aid.into(),
            rect: ScreenRect {
                left,
                top: 10,
                right: left + 80,
                bottom: 40,
            },
            source: Source::Uia,
        }
    }

    fn seen(t: Target) -> Seen {
        Seen {
            target: t,
            process: "excel.exe".into(),
            double: false,
            password: false,
        }
    }

    fn set(targets: Vec<Target>) -> TargetSet {
        TargetSet {
            window: 1,
            process: "excel.exe".into(),
            class: "XLMAIN".into(),
            title: "Report - Excel".into(),
            targets,
        }
    }

    fn recorded() -> Routine {
        let mut r = Recorder::new();
        r.click(&seen(target(1, "File", "TabItem", "FileTab", 0)), false);
        r.click(&seen(target(1, "File", "TabItem", "FileTab", 0)), false); // a double tap
        r.click(&seen(target(2, "Export", "ListItem", "", 100)), false);
        r.typed("the file name");
        r.typed("again"); // one slot per field
        r.click(
            &seen(target(3, "Publish", "Button", "PublishBtn", 300)),
            true,
        );
        r.finish("Weekly report").unwrap()
    }

    #[test]
    fn records_semantic_steps_and_never_the_text() {
        let routine = recorded();
        assert_eq!(routine.steps.len(), 4);
        assert_eq!(routine.steps[0].anchor.automation_id, "FileTab");
        assert_eq!(
            routine.steps[2].action,
            RoutineAction::TypeSlot {
                slot: "the file name".into()
            }
        );
        assert!(routine.steps[3].risky);
        let json = serde_json::to_string(&routine).unwrap();
        assert!(
            !json.contains("left") && !json.contains("rect"),
            "no positions: {json}"
        );
    }

    #[test]
    fn survives_a_dpi_change_and_a_moved_window() {
        let routine = recorded();
        // Everything moved and grew (150 % DPI, window dragged to another monitor).
        let now = set(vec![
            target(9, "File", "TabItem", "FileTab", 2400),
            target(8, "Export", "ListItem", "", 2700),
            target(7, "Publish", "Button", "PublishBtn", 3100),
        ]);
        for (i, step) in routine.steps.iter().enumerate() {
            assert!(matches!(find(step, &now), Found::Here(_)), "step {i}");
        }
        match find(&routine.steps[1], &now) {
            Found::Here(t) => assert_eq!(t.rect.left, 2700),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn heals_a_renamed_control_by_its_automation_id_or_a_close_name() {
        let routine = recorded();
        let now = set(vec![
            target(1, "Archivo", "TabItem", "FileTab", 0), // another language: the id still matches
            target(2, "Export…", "ListItem", "", 100),     // punctuation added
        ]);
        assert!(matches!(find(&routine.steps[0], &now), Found::Here(_)));
        assert!(matches!(find(&routine.steps[1], &now), Found::Here(_)));
    }

    #[test]
    fn asks_when_a_step_is_missing_or_in_another_app() {
        let routine = recorded();
        assert_eq!(find(&routine.steps[1], &set(vec![])), Found::Missing);
        let mut other = set(vec![]);
        other.process = "chrome.exe".into();
        assert_eq!(
            find(&routine.steps[0], &other),
            Found::OtherApp("excel.exe".into())
        );
    }

    #[test]
    fn a_password_field_ends_the_recording() {
        let mut r = Recorder::new();
        r.click(&seen(target(1, "Sign in", "Button", "", 0)), true);
        let mut pw = seen(target(2, "Password", "Edit", "pw", 0));
        pw.password = true;
        r.click(&pw, false);
        r.typed("password");
        r.click(&seen(target(3, "Next", "Button", "", 0)), false);
        let routine = r.finish("login").unwrap();
        assert_eq!(routine.steps.len(), 1);
    }

    #[test]
    fn finds_a_routine_by_what_was_said() {
        let routines = vec![recorded()];
        assert!(named("do weekly report", &routines).is_some());
        assert!(named("Run my Weekly Report", &routines).is_some());
        assert!(named("weekly report", &routines).is_some());
        assert!(named("do the monthly report", &routines).is_none());
    }

    #[test]
    fn saving_replaces_by_name_and_keeps_a_cap() {
        let mut all = Vec::new();
        for i in 0..(MAX_ROUTINES + 3) {
            let mut r = recorded();
            r.name = format!("r{i}");
            save(&mut all, r);
        }
        assert_eq!(all.len(), MAX_ROUTINES);
        let mut again = recorded();
        again.name = "R52".into();
        save(&mut all, again);
        assert_eq!(
            all.iter().filter(|r| normalise(&r.name) == "r52").count(),
            1
        );
    }
}
