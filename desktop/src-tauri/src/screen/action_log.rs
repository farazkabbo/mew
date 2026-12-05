//! What neb did (master plan WS-1, NEB_AGENT_UI §6 and §8): a step log for every action neb
//! takes on the computer (Neb's hand, DO IT, typing), so every run can be replayed and checked.
//!
//! - **On this computer, in memory only.** It's never written to disk or sent anywhere, and it's
//!   gone when neb quits. `neb.log` gets only `log_line`: the kind of step and how it ended,
//!   never a target's name or anything typed (rule 5).
//! - **Every step that acts is announced first** (`Step::announced`): the zero-surprise check
//!   (NEB_AGENT_UI §14) is `Run::unannounced`, which must be empty.
//! - Names are clipped and passed through `redact_label` before they're kept, so a log shown in
//!   the Hub can't hold an email address, a card number or a long token read off the screen.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard};

/// The one log on this computer, shared by Neb's hand, DO IT and Co-pilot.
static GLOBAL: Mutex<ActionLog> = Mutex::new(ActionLog::new());

pub fn global() -> MutexGuard<'static, ActionLog> {
    GLOBAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Records a whole one-step run (a DO IT chore): begun, its step, ended. Its id.
pub fn one_step(source: Source, goal: &str, step: Step) -> u64 {
    let mut log = global();
    let id = log.begin(source, goal);
    let outcome = step.outcome;
    let line = log_line(source, &step);
    log.step(id, step);
    log.end(id, outcome);
    drop(log);
    eprintln!("{line}");
    id
}

/// Runs kept (the newest first are shown in the Hub's "What neb did").
pub const RUNS_KEPT: usize = 20;
/// Steps kept per run.
pub const STEPS_KEPT: usize = 100;
const LABEL_CHARS: usize = 60;

/// Who started the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Hand,
    DoIt,
    Typing,
    CoPilot,
    Routine,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Self::Hand => "hand",
            Self::DoIt => "do_it",
            Self::Typing => "typing",
            Self::CoPilot => "co_pilot",
            Self::Routine => "routine",
        }
    }
}

/// What a step did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Click,
    Scroll,
    Type,
    Key,
    Open,
    Point,
    Wait,
    Chore,
    Confirm,
    HandBack,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Click => "click",
            Self::Scroll => "scroll",
            Self::Type => "type",
            Self::Key => "key",
            Self::Open => "open",
            Self::Point => "point",
            Self::Wait => "wait",
            Self::Chore => "chore",
            Self::Confirm => "confirm",
            Self::HandBack => "hand_back",
        }
    }

    /// Whether this step changes something on the computer (it must be announced first).
    pub fn acts(self) -> bool {
        matches!(
            self,
            Self::Click | Self::Scroll | Self::Type | Self::Key | Self::Open | Self::Chore
        )
    }
}

/// How a step ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Done,
    Refused,
    Cancelled,
    Failed,
    Stopped,
}

impl Outcome {
    pub fn name(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Refused => "refused",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
            Self::Stopped => "stopped",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub kind: Kind,
    /// The target's name, clipped and redacted ("Export", "Downloads").
    pub label: String,
    /// Where, in screen pixels, when it had a place (for the replay).
    pub at: Option<(i32, i32)>,
    /// The target pulse and its label tag were shown before it acted.
    pub announced: bool,
    pub outcome: Outcome,
    /// Milliseconds since the run began.
    pub at_ms: u64,
    /// Whether it can be undone (a rename, a theme switch).
    pub undoable: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub id: u64,
    pub source: Source,
    /// The goal in a few words, redacted ("rename photos by date").
    pub goal: String,
    pub steps: Vec<Step>,
    pub ended: Option<Outcome>,
}

impl Run {
    /// Steps that acted without being announced first. Must always be empty.
    pub fn unannounced(&self) -> Vec<&Step> {
        self.steps
            .iter()
            .filter(|step| step.kind.acts() && step.outcome == Outcome::Done && !step.announced)
            .collect()
    }
}

/// The log: the last `RUNS_KEPT` runs.
#[derive(Debug, Default)]
pub struct ActionLog {
    runs: VecDeque<Run>,
    next_id: u64,
}

impl ActionLog {
    pub const fn new() -> Self {
        Self {
            runs: VecDeque::new(),
            next_id: 1,
        }
    }

    /// A new run; its id.
    pub fn begin(&mut self, source: Source, goal: &str) -> u64 {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        if self.runs.len() == RUNS_KEPT {
            self.runs.pop_front();
        }
        self.runs.push_back(Run {
            id,
            source,
            goal: redact_label(goal, 80),
            steps: Vec::new(),
            ended: None,
        });
        id
    }

    /// Adds a step to run `id` (ignored when the run is gone or full).
    pub fn step(&mut self, id: u64, mut step: Step) {
        if let Some(run) = self.runs.iter_mut().find(|run| run.id == id) {
            if run.steps.len() < STEPS_KEPT && run.ended.is_none() {
                step.label = redact_label(&step.label, LABEL_CHARS);
                run.steps.push(step);
            }
        }
    }

