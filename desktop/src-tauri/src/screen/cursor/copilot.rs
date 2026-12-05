//! The four autonomy levels (master plan WS-3) and Co-pilot, level 2: neb does a task **one
//! step at a time**, asking "next?" before each step, and checks each step worked.
//!
//! | Level | What neb does |
//! | --- | --- |
//! | 1 · Show me | draws the path; the student clicks (SHOW ME, `lesson.rs`) |
//! | 2 · Co-pilot | moves its cursor and acts one step at a time, after "next?" (this file) |
//! | 3 · Do it | runs the whole task while the student watches (DO IT, Neb's hand) |
//! | 4 · Hand off to neb | a cloud computer (WS-7, not built: "being built") |
//!
//! Pure: the runtime (`screen_hand.rs`) asks `gate` before each action and `after_step` after it.
//! Every irreversible step needs a confirmation whatever the level (rule 2), and level 4 is
//! never offered until it ships (rule 6).

use super::path::normalise as fold_label;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    ShowMe,
    #[default]
    CoPilot,
    DoIt,
    Background,
}

impl Level {
    /// Levels that can be chosen today (Background is being built).
    pub const SHIPPED: [Level; 3] = [Level::ShowMe, Level::CoPilot, Level::DoIt];

    pub fn label(self) -> &'static str {
        match self {
            Self::ShowMe => "Show me",
            Self::CoPilot => "Step by step",
            Self::DoIt => "Do it",
            Self::Background => "In background (being built)",
        }
    }

    /// A level as asked for: `Background` isn't shipped, so it's Do it.
    pub fn usable(self) -> Self {
        if self == Self::Background {
            Self::DoIt
        } else {
            self
        }
    }

    /// "step by step", "co-pilot", "one step at a time", "just do it", "show me": a level said
    /// by voice, or None.
    pub fn from_words(said: &str) -> Option<Self> {
        let g = format!(" {} ", fold_words(said));
        let has = |w: &str| g.contains(w);
        if has(" step by step ")
            || has(" one step at a time ")
            || has(" co pilot ")
            || has(" copilot ")
        {
            Some(Self::CoPilot)
        } else if has(" just do it ") || has(" do it all ") || has(" all at once ") {
            Some(Self::DoIt)
        } else if has(" in the background ") || has(" hand it off to neb ") {
            Some(Self::Background)
        } else if has(" just show me ") || has(" show me how ") {
            Some(Self::ShowMe)
        } else {
            None
        }
    }
}

fn fold_words(said: &str) -> String {
    said.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// What happens before a step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gate {
    /// Go ahead (Do it, or a step that changes nothing).
    Go,
    /// Ask "next?" first, showing this line ("Next: click Export").
    AskNext(String),
    /// Ask for a confirmation of something irreversible, with this line.
    Confirm(String),
}

/// The kinds of steps the gate knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepKind {
    Click,
    Type,
    Key,
    Scroll,
    Open,
    Point,
    Wait,
}

/// Before a step: go, ask "next?", or confirm. `irreversible` is the runtime's own check
/// (`risky_label`, Enter after typing).
pub fn gate(level: Level, kind: StepKind, label: &str, irreversible: bool) -> Gate {
    let line = next_line(kind, label);
    if irreversible {
        return Gate::Confirm(line);
    }
    match (level.usable(), kind) {
        (_, StepKind::Point | StepKind::Wait) => Gate::Go,
        (Level::CoPilot, _) => Gate::AskNext(line),
        _ => Gate::Go,
    }
}

/// "Next: click Export" (≤ 60 characters).
pub fn next_line(kind: StepKind, label: &str) -> String {
    let what = match kind {
        StepKind::Click => format!("click {label}"),
        StepKind::Type => "type into the box".to_owned(),
        StepKind::Key => format!("press {label}"),
        StepKind::Scroll => "scroll".to_owned(),
        StepKind::Open => format!("open {label}"),
        StepKind::Point => format!("show you {label}"),
        StepKind::Wait => "wait for the screen".to_owned(),
    };
    let line = format!("Next: {what}");
    if line.chars().count() <= 60 {
        line
    } else {
        let mut clipped: String = line.chars().take(59).collect();
        clipped.push('…');
        clipped
    }
}

