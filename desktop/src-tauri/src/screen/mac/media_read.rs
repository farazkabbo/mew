//! Read-only provider arbitration. Failed commands never refresh or retry. Each native
//! adapter owns its own permission/timeout suspension until an explicit panel reopen.
use super::{select, Failure, Track};
use std::time::Instant;
pub(super) const NATIVE_IDS: [&str; 8] = [
    "com.spotify.client",
    "com.apple.Music",
    "com.apple.TV",
    "org.videolan.vlc",
    "com.apple.QuickTimePlayerX",
    "org.cogx.cog",
    "com.swinsian.Swinsian",
    "com.coppertino.Vox",
];
#[derive(Default)]
pub(super) struct Providers {
    generation: Option<u64>,
    suspended: [Option<Failure>; NATIVE_IDS.len()],
}
pub(super) struct Reading {
    pub track: Option<Track>,
    pub native_warning: Option<Failure>,
}
impl Providers {
    #[cfg(test)]
    pub fn refresh(
        &mut self,
        generation: u64,
        control: Result<(), Failure>,
        running: impl FnOnce() -> Result<Vec<&'static str>, Failure>,
        mut native: impl FnMut(&str, Instant) -> Result<Option<Track>, Failure>,
        browser: impl FnOnce() -> Result<Option<Track>, Failure>,
        valid: impl Fn() -> bool,
    ) -> Result<Reading, Failure> {
        self.refresh_with_ipc(
            generation,
            control,
            running,
            &mut native,
            (false, |_| {
                Ok(Reading {
                    track: None,
                    native_warning: None,
                })
            }),
            browser,
            valid,
        )
    }
    #[allow(clippy::too_many_arguments)] // One arbitration policy with independently mocked bounded providers.
    pub fn refresh_with_ipc(
        &mut self,
        generation: u64,
        control: Result<(), Failure>,
        running: impl FnOnce() -> Result<Vec<&'static str>, Failure>,
        mut native: impl FnMut(&str, Instant) -> Result<Option<Track>, Failure>,
        dedicated: (bool, impl FnOnce(Instant) -> Result<Reading, Failure>),
        browser: impl FnOnce() -> Result<Option<Track>, Failure>,
        valid: impl Fn() -> bool,
    ) -> Result<Reading, Failure> {
        control?;
        if !valid() {
            return Err(Failure::Cancelled);
        }
        if self.generation != Some(generation) {
            self.generation = Some(generation);
            self.suspended.fill(None);
        }
        // All native subprocesses share the original three-second budget. A hung
        // adapter gets a fair portion, leaving time to inspect healthy later players.
        let deadline = Instant::now() + super::TIMEOUT;
        let running = running()?;
        if !valid() {
            return Err(Failure::Cancelled);
        }
        if running.iter().any(|id| !NATIVE_IDS.contains(id)) {
            return Err(Failure::Unavailable);
        }
        let mut tracks = Vec::new();
        for (index, id) in NATIVE_IDS.iter().enumerate() {
            if self.suspended[index].is_some() || !running.contains(id) {
                continue;
            }
            if !valid() {
                return Err(Failure::Cancelled);
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(Failure::Timeout);
            }
            let active = self.suspended[index..]
                .iter()
                .enumerate()
                .filter(|(offset, suspended)| {
                    suspended.is_none() && running.contains(&NATIVE_IDS[index + offset])
                })
                .count() as u32
                + u32::from(dedicated.0);
            let provider_deadline = deadline.min(Instant::now() + remaining / active);
            let result = native(id, provider_deadline);
            if !valid() {
                return Err(Failure::Cancelled);
            }
            match result {
                Err(failure @ (Failure::Denied | Failure::Timeout)) => {
                    self.suspended[index] = Some(failure)
                }
                Err(failure) => return Err(failure),
                Ok(Some(track)) if track.app != *id => return Err(Failure::Changed),
                Ok(Some(track)) => tracks.push(track),
                Ok(None) => {}
            }
        }
        let playing = tracks.iter().filter(|t| t.playing).count();
        if playing > 1 || playing == 0 && tracks.len() > 1 {
            return Err(Failure::Ambiguous);
        }
        if playing == 1 {
            tracks.retain(|t| t.playing);
        }
        let mut native_warning = self.suspended.iter().flatten().copied().next();
        let dedicated = (dedicated.1)(deadline)?;
        native_warning = native_warning.or(dedicated.native_warning);
        let native = select(tracks.pop(), dedicated.track)?;
        let browser = browser()?;
        if !valid() {
            return Err(Failure::Cancelled);
        }
        let track = select(native, browser)?;
        if track.is_none() {
            if let Some(failure) = native_warning {
                return Err(failure);
            }
        }
        Ok(Reading {
            track,
            native_warning,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    fn track(app: &str, playing: bool) -> Track {
        Track {
            app: app.into(),
            pid: 42,
            launch: "1000".into(),
            track: "synthetic".into(),
            title: "Synthetic player".into(),
            artist: String::new(),
            playing,
            browser: None,
            companion: None,
            ipc: None,
            art: None,
            artwork_url: None,
        }
    }
    #[test]
    fn denied_first_or_middle_adapter_does_not_hide_a_healthy_player_or_repeat_prompts() {
        for failed in [NATIVE_IDS[0], NATIVE_IDS[2]] {
            let healthy = if failed == NATIVE_IDS[0] {
                NATIVE_IDS[1]
            } else {
                NATIVE_IDS[0]
            };
            let mut providers = Providers::default();
            let failed_calls = Cell::new(0);
            for _ in 0..3 {
                let reading = providers
                    .refresh(
                        1,
                        Ok(()),
                        || Ok(NATIVE_IDS.to_vec()),
                        |id, deadline| {
                            assert!(deadline <= Instant::now() + super::super::TIMEOUT);
                            if id == failed {
                                failed_calls.set(failed_calls.get() + 1);
                                Err(Failure::Denied)
                            } else if id == healthy {
                                Ok(Some(track(id, true)))
                            } else {
                                Ok(None)
                            }
                        },
                        || Ok(None),
                        || true,
                    )
                    .unwrap();
                assert_eq!(reading.track.unwrap().app, healthy);
                assert_eq!(reading.native_warning, Some(Failure::Denied));
            }
            assert_eq!(failed_calls.get(), 1);
            let _ = providers.refresh(
                2,
                Ok(()),
                || Ok(NATIVE_IDS.to_vec()),
                |id, _| {
                    if id == failed {
                        failed_calls.set(failed_calls.get() + 1);
                        Err(Failure::Denied)
                    } else {
                        Ok(None)
                    }
                },
                || Ok(None),
                || true,
            );
            assert_eq!(failed_calls.get(), 2);
        }
    }
    #[test]
    fn timeout_suspends_only_its_adapter_and_preserves_warning_with_browser_fallback() {
        let mut providers = Providers::default();
        let failed_calls = Cell::new(0);
        for has_browser in [false, true] {
            let reading = providers.refresh(
                1,
                Ok(()),
                || Ok(NATIVE_IDS.to_vec()),
                |id, _| {
                    if id == NATIVE_IDS[0] {
                        failed_calls.set(failed_calls.get() + 1);
                        Err(Failure::Timeout)
                    } else {
                        Ok(None)
                    }
                },
                || Ok(has_browser.then(|| track("browser", true))),
                || true,
            );
            if has_browser {
                assert_eq!(reading.unwrap().native_warning, Some(Failure::Timeout));
            } else {
                assert!(matches!(reading, Err(Failure::Timeout)));
            }
        }
        assert_eq!(failed_calls.get(), 1);
    }
    #[test]
    fn all_denied_remain_truthful_and_suspended_until_explicit_reopen() {
        let mut providers = Providers::default();
        assert!(matches!(
            providers.refresh(
                1,
                Ok(()),
                || Ok(NATIVE_IDS.to_vec()),
                |_, _| Err(Failure::Denied),
                || Ok(None),
                || true
            ),
            Err(Failure::Denied)
        ));
        assert!(matches!(
            providers.refresh(
                1,
                Ok(()),
                || Ok(NATIVE_IDS.to_vec()),
                |_, _| panic!("no repeated prompts"),
                || Ok(None),
                || true
            ),
            Err(Failure::Denied)
        ));
    }
    #[test]
    fn ambiguous_healthy_players_refuse_even_when_another_adapter_is_denied() {
        for playing in [true, false] {
            let result = Providers::default().refresh(
                1,
                Ok(()),
                || Ok(NATIVE_IDS.to_vec()),
                |id, _| {
                    if id == NATIVE_IDS[2] {
                        Err(Failure::Denied)
                    } else if [NATIVE_IDS[0], NATIVE_IDS[1]].contains(&id) {
                        Ok(Some(track(id, playing)))
                    } else {
                        Ok(None)
                    }
                },
                || panic!("ambiguous native selection is not fallback"),
                || true,
            );
            assert!(matches!(result, Err(Failure::Ambiguous)));
        }
    }
    #[test]
    fn one_playing_player_wins_over_several_paused_providers() {
        let reading = Providers::default()
            .refresh(
                1,
                Ok(()),
                || Ok(NATIVE_IDS.to_vec()),
                |id, _| Ok(Some(track(id, id == NATIVE_IDS[4]))),
                || Ok(None),
                || true,
            )
            .unwrap();
        assert_eq!(reading.track.unwrap().app, NATIVE_IDS[4]);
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
                || panic!("discovery after failed control"),
                |_, _| panic!("native refresh after failed control"),
                || panic!("browser fallback after failed control"),
                || true,
            );
            assert!(matches!(result,Err(error) if error==failure));
        }
    }
    #[test]
    fn unknown_changed_cancelled_and_mismatched_provider_evidence_never_fall_back() {
        for failure in [
            Failure::Unavailable,
            Failure::Cancelled,
            Failure::Ambiguous,
            Failure::Changed,
        ] {
            let result = Providers::default().refresh(
                1,
                Ok(()),
                || Ok(NATIVE_IDS.to_vec()),
                |_, _| Err(failure),
                || panic!("unknown native evidence is not fallback"),
                || true,
            );
            assert!(matches!(result,Err(error) if error==failure));
        }
        assert!(matches!(
            Providers::default().refresh(
                1,
                Ok(()),
                || Ok(NATIVE_IDS.to_vec()),
                |_, _| Ok(Some(track("com.apple.Music", true))),
                || panic!("wrong adapter"),
                || true
            ),
            Err(Failure::Changed)
        ));
        let live = Cell::new(true);
        let result = Providers::default().refresh(
            1,
            Ok(()),
            || Ok(NATIVE_IDS.to_vec()),
            |_, _| {
                live.set(false);
                Ok(None)
            },
            || panic!("cancelled browser read"),
            || live.get(),
        );
        assert!(matches!(result, Err(Failure::Cancelled)));
    }
    #[test]
    fn only_running_players_share_the_unchanged_absolute_read_budget() {
        for player in NATIVE_IDS {
            let started = Instant::now();
            let calls = Cell::new(0);
            let reading = Providers::default()
                .refresh(
                    1,
                    Ok(()),
                    || Ok(vec![player]),
                    |id, deadline| {
                        calls.set(calls.get() + 1);
                        assert_eq!(id, player);
                        assert!(deadline >= started + std::time::Duration::from_secs(2));
                        assert!(deadline <= Instant::now() + super::super::TIMEOUT);
                        Ok(Some(track(id, true)))
                    },
                    || Ok(None),
                    || true,
                )
                .unwrap();
            assert_eq!(calls.get(), 1);
            assert_eq!(reading.track.unwrap().app, player);
        }
        let reading = Providers::default()
            .refresh(
                1,
                Ok(()),
                || Ok(vec![]),
                |_, _| panic!("absent players send no AppleEvents"),
                || Ok(Some(track("browser", true))),
                || true,
            )
            .unwrap();
        assert_eq!(reading.track.unwrap().app, "browser");
    }
    #[test]
    fn unknown_failed_or_cancelled_discovery_cannot_trigger_native_or_browser_queries() {
        for failure in [Failure::Unavailable, Failure::Ambiguous] {
            assert!(matches!(Providers::default().refresh(
                1, Ok(()), || Err(failure),
                |_, _| panic!("failed discovery native read"),
                || panic!("failed discovery browser read"), || true,
            ), Err(error) if error == failure));
        }
        assert!(matches!(
            Providers::default().refresh(
                1,
                Ok(()),
                || Ok(vec!["org.example.unapproved"]),
                |_, _| panic!("unknown provider native read"),
                || panic!("unknown provider browser read"),
                || true,
            ),
            Err(Failure::Unavailable)
        ));
        let valid = Cell::new(true);
        assert!(matches!(
            Providers::default().refresh(
                1,
                Ok(()),
                || {
                    valid.set(false);
                    Ok(vec![])
                },
                |_, _| panic!("cancelled native read"),
                || panic!("cancelled browser read"),
                || valid.get(),
            ),
            Err(Failure::Cancelled)
        ));
    }
}
