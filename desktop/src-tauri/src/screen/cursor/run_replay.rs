//! Action replay and "Show me how" for any run (master plan WS-3, NEB_AGENT_UI §6).
//!
//! - **Replay:** a run's step log (`action_log::Run`) becomes a 6–12 s animation of neb's cursor
//!   going from step to step on a still of the screen, with a caption per step
//!   ("1 · clicked Export"). It can be scrubbed (`frame_at`) and sped up.
//! - **Show me how:** the same steps become a SHOW ME lesson the student does themselves; how
//!   much help shows fades over repeats (`lesson::level_for`).
//!
//! Pure. Only what the log keeps is used: kinds, redacted names and positions, never text.

use crate::screen::action_log::{Kind, Outcome, Run, Step};

pub const MIN_MS: f64 = 6000.0;
pub const MAX_MS: f64 = 12000.0;
const PER_STEP_MS: f64 = 1500.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Beat {
    /// "1 · clicked Export".
    pub caption: String,
    pub at: Option<(i32, i32)>,
    /// When this beat starts and ends, in ms from the start of the replay (at 1×).
    pub from_ms: f64,
    pub to_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Replay {
    pub beats: Vec<Beat>,
    pub total_ms: f64,
}

/// The past-tense verb a caption uses.
fn verb(step: &Step) -> &'static str {
    match step.kind {
        Kind::Click => "clicked",
        Kind::Scroll => "scrolled",
        Kind::Type => "typed",
        Kind::Key => "pressed",
        Kind::Open => "opened",
        Kind::Point => "showed",
        Kind::Wait => "waited",
        Kind::Chore => "did",
        Kind::Confirm => "you confirmed",
        Kind::HandBack => "you took over",
    }
}

/// The steps worth replaying: what was done (not waits, not refused or failed tries).
fn shown(run: &Run) -> impl Iterator<Item = &Step> {
    run.steps
        .iter()
        .filter(|s| s.outcome == Outcome::Done && s.kind != Kind::Wait)
}

/// A run's replay: one beat per step, 6–12 s in all.
pub fn replay(run: &Run) -> Replay {
    let steps: Vec<&Step> = shown(run).collect();
    if steps.is_empty() {
        return Replay {
            beats: Vec::new(),
            total_ms: 0.0,
        };
    }
    let total = (steps.len() as f64 * PER_STEP_MS).clamp(MIN_MS, MAX_MS);
    let each = total / steps.len() as f64;
    let beats = steps
        .iter()
        .enumerate()
        .map(|(i, step)| {
            let what = if step.label.is_empty() {
                verb(step).to_owned()
            } else {
                format!("{} {}", verb(step), step.label)
            };
            Beat {
                caption: format!("{} · {what}", i + 1),
                at: step.at,
                from_ms: i as f64 * each,
                to_ms: (i + 1) as f64 * each,
            }
        })
        .collect();
    Replay {
        beats,
        total_ms: total,
    }
}

impl Replay {
    /// The beat showing at `ms` played at `speed` (1, 1.5, 2…), for scrubbing. The last beat
    /// stays once it's over.
    pub fn frame_at(&self, ms: f64, speed: f64) -> Option<&Beat> {
        let t = ms.max(0.0) * speed.clamp(0.25, 4.0);
        self.beats
            .iter()
            .find(|b| t >= b.from_ms && t < b.to_ms)
            .or_else(|| self.beats.last().filter(|_| t >= self.total_ms))
    }

    /// How long it lasts at `speed`.
    pub fn length_at(&self, speed: f64) -> f64 {
        self.total_ms / speed.clamp(0.25, 4.0)
    }
}

/// "Show me how": the controls the student presses themselves, in order (clicks, keys and opens
/// with a name; typing is theirs to do).
pub fn lesson_steps(run: &Run) -> Vec<String> {
    shown(run)
        .filter(|s| matches!(s.kind, Kind::Click | Kind::Key | Kind::Open) && !s.label.is_empty())
        .map(|s| s.label.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::action_log::{ActionLog, Source};

    fn step(kind: Kind, label: &str, outcome: Outcome) -> Step {
        Step {
            kind,
            label: label.into(),
            at: Some((100, 100)),
            announced: true,
            outcome,
            at_ms: 0,
            undoable: false,
        }
    }

    fn run(steps: Vec<Step>) -> Run {
        let mut log = ActionLog::new();
        let id = log.begin(Source::CoPilot, "export as pdf");
        for s in steps {
            log.step(id, s);
        }
        log.run(id).unwrap().clone()
    }

    #[test]
    fn a_replay_lasts_6_to_12_seconds_with_a_caption_per_step() {
        let short = replay(&run(vec![step(Kind::Click, "File", Outcome::Done)]));
        assert_eq!(short.total_ms, MIN_MS);
        assert_eq!(short.beats[0].caption, "1 · clicked File");
        let long = replay(&run((0..20)
            .map(|i| step(Kind::Click, &format!("b{i}"), Outcome::Done))
            .collect()));
        assert_eq!(long.total_ms, MAX_MS);
        assert_eq!(long.beats.len(), 20);
    }

    #[test]
    fn leaves_out_waits_and_what_didnt_happen() {
        let r = replay(&run(vec![
            step(Kind::Open, "app", Outcome::Done),
            step(Kind::Wait, "", Outcome::Done),
            step(Kind::Click, "Send", Outcome::Refused),
            step(Kind::Type, "", Outcome::Done),
        ]));
        let captions: Vec<&str> = r.beats.iter().map(|b| b.caption.as_str()).collect();
        assert_eq!(captions, ["1 · opened app", "2 · typed"]);
    }

    #[test]
    fn scrubs_and_speeds_up() {
        let r = replay(&run(vec![
            step(Kind::Click, "File", Outcome::Done),
            step(Kind::Click, "Export", Outcome::Done),
        ]));
        assert_eq!(r.frame_at(0.0, 1.0).unwrap().caption, "1 · clicked File");
        assert_eq!(
            r.frame_at(3500.0, 1.0).unwrap().caption,
            "2 · clicked Export"
        );
        assert_eq!(
            r.frame_at(1750.0, 2.0).unwrap().caption,
            "2 · clicked Export"
        );
        assert_eq!(
            r.frame_at(99_000.0, 1.0).unwrap().caption,
            "2 · clicked Export"
        );
        assert_eq!(r.length_at(2.0), 3000.0);
    }

    #[test]
    fn show_me_how_lists_what_to_press() {
        let steps = lesson_steps(&run(vec![
            step(Kind::Click, "File", Outcome::Done),
            step(Kind::Type, "", Outcome::Done),
            step(Kind::Click, "Export", Outcome::Done),
            step(Kind::Click, "Delete", Outcome::Refused),
        ]));
        assert_eq!(steps, ["File", "Export"]);
    }

    #[test]
    fn an_empty_run_replays_nothing() {
        let r = replay(&run(vec![]));
        assert!(r.beats.is_empty());
        assert!(r.frame_at(0.0, 1.0).is_none());
    }
}