/// What neb expects to see after a step (checked on the next look).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expect {
    /// Anything visibly changed (the default).
    Changed,
    /// A control with this name appears (a menu item, a dialog's button).
    Appears(String),
    /// The window's title changes to contain this.
    TitleHas(String),
}

/// What was seen after a step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observed {
    pub changed: bool,
    pub names: Vec<String>,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The step worked: on to the next.
    Next,
    /// It didn't: try the same step once more.
    Retry,
    /// It didn't, twice: stop and ask the student (offer Show me instead, S18).
    AskUser,
}

/// After a step: verify, retry once, then ask.
pub fn after_step(expect: &Expect, seen: &Observed, retried: bool) -> Verdict {
    let ok = match expect {
        Expect::Changed => seen.changed,
        Expect::Appears(name) => {
            let want = fold_label(name);
            seen.names.iter().any(|n| fold_label(n) == want)
        }
        Expect::TitleHas(part) => seen.title.to_lowercase().contains(&part.to_lowercase()),
    };
    match (ok, retried) {
        (true, _) => Verdict::Next,
        (false, false) => Verdict::Retry,
        (false, true) => Verdict::AskUser,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn co_pilot_asks_before_every_step_that_acts() {
        assert_eq!(
            gate(Level::CoPilot, StepKind::Click, "Export", false),
            Gate::AskNext("Next: click Export".into())
        );
        assert_eq!(gate(Level::CoPilot, StepKind::Wait, "", false), Gate::Go);
        assert_eq!(
            gate(Level::DoIt, StepKind::Click, "Export", false),
            Gate::Go
        );
    }

    #[test]
    fn irreversible_steps_are_confirmed_at_every_level() {
        for level in [
            Level::ShowMe,
            Level::CoPilot,
            Level::DoIt,
            Level::Background,
        ] {
            assert!(matches!(
                gate(level, StepKind::Click, "Send", true),
                Gate::Confirm(_)
            ));
        }
    }

    #[test]
    fn background_isnt_offered_until_it_ships() {
        assert!(!Level::SHIPPED.contains(&Level::Background));
        assert_eq!(Level::Background.usable(), Level::DoIt);
        assert!(Level::Background.label().contains("being built"));
    }

    #[test]
    fn levels_by_voice() {
        assert_eq!(
            Level::from_words("do it step by step"),
            Some(Level::CoPilot)
        );
        assert_eq!(Level::from_words("Co-pilot please"), Some(Level::CoPilot));
        assert_eq!(Level::from_words("just do it"), Some(Level::DoIt));
        assert_eq!(Level::from_words("just show me"), Some(Level::ShowMe));
        assert_eq!(Level::from_words("rename these files"), None);
    }

    #[test]
    fn verify_retry_once_then_ask() {
        let seen = |changed| Observed {
            changed,
            names: vec!["Save as PDF".into()],
            title: "Report - Excel".into(),
        };
        assert_eq!(
            after_step(&Expect::Changed, &seen(true), false),
            Verdict::Next
        );
        assert_eq!(
            after_step(&Expect::Changed, &seen(false), false),
            Verdict::Retry
        );
        assert_eq!(
            after_step(&Expect::Changed, &seen(false), true),
            Verdict::AskUser
        );
        assert_eq!(
            after_step(&Expect::Appears("save as pdf".into()), &seen(false), false),
            Verdict::Next
        );
        assert_eq!(
            after_step(&Expect::TitleHas("report".into()), &seen(false), true),
            Verdict::Next
        );
    }

    #[test]
    fn the_next_line_is_short() {
        let long = "a".repeat(200);
        assert_eq!(next_line(StepKind::Click, &long).chars().count(), 60);
        assert_eq!(
            next_line(StepKind::Type, "secret"),
            "Next: type into the box"
        );
    }
}
