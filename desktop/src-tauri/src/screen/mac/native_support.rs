//! Additional native applications keep explicit signed-app and whole-window authority.
//! No global bundle classification changes and no browser evidence is inferred from approval.
use super::{
    display_policy,
    native_apps::{self, Grant},
    pipeline::Target,
};
use std::time::Instant;
use tauri::AppHandle;

pub(super) fn window(app: &AppHandle, target: &Target, deadline: Instant) -> Option<Grant> {
    if Instant::now() >= deadline {
        return None;
    }
    let grant = native_apps::grant(app, &target.process, false)?;
    if !display_policy::native_window_current(target, deadline)
        || !grant.current(app, &target.process, false)
        || Instant::now() >= deadline
    {
        return None;
    }
    Some(grant)
}
/// Repeat after intervening metadata/call checks, before granting pixels or retained use.
pub(super) fn still_current(
    app: &AppHandle,
    grant: &Grant,
    target: &Target,
    deadline: Instant,
) -> bool {
    Instant::now() < deadline
        && grant.current(app, &target.process, false)
        && display_policy::native_window_current(target, deadline)
        && Instant::now() < deadline
}
