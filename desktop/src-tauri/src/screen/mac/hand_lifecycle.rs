//! Per-run mouse ownership in Quartz points. No screen reads or native input in this policy.
use crate::screen::stop::{self, MouseWatch};

pub(super) struct Motion {
    mouse: MouseWatch,
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            mouse: MouseWatch::idle(),
        }
    }
}
impl Motion {
    pub(super) fn start(&mut self, at: Option<(i32, i32)>) {
        self.mouse = MouseWatch::from(at, 96);
    }
    pub(super) fn current(&self, escape: bool, at: Option<(i32, i32)>) -> bool {
        self.mouse.is_borrowed() || stop::stop_now(escape, &self.mouse, at).is_none()
    }
    pub(super) fn borrow(&mut self) {
        self.mouse.borrow();
    }
    pub(super) fn give_back(&mut self, at: Option<(i32, i32)>) {
        self.mouse.give_back(at);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quartz_points_stop_independently_of_retina_backing_scale() {
        let mut motion = Motion::default();
        motion.start(Some((-100, 200)));
        assert!(motion.current(false, Some((-97, 204))));
        assert!(!motion.current(false, Some((-93, 200))));
        assert!(!motion.current(true, Some((-100, 200))));
    }
    #[test]
    fn own_pointer_borrow_rebases_but_the_next_physical_move_stops() {
        let mut motion = Motion::default();
        motion.start(Some((10, 10)));
        motion.borrow();
        assert!(motion.current(false, Some((700, 500))));
        motion.give_back(Some((700, 500)));
        assert!(motion.current(false, Some((700, 500))));
        assert!(!motion.current(false, Some((710, 500))));
    }
}
