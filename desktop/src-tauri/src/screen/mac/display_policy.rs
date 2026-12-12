//! Metadata-only selection for display composition. Initial browser candidates are not grants:
//! the worker must filter them with fresh normal-window evidence before constructing a request.
use super::window_privacy;
use super::{
    app_policy, browser_mode,
    pipeline::{Monitor, Target, VisibleWindow},
    privacy,
    target::{self, Display, Point, Rect},
};
use crate::screen::config::ScreenConfig;
use std::time::{Duration, Instant};
pub(super) const MAX_SOURCES: usize = 128;
const MAX_APPROVED: usize = MAX_SOURCES;
const MAX_CANDIDATES: usize = MAX_SOURCES;
const MAX_WINDOWS: usize = 4096;
struct Observation {
    process: privacy::ProcessIdentity,
    ordinary: bool,
    bound: bool,
    companion: bool,
    approved_native: bool,
}
fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}
fn select(
    primary: &Target,
    id: u32,
    bounds: Rect,
    windows: Vec<VisibleWindow>,
    config: &ScreenConfig,
    allowed_browsers: Option<&[Target]>,
    mut observe: impl FnMut(&VisibleWindow) -> Option<Observation>,
) -> Monitor {
    let mut approved = vec![primary.clone()];
    if !config.privacy.expanded_windows_on() {
        return Monitor {
            id,
            bounds,
            windows,
            approved,
        };
    }
    let candidates = windows
        .iter()
        .filter(|w| w.layer == 0 && overlaps(w.bounds, bounds))
        .take(MAX_CANDIDATES);
    for window in candidates {
        if approved.len() >= MAX_APPROVED {
            break;
        }
        if approved.iter().any(|t| t.window_id == window.id)
            || windows
                .iter()
                .filter(|other| {
                    other.pid == window.pid && other.layer == 0 && other.bounds == window.bounds
                })
                .count()
                != 1
        {
            continue;
        }
        let Some(observation) = observe(window) else {
            continue;
        };
        if observation.process.pid != window.pid || !observation.ordinary || !observation.bound {
            continue;
        }
        let process = observation.process;
        if app_policy::blocked_app(&process.bundle_id, &config.privacy.blocked_apps).is_some() {
            continue;
        }
        let browser = app_policy::has_inspected_browser_dictionary(&process.bundle_id)
            || observation.companion
                && crate::browser_companion_auth::browser_identifier(&process.bundle_id);
        if !app_policy::is_capture_native(&process.bundle_id)
            && !browser
            && !observation.approved_native
        {
            continue;
        }
        let candidate = Target {
            window_id: window.id,
            process,
            quartz_points: window.bounds,
        };
        if allowed_browsers.is_some_and(|allowed| !allowed.contains(&candidate)) {
            continue;
        }
        approved.push(candidate);
    }
    Monitor {
        id,
        bounds,
        windows,
        approved,
    }
}
// Native adapters. They obtain metadata only; the compositor captures each approved window
// independently, so unapproved windows and transparent background pixels are never acquired.
unsafe extern "C" {
    fn pthread_main_np() -> i32;
}
pub fn snapshot(
    app: &tauri::AppHandle,
    primary: &Target,
    displays: &[Display],
    config: &ScreenConfig,
    allowed_browsers: Option<&[Target]>,
    companion_sources: &[Target],
    deadline: Instant,
) -> Result<Monitor, String> {
    if unsafe { pthread_main_np() } != 1
        || Instant::now() >= deadline
        || !config.is_on()
        || config.paused
        || !privacy::accessibility_trusted()
    {
        return Err("The display privacy check is unavailable.".into());
    }
    let rect = primary.quartz_points;
    let display = displays
        .iter()
        .find(|d| {
            d.points.contains(Point {
                x: rect.x + rect.width / 2.,
                y: rect.y + rect.height / 2.,
            })
        })
        .ok_or("The capture display is unavailable.")?;
    let windows = target::visible_windows()
        .filter(|w| w.len() <= MAX_WINDOWS)
        .ok_or("The visible-window privacy inventory is unavailable.")?;
    let windows: Vec<_> = windows
        .into_iter()
        .filter(|w| w.pid != std::process::id() as i32)
        .map(|w| VisibleWindow {
            id: w.id,
            pid: w.pid,
            bounds: w.bounds,
            layer: w.layer,
        })
        .collect();
    if windows
        .iter()
        .filter(|w| {
            w.id == primary.window_id
                && w.pid == primary.process.pid
                && w.bounds == primary.quartz_points
                && w.layer == 0
        })
        .count()
        != 1
        || privacy::process_identity(primary.process.pid).as_ref() != Some(&primary.process)
    {
        return Err("The display's source window changed.".into());
    }
    let monitor = select(
        primary,
        display.id,
        display.points,
        windows,
        config,
        allowed_browsers,
        |window| {
            if Instant::now() >= deadline {
                return None;
            }
            let process = privacy::process_identity(window.pid)?;
            let candidate = Target {
                window_id: window.id,
                process: process.clone(),
                quartz_points: window.bounds,
            };
            let companion = companion_sources.contains(&candidate)
                && crate::browser_companion_auth::browser_identifier(&process.bundle_id);
            let additional = super::native_support::window(app, &candidate, deadline);
            let supported = additional.is_some()
                || app_policy::is_capture_native(&process.bundle_id)
                || app_policy::has_inspected_browser_dictionary(&process.bundle_id)
                || companion;
            if !supported
                || app_policy::blocked_app(&process.bundle_id, &config.privacy.blocked_apps)
                    .is_some()
            {
                return None;
            }
            // Each sibling window needs its own complete metadata proof.
            let ordinary = if let Some(grant) = &additional {
                grant.current(app, &process, false) && Instant::now() < deadline
            } else {
                window_current(&candidate, deadline)
            };
            if Instant::now() >= deadline
                || privacy::process_identity(process.pid).as_ref() != Some(&process)
            {
                return None;
            }
            Some(Observation {
                process,
                ordinary,
                bound: ordinary,
                companion,
                approved_native: additional.is_some(),
            })
        },
    );
    if Instant::now() >= deadline
        || !privacy::accessibility_trusted()
        || privacy::process_identity(primary.process.pid).as_ref() != Some(&primary.process)
    {
        return Err("The display privacy check changed or timed out.".into());
    }
    Ok(monitor)
}
fn unique_target(expected: &Target, windows: &[target::WindowSnapshot]) -> bool {
    windows
        .iter()
        .filter(|w| w.id == expected.window_id)
        .count()
        == 1
        && windows
            .iter()
            .filter(|w| {
                w.pid == expected.process.pid && w.layer == 0 && w.bounds == expected.quartz_points
            })
            .count()
            == 1
        && windows.iter().any(|w| {
            w.id == expected.window_id
                && w.pid == expected.process.pid
                && w.layer == 0
                && w.bounds == expected.quartz_points
        })
}
/// Fence the AX window by the actual CG ID, PID and unique geometry on both sides.
pub(super) fn window_current(expected: &Target, deadline: Instant) -> bool {
    Instant::now() < deadline
        && target::visible_windows().is_some_and(|w| unique_target(expected, &w))
        && window_privacy::current(expected, deadline)
        && target::visible_windows().is_some_and(|w| unique_target(expected, &w))
        && Instant::now() < deadline
}
/// Additional approved producers exclude all embedded web/secure/unknown window content.
pub(super) fn native_window_current(expected: &Target, deadline: Instant) -> bool {
    Instant::now() < deadline
        && target::visible_windows().is_some_and(|w| unique_target(expected, &w))
        && window_privacy::native_current(expected, deadline)
        && target::visible_windows().is_some_and(|w| unique_target(expected, &w))
        && Instant::now() < deadline
}
/// Lightweight inventory check between per-source acquisitions. This does not mint grants.
pub(super) fn inventory_current(expected: &Monitor) -> bool {
    target::visible_windows().is_some_and(|windows| {
        windows.len() <= MAX_WINDOWS
            && windows
                .into_iter()
                .filter(|w| w.pid != std::process::id() as i32)
                .map(|w| VisibleWindow {
                    id: w.id,
                    pid: w.pid,
                    bounds: w.bounds,
                    layer: w.layer,
                })
                .collect::<Vec<_>>()
                == expected.windows
    })
}
fn normal_browser(
    target: &Target,
    generation: u64,
    deadline: Instant,
    current: &dyn Fn() -> bool,
) -> bool {
    if Instant::now() >= deadline
        || !current()
        || !app_policy::has_inspected_browser_dictionary(&target.process.bundle_id)
    {
        return false;
    }
    let request = browser_mode::FocusRequest {
        pid: target.process.pid,
        bundle: target.process.bundle_id.clone(),
        launch: (f64::from_bits(target.process.launch_time_bits) + 978307200.).to_string(),
        cg_window_id: target.window_id,
        generation,
    };
    browser_mode::sample_native_before(
        &request,
        target.quartz_points,
        current,
        deadline.min(Instant::now() + Duration::from_millis(200)),
    ) == browser_mode::Mode::Normal
        && Instant::now() < deadline
        && current()
}
/// Filter initial browser candidates on a worker. The first approved source is the primary;
/// its existing foreground browser proof remains independent and must pass in the sampler.
pub fn filter_browsers(
    monitor: &mut Monitor,
    generation: u64,
    current: &dyn Fn() -> bool,
    companion: &dyn Fn(&Target, Instant) -> bool,
) -> bool {
    if monitor.approved.is_empty() || monitor.approved.len() > MAX_APPROVED || !current() {
        return false;
    }
    let deadline = Instant::now() + Duration::from_millis(800);
    let primary = monitor.approved[0].clone();
    monitor.approved.retain(|target| {
        target == &primary
            || app_policy::classify_app(&target.process.bundle_id) != app_policy::AppClass::Browser
            || normal_browser(target, generation, deadline, current)
            || companion(target, deadline)
    });
    Instant::now() < deadline && current()
}
/// A changed/private/unavailable browser invalidates the already-authorized composite. It is
/// never silently replaced with a newly found window or a late affirmative result.
pub fn browsers_current(
    monitor: &Monitor,
    primary: &Target,
    generation: u64,
    current: &dyn Fn() -> bool,
    companion: &dyn Fn(&Target, Instant) -> bool,
) -> bool {
    let deadline = Instant::now() + Duration::from_millis(800);
    monitor.approved.len() <= MAX_APPROVED
        && !monitor.approved.is_empty()
        && monitor
            .approved
            .iter()
            .filter(|target| {
                *target != primary
                    && app_policy::classify_app(&target.process.bundle_id)
                        == app_policy::AppClass::Browser
            })
            .all(|target| {
                normal_browser(target, generation, deadline, current) || companion(target, deadline)
            })
        && Instant::now() < deadline
        && current()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn area() -> Rect {
        Rect::new(-100., 0., 600., 400.).unwrap()
    }
    fn target(id: u32, pid: i32, bundle: &str) -> Target {
        Target {
            window_id: id,
            process: privacy::ProcessIdentity {
                pid,
                bundle_id: bundle.into(),
                launch_time_bits: 123_f64.to_bits(),
            },
            quartz_points: Rect::new(f64::from(id) * 20., 30., 100., 100.).unwrap(),
        }
    }
    fn visible(t: &Target) -> VisibleWindow {
        VisibleWindow {
            id: t.window_id,
            pid: t.process.pid,
            bounds: t.quartz_points,
            layer: 0,
        }
    }
    fn observe(t: &Target) -> Observation {
        Observation {
            process: t.process.clone(),
            ordinary: true,
            bound: true,
            companion: false,
            approved_native: false,
        }
    }
    fn enabled_config() -> ScreenConfig {
        let mut config = ScreenConfig::default();
        config.privacy.mac_multi_window = true;
        config.privacy.mac_window_consent_version =
            crate::screen::config::MAC_WINDOW_CONSENT_VERSION;
        config
    }
    #[test]
    fn additional_native_windows_need_the_explicit_verified_observation_and_consent() {
        let primary = target(1, 41, "com.apple.TextEdit");
        let extra = target(2, 42, "org.example.OtherNativeApp");
        let mut config = ScreenConfig::default();
        config.privacy.mac_multi_window = true;
        config.privacy.mac_window_consent_version =
            crate::screen::config::MAC_WINDOW_CONSENT_VERSION;
        for (native, ordinary, bound) in [
            (false, true, true),
            (true, false, true),
            (true, true, false),
            (true, true, true),
        ] {
            let monitor = select(
                &primary,
                9,
                Rect::new(0., 0., 800., 600.).unwrap(),
                vec![visible(&primary), visible(&extra)],
                &config,
                None,
                |_| {
                    Some(Observation {
                        approved_native: native,
                        ordinary,
                        bound,
                        ..observe(&extra)
                    })
                },
            );
            assert_eq!(
                monitor.approved.contains(&extra),
                native && ordinary && bound
            );
        }
    }
    #[test]
    fn independently_verified_windows_include_more_than_four_and_the_same_app() {
        let primary = target(1, 42, "com.apple.TextEdit");
        let targets = (1..=8)
            .map(|id| target(id, 42, "com.apple.TextEdit"))
            .collect::<Vec<_>>();
        let result = select(
            &primary,
            1,
            area(),
            targets.iter().map(visible).collect(),
            &enabled_config(),
            None,
            |w| targets.iter().find(|t| t.window_id == w.id).map(observe),
        );
        assert_eq!(result.approved, targets);
    }

    #[test]
    fn protected_or_unknown_sibling_stays_black_without_excluding_ordinary_windows() {
        let primary = target(1, 42, "com.apple.TextEdit");
        let siblings = (1..=4)
            .map(|id| target(id, 42, "com.apple.TextEdit"))
            .collect::<Vec<_>>();
        let result = select(
            &primary,
            1,
            area(),
            siblings.iter().map(visible).collect(),
            &enabled_config(),
            None,
            |w| {
                let mut value = observe(siblings.iter().find(|t| t.window_id == w.id).unwrap());
                value.ordinary = w.id != 2;
                Some(value)
            },
        );
        assert_eq!(
            result
                .approved
                .iter()
                .map(|t| t.window_id)
                .collect::<Vec<_>>(),
            [1, 3, 4]
        );
        assert_eq!(
            result.windows.len(),
            4,
            "protected sibling remains a black occluder"
        );
    }
    #[test]
    fn source_selection_is_bounded_at_128_and_respects_each_native_identity() {
        let primary = target(1, 42, "com.apple.TextEdit");
        let sources = (1..=129)
            .map(|id| target(id, 42, "com.apple.TextEdit"))
            .collect::<Vec<_>>();
        let result = select(
            &primary,
            1,
            Rect::new(0., 0., 10000., 500.).unwrap(),
            sources.iter().map(visible).collect(),
            &enabled_config(),
            None,
            |w| sources.iter().find(|t| t.window_id == w.id).map(observe),
        );
        assert_eq!(result.approved.len(), MAX_SOURCES);
        assert_eq!(result.windows.len(), 129);
    }
    #[test]
    fn cg_replacement_or_coincident_geometry_cannot_inherit_a_window_proof() {
        let source = target(4, 42, "com.apple.TextEdit");
        let window = target::WindowSnapshot {
            id: 4,
            pid: 42,
            bounds: source.quartz_points,
            layer: 0,
            alpha: None,
        };
        assert!(unique_target(&source, std::slice::from_ref(&window)));
        for altered in [
            target::WindowSnapshot {
                id: 5,
                ..window.clone()
            },
            target::WindowSnapshot {
                pid: 43,
                ..window.clone()
            },
        ] {
            assert!(!unique_target(&source, &[altered]));
        }
        assert!(!unique_target(
            &source,
            &[
                window.clone(),
                target::WindowSnapshot {
                    id: 5,
                    ..window.clone()
                }
            ]
        ));
        assert!(!unique_target(&source, &[window.clone(), window]));
    }
    #[test]
    fn sibling_browser_privacy_is_checked_by_exact_target() {
        let primary = target(1, 42, "org.mozilla.firefox");
        let second = target(2, 42, "org.mozilla.firefox");
        let third = target(3, 42, "org.mozilla.firefox");
        let monitor = Monitor {
            id: 1,
            bounds: area(),
            windows: [&primary, &second, &third]
                .into_iter()
                .map(visible)
                .collect(),
            approved: vec![primary.clone(), second.clone(), third.clone()],
        };
        assert!(browsers_current(
            &monitor,
            &primary,
            7,
            &|| true,
            &|target, _| target == &second || target == &third
        ));
        assert!(!browsers_current(
            &monitor,
            &primary,
            7,
            &|| true,
            &|target, _| target == &third
        ));
    }

    #[test]
    fn legacy_and_unknown_multiwindow_approvals_never_expand_capture() {
        let primary = target(1, 42, "com.apple.TextEdit");
        let other = target(2, 42, "com.apple.TextEdit");
        for version in [0, u8::MAX] {
            let mut config = enabled_config();
            config.privacy.mac_window_consent_version = version;
            let result = select(
                &primary,
                1,
                area(),
                vec![visible(&primary), visible(&other)],
                &config,
                None,
                |_| panic!("unrenewed consent queried another window"),
            );
            assert_eq!(result.approved, vec![primary.clone()]);
        }
    }

    #[test]
    fn existing_display_scope_never_expands_without_explicit_opt_in() {
        let primary = target(1, 1, "com.apple.TextEdit");
        let other = target(2, 2, "com.apple.Preview");
        let monitor = select(
            &primary,
            1,
            area(),
            vec![visible(&primary), visible(&other)],
            &ScreenConfig::default(),
            None,
            |_| panic!("extra source inspected without consent"),
        );
        assert_eq!(monitor.approved, vec![primary]);
    }
    #[test]
    fn unapproved_native_sources_cannot_fill_a_slot_after_browser_filtering() {
        let primary = target(1, 1, "com.apple.TextEdit");
        let other = target(2, 2, "com.apple.Preview");
        let monitor = select(
            &primary,
            1,
            area(),
            vec![visible(&primary), visible(&other)],
            &enabled_config(),
            Some(&[]),
            |_| Some(observe(&other)),
        );
        assert_eq!(monitor.approved, vec![primary]);
    }
    #[test]
    fn includes_only_positive_native_evidence_and_honors_custom_blocking() {
        let primary = target(1, 1, "com.apple.TextEdit");
        let safe = target(2, 2, "com.apple.Preview");
        let blocked = target(3, 3, "com.apple.iWork.Pages");
        let unknown = target(4, 4, "com.other.editor");
        let mut config = enabled_config();
        config.privacy.blocked_apps = vec!["com.apple.iwork.pages.exe".into()];
        let inputs = [
            primary.clone(),
            safe.clone(),
            blocked.clone(),
            unknown.clone(),
        ];
        let result = select(
            &primary,
            1,
            area(),
            inputs.iter().map(visible).collect(),
            &config,
            None,
            |w| inputs.iter().find(|t| t.window_id == w.id).map(observe),
        );
        assert_eq!(result.approved, vec![primary, safe]);
        assert_eq!(
            result.windows.len(),
            4,
            "unapproved windows stay in the masking inventory"
        );
    }
    #[test]
    fn private_or_unknown_focus_and_ambiguous_geometry_never_become_grants() {
        let primary = target(1, 1, "com.apple.TextEdit");
        let safe = target(2, 2, "com.apple.Preview");
        for (ordinary, bound) in [(false, true), (true, false)] {
            let result = select(
                &primary,
                1,
                area(),
                vec![visible(&primary), visible(&safe)],
                &enabled_config(),
                None,
                |_| {
                    Some(Observation {
                        ordinary,
                        bound,
                        ..observe(&safe)
                    })
                },
            );
            assert_eq!(result.approved, vec![primary.clone()]);
        }
        let mut duplicate = visible(&safe);
        duplicate.id = 99;
        let result = select(
            &primary,
            1,
            area(),
            vec![visible(&primary), visible(&safe), duplicate],
            &enabled_config(),
            None,
            |_| Some(observe(&safe)),
        );
        assert_eq!(result.approved, vec![primary]);
    }
    #[test]
    fn browser_revalidation_requires_the_exact_approved_launch_and_window() {
        let primary = target(1, 1, "com.apple.TextEdit");
        let chrome = target(2, 2, "com.google.Chrome");
        let windows = vec![visible(&primary), visible(&chrome)];
        let config = enabled_config();
        assert_eq!(
            select(&primary, 1, area(), windows.clone(), &config, None, |_| {
                Some(observe(&chrome))
            })
            .approved
            .len(),
            2
        );
        assert_eq!(
            select(
                &primary,
                1,
                area(),
                windows.clone(),
                &config,
                Some(&[]),
                |_| Some(observe(&chrome))
            )
            .approved
            .len(),
            1
        );
        assert_eq!(
            select(
                &primary,
                1,
                area(),
                windows.clone(),
                &config,
                Some(std::slice::from_ref(&chrome)),
                |_| Some(observe(&chrome))
            )
            .approved
            .len(),
            2
        );
        let mut restarted = chrome.clone();
        restarted.process.launch_time_bits = 456_f64.to_bits();
        assert_eq!(
            select(
                &primary,
                1,
                area(),
                windows,
                &config,
                Some(&[chrome]),
                |_| Some(observe(&restarted))
            )
            .approved
            .len(),
            1
        );
    }
    #[test]
    fn selection_is_bounded_and_does_not_inspect_nonintersecting_windows() {
        let primary = target(1, 1, "com.apple.TextEdit");
        let mut targets = vec![primary.clone()];
        targets.extend((2..=10).map(|id| target(id, id as i32, "com.apple.Preview")));
        let mut calls = 0;
        let result = select(
            &primary,
            1,
            area(),
            targets.iter().map(visible).collect(),
            &enabled_config(),
            None,
            |w| {
                calls += 1;
                targets.iter().find(|t| t.window_id == w.id).map(observe)
            },
        );
        assert_eq!(result.approved.len(), targets.len());
        assert_eq!(calls, targets.len() - 1);
        let mut outside = target(2, 2, "com.apple.Preview");
        outside.quartz_points.x = 2000.;
        let result = select(
            &primary,
            1,
            area(),
            vec![visible(&primary), visible(&outside)],
            &enabled_config(),
            None,
            |_| panic!("outside display metadata must not be inspected"),
        );
        assert_eq!(result.approved.len(), 1);
    }
    #[test]
    fn paired_background_browser_requires_an_existing_exact_native_mapping() {
        let primary = target(1, 1, "com.apple.TextEdit");
        let firefox = target(2, 2, "org.mozilla.firefox");
        let windows = vec![visible(&primary), visible(&firefox)];
        let mut config = ScreenConfig::default();
        config.privacy.mac_multi_window = true;
        config.privacy.mac_window_consent_version =
            crate::screen::config::MAC_WINDOW_CONSENT_VERSION;
        let missing = select(&primary, 1, area(), windows.clone(), &config, None, |_| {
            Some(observe(&firefox))
        });
        assert_eq!(missing.approved, vec![primary.clone()]);
        let paired = select(&primary, 1, area(), windows.clone(), &config, None, |_| {
            Some(Observation {
                companion: true,
                ..observe(&firefox)
            })
        });
        assert_eq!(paired.approved, vec![primary.clone(), firefox.clone()]);
        let replaced = select(&primary, 1, area(), windows, &config, Some(&[]), |_| {
            Some(Observation {
                companion: true,
                ..observe(&firefox)
            })
        });
        assert_eq!(replaced.approved, vec![primary]);
    }

    #[test]
    fn wrong_process_cannot_authorize_a_window_or_inherit_identity() {
        let primary = target(1, 1, "com.apple.TextEdit");
        let same_app = target(2, 1, "com.apple.TextEdit");
        let wrong_pid = target(3, 3, "com.apple.Preview");
        let result = select(
            &primary,
            1,
            area(),
            vec![visible(&primary), visible(&same_app), visible(&wrong_pid)],
            &enabled_config(),
            None,
            |w| {
                let mut value = observe(&wrong_pid);
                value.process.pid = w.pid + 10;
                Some(value)
            },
        );
        assert_eq!(result.approved, vec![primary]);
    }
}
