//! The student's stop (master plan rule 1): Esc, **or moving their own mouse**, stops anything
//! neb is doing on the computer at once. Pure, so it's tested on any OS; the Windows side
//! (`screen_hand.rs`'s watcher, `win/typing.rs`) reads the cursor and Esc and asks this.
//!
//! Neb's own clicks are touch taps that leave the mouse where it is. When neb does have to borrow
//! the mouse (a right click, a scroll), it says so first (`MouseWatch::borrow`) and the watch
//! starts again from wherever the mouse was put back (`MouseWatch::give_back`), so neb never
//! stops itself.

/// How far the mouse may drift, in pixels at 96 DPI, before it counts as the student moving it.
/// A hand resting on a mouse or a touchpad jitters by a pixel or two; a deliberate move is far
/// more than this.
pub const SLACK_PX: i32 = 6;

/// How often the watcher looks, in milliseconds: well inside the plan's 100 ms stop.
pub const WATCH_EVERY_MS: u64 = 25;

/// Where the student's mouse was when the watch began, and whether neb is borrowing it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MouseWatch {
    home: Option<(i32, i32)>,
    slack: i32,
    borrowed: bool,
}

impl MouseWatch {
    /// No watch yet (nothing is running).
    pub const fn idle() -> Self {
        Self {
            home: None,
            slack: SLACK_PX,
            borrowed: false,
        }
    }

    /// A watch from `at`, with the slack scaled to the monitor's DPI.
    pub fn from(at: Option<(i32, i32)>, dpi: u32) -> Self {
        Self {
            home: at,
            slack: scaled_slack(dpi),
            borrowed: false,
        }
    }

    /// Neb is about to move the real mouse (and will put it back): don't count that.
    pub fn borrow(&mut self) {
        self.borrowed = true;
    }

    /// Neb is moving the mouse or pressing a key of its own right now.
    pub fn is_borrowed(&self) -> bool {
        self.borrowed
    }

    /// Neb has put the mouse back at `at`: watch from there.
    pub fn give_back(&mut self, at: Option<(i32, i32)>) {
        self.borrowed = false;
        self.home = at;
    }

    /// Whether the student moved the mouse, now that it's at `now`. Never while neb is borrowing
    /// it, nor when either position is unknown (a stop needs a reason, not a guess).
    pub fn moved(&self, now: Option<(i32, i32)>) -> bool {
        if self.borrowed {
            return false;
        }
        match (self.home, now) {
            (Some(home), Some(now)) => moved_far(home, now, self.slack),
            _ => false,
        }
    }
}

/// The slack at `dpi` (96 is 100 %).
pub fn scaled_slack(dpi: u32) -> i32 {
    let dpi = i64::from(dpi.max(96));
    i32::try_from((i64::from(SLACK_PX) * dpi + 48) / 96).unwrap_or(SLACK_PX)
}

/// Whether `now` is further than `slack` pixels from `home` (straight-line distance).
pub fn moved_far(home: (i32, i32), now: (i32, i32), slack: i32) -> bool {
    let dx = i64::from(now.0) - i64::from(home.0);
    let dy = i64::from(now.1) - i64::from(home.1);
    let slack = i64::from(slack.max(0));
    dx * dx + dy * dy > slack * slack
}

/// Why neb stopped, as the island says it (`S10`, "Paused by you").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    Escape,
    MouseMoved,
}

impl StopReason {
    pub fn said(self) -> &'static str {
        match self {
            Self::Escape => "Stopped.",
            Self::MouseMoved => "Stopped: you moved the mouse. You've got it.",
        }
    }
}

/// What stops neb now, if anything: Esc first, then the mouse.
pub fn stop_now(escape: bool, watch: &MouseWatch, now: Option<(i32, i32)>) -> Option<StopReason> {
    if escape {
        Some(StopReason::Escape)
    } else if watch.moved(now) {
        Some(StopReason::MouseMoved)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jitter_is_not_a_move() {
        assert!(!moved_far((100, 100), (103, 104), 6));
        assert!(!moved_far((100, 100), (100, 100), 6));
        assert!(moved_far((100, 100), (107, 100), 6));
        assert!(moved_far((100, 100), (95, 95), 6));
    }

    #[test]
    fn the_slack_grows_with_dpi() {
        assert_eq!(scaled_slack(96), 6);
        assert_eq!(scaled_slack(144), 9);
        assert_eq!(scaled_slack(192), 12);
        assert_eq!(scaled_slack(0), 6, "an unknown DPI is 100 %");
    }

    #[test]
    fn moving_the_mouse_stops_neb() {
        let watch = MouseWatch::from(Some((500, 500)), 96);
        assert_eq!(stop_now(false, &watch, Some((500, 502))), None);
        assert_eq!(
            stop_now(false, &watch, Some((540, 500))),
            Some(StopReason::MouseMoved)
        );
    }

    #[test]
    fn esc_wins_over_the_mouse() {
        let watch = MouseWatch::from(Some((0, 0)), 96);
        assert_eq!(
            stop_now(true, &watch, Some((900, 900))),
            Some(StopReason::Escape)
        );
        assert_eq!(
            stop_now(true, &MouseWatch::idle(), None),
            Some(StopReason::Escape)
        );
    }

    #[test]
    fn neb_borrowing_the_mouse_is_not_the_student() {
        let mut watch = MouseWatch::from(Some((10, 10)), 96);
        watch.borrow();
        assert!(!watch.moved(Some((800, 600))), "neb's own right click");
        watch.give_back(Some((12, 11)));
        assert!(!watch.moved(Some((12, 11))));
        assert!(watch.moved(Some((60, 11))), "then the student moves it");
    }

    #[test]
    fn an_unknown_position_never_stops_anything() {
        assert!(!MouseWatch::from(None, 96).moved(Some((1, 1))));
        assert!(!MouseWatch::from(Some((1, 1)), 96).moved(None));
        assert!(!MouseWatch::idle().moved(Some((1, 1))));
    }

    #[test]
    fn the_watch_is_well_inside_the_stop_budget() {
        // Plan: Esc or a mouse move stops all neb input in < 100 ms. One watch period, plus
        // one glide frame (16 ms) or one typed key (≤ 40 ms), must fit.
        const { assert!(WATCH_EVERY_MS + 40 < 100) };
    }
}
