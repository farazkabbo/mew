//! Read-only provider arbitration. A failed command never reaches provider refresh, and native
//! Automation failures must not authorize stale targets or repeated permission requests.
use super::{select, Failure, Track};
#[derive(Default)]
pub(super) struct Providers {
    generation: Option<u64>,
    native_suspended: Option<Failure>,
}
pub(super) struct Reading {
    pub track: Option<Track>,
    pub native_warning: Option<Failure>,
}
impl Providers {
    pub fn refresh(
        &mut self,
        generation: u64,
        control: Result<(), Failure>,
        native: impl FnOnce() -> Result<Option<Track>, Failure>,
        browser: impl FnOnce() -> Result<Option<Track>, Failure>,
        valid: impl Fn() -> bool,
    ) -> Result<Reading, Failure> {
        // A read-only fallback is never a retry or substitute for a failed command.
        control?;
        if !valid() {
            return Err(Failure::Cancelled);
        }
        if self.generation != Some(generation) {
            self.generation = Some(generation);
            self.native_suspended = None;
        }
        let native = self.native_suspended.map_or_else(native, Err);
        if !valid() {
            return Err(Failure::Cancelled);
        }
        match native {
            Err(failure @ (Failure::Denied | Failure::Timeout)) => {
                // Do not repeat a TCC prompt or unresponsive native process every second.
                // Browser discovery remains independent, including a player opened later.
                self.native_suspended = Some(failure);
                let track = browser()?;
                if !valid() {
                    return Err(Failure::Cancelled);
                }
                match track {
                    Some(track) => Ok(Reading {
                        track: Some(track),
                        native_warning: Some(failure),
                    }),
                    None => Err(failure),
                }
            }
            Err(failure) => Err(failure),
            Ok(native) => {
                let browser = browser()?;
                if !valid() {
                    return Err(Failure::Cancelled);
                }
                select(native, browser).map(|track| Reading {
                    track,
                    native_warning: None,
                })
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    fn track() -> Track {
        Track {
            app: "com.apple.Music".into(),
            pid: 42,
            launch: "1000".into(),
            track: "synthetic-web".into(),
            title: "Synthetic browser player".into(),
            artist: String::new(),
            playing: true,
            browser: None,
            companion: None,
            art: None,
            artwork_url: None,
        }
    }
    #[test]
    fn native_denial_and_timeout_do_not_prevent_healthy_browser_reads_or_repeat_native_prompts() {
        for failure in [Failure::Denied, Failure::Timeout] {
            let mut providers = Providers::default();
            let native_calls = Cell::new(0);
            let web_calls = Cell::new(0);
            for _ in 0..3 {
                let result = providers
                    .refresh(
                        1,
                        Ok(()),
                        || {
                            native_calls.set(native_calls.get() + 1);
                            Err(failure)
                        },
                        || {
                            web_calls.set(web_calls.get() + 1);
                            Ok(Some(track()))
                        },
                        || true,
                    )
                    .unwrap();
                assert_eq!(result.track.unwrap().title, "Synthetic browser player");
                assert_eq!(result.native_warning, Some(failure));
            }
            assert_eq!(native_calls.get(), 1);
            assert_eq!(web_calls.get(), 3);
            let _ = providers.refresh(
                2,
                Ok(()),
                || {
                    native_calls.set(native_calls.get() + 1);
                    Err(failure)
                },
                || Ok(None),
                || true,
            );
            assert_eq!(
                native_calls.get(),
                2,
                "reopening explicitly permits native retry"
            );
        }
    }
    #[test]
    fn a_browser_can_appear_after_native_permission_failure_without_reopening_the_panel() {
        let mut providers = Providers::default();
        assert!(matches!(
            providers.refresh(1, Ok(()), || Err(Failure::Denied), || Ok(None), || true),
            Err(Failure::Denied)
        ));
        let result = providers
            .refresh(
                1,
                Ok(()),
                || panic!("no repeated native prompt"),
                || Ok(Some(track())),
                || true,
            )
            .unwrap();
        assert!(result.track.is_some());
    }
    #[test]
    fn failed_or_uncertain_controls_never_discover_or_repeat_another_action() {
        for failure in [
            Failure::Denied,
            Failure::Timeout,
            Failure::Changed,
            Failure::Cancelled,
        ] {
            let result = Providers::default().refresh(
                1,
                Err(failure),
                || panic!("native refresh after failed control"),
                || panic!("browser fallback after failed control"),
                || true,
            );
            assert!(matches!(result,Err(error) if error==failure));
        }
    }
    #[test]
    fn cancellation_and_ambiguous_native_state_are_not_treated_as_missing_players() {
        for failure in [Failure::Cancelled, Failure::Ambiguous, Failure::Changed] {
            let result = Providers::default().refresh(
                1,
                Ok(()),
                || Err(failure),
                || panic!("unknown player state is not a fallback"),
                || true,
            );
            assert!(matches!(result,Err(error) if error==failure));
        }
        let live = Cell::new(true);
        let result = Providers::default().refresh(
            1,
            Ok(()),
            || {
                live.set(false);
                Ok(None)
            },
            || panic!("cancelled browser read"),
            || live.get(),
        );
        assert!(matches!(result, Err(Failure::Cancelled)));
    }
}