    pub fn end(&mut self, id: u64, outcome: Outcome) {
        if let Some(run) = self.runs.iter_mut().find(|run| run.id == id) {
            if run.ended.is_none() {
                run.ended = Some(outcome);
            }
        }
    }

    pub fn run(&self, id: u64) -> Option<&Run> {
        self.runs.iter().find(|run| run.id == id)
    }

    /// Newest first.
    pub fn recent(&self) -> impl Iterator<Item = &Run> {
        self.runs.iter().rev()
    }

    pub fn clear(&mut self) {
        self.runs.clear();
    }
}

/// The line `neb.log` gets for a step: kinds and outcomes only, never a name or text.
pub fn log_line(source: Source, step: &Step) -> String {
    format!(
        "[action] {} {} {}{}",
        source.name(),
        step.kind.name(),
        step.outcome.name(),
        if step.announced { "" } else { " unannounced" }
    )
}

/// A name read off the screen, safe to keep in the log: emails, long digit runs (cards, phone
/// numbers, codes) and long token-like words are replaced, and it's clipped to `chars`.
pub fn redact_label(label: &str, chars: usize) -> String {
    let words: Vec<String> = label
        .split_whitespace()
        .map(|word| {
            let digits = word.chars().filter(char::is_ascii_digit).count();
            let tokenish = word.len() >= 24
                && word.chars().all(|c| {
                    c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | '+' | '=')
                });
            if word.contains('@') && word.contains('.') {
                "[email]".to_owned()
            } else if digits >= 6 {
                "[number]".to_owned()
            } else if tokenish {
                "[hidden]".to_owned()
            } else {
                word.to_owned()
            }
        })
        .collect();
    let line = words.join(" ");
    if line.chars().count() <= chars {
        line
    } else {
        let mut clipped: String = line.chars().take(chars.saturating_sub(1)).collect();
        clipped.push('…');
        clipped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(kind: Kind, label: &str, announced: bool) -> Step {
        Step {
            kind,
            label: label.to_owned(),
            at: Some((10, 20)),
            announced,
            outcome: Outcome::Done,
            at_ms: 0,
            undoable: false,
        }
    }

    #[test]
    fn a_run_keeps_its_steps_in_order() {
        let mut log = ActionLog::new();
        let id = log.begin(Source::Hand, "open the Insert tab");
        log.step(id, step(Kind::Click, "Insert", true));
        log.step(id, step(Kind::Click, "Table", true));
        log.end(id, Outcome::Done);
        let run = log.run(id).unwrap();
        assert_eq!(run.steps.len(), 2);
        assert_eq!(run.steps[1].label, "Table");
        assert_eq!(run.ended, Some(Outcome::Done));
        assert!(run.unannounced().is_empty());
    }

    #[test]
    fn an_unannounced_action_is_caught() {
        let mut log = ActionLog::new();
        let id = log.begin(Source::DoIt, "x");
        log.step(id, step(Kind::Point, "Export", false)); // pointing doesn't act
        log.step(id, step(Kind::Click, "Export", false));
        assert_eq!(log.run(id).unwrap().unannounced().len(), 1);
    }

    #[test]
    fn nothing_is_added_after_the_run_ends() {
        let mut log = ActionLog::new();
        let id = log.begin(Source::Hand, "x");
        log.end(id, Outcome::Stopped);
        log.step(id, step(Kind::Click, "Late", true));
        log.end(id, Outcome::Done);
        let run = log.run(id).unwrap();
        assert!(run.steps.is_empty());
        assert_eq!(run.ended, Some(Outcome::Stopped));
    }

    #[test]
    fn it_keeps_only_the_newest_runs() {
        let mut log = ActionLog::new();
        for i in 0..(RUNS_KEPT + 5) {
            log.begin(Source::Hand, &format!("run {i}"));
        }
        assert_eq!(log.recent().count(), RUNS_KEPT);
        assert_eq!(
            log.recent().next().unwrap().goal,
            format!("run {}", RUNS_KEPT + 4)
        );
    }

    #[test]
    fn labels_never_keep_private_things() {
        assert_eq!(
            redact_label("Email ada@example.com now", 60),
            "Email [email] now"
        );
        assert_eq!(redact_label("Card 4111111111111111", 60), "Card [number]");
        assert_eq!(
            redact_label("token ghp_abcdefghijklmnopqrstuvwxyz0123", 60),
            "token [hidden]"
        );
        assert_eq!(redact_label("Export to PDF", 60), "Export to PDF");
        assert_eq!(redact_label("a very long name indeed", 8), "a very …");
    }

    #[test]
    fn the_log_line_never_holds_a_name() {
        let line = log_line(
            Source::Hand,
            &step(Kind::Click, "Send to ada@example.com", true),
        );
        assert_eq!(line, "[action] hand click done");
        assert!(!line.contains("ada"));
    }
}
