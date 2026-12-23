//! Hosted account pages inside the local Settings window. The remote child gets no native
//! capability; only the exact bundled parent may create, position or hide this view.
use serde::Deserialize;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, Webview, WebviewUrl};

pub const ACCOUNT_VIEW: &str = "mac-settings-account";
pub const ACCOUNT_SECTIONS: &[&str] = &[
    "tutor",
    "voice",
    "appearance",
    "handwriting",
    "shortcuts",
    "improve",
    "devices",
    "about",
];
pub const LOCAL_PAGES: &[&str] = &["start", "talk", "helpers", "privacy", "more"];
static VIEW_LOCK: Mutex<()> = Mutex::new(());

/// Only fixed page names may enter initialization scripts or navigation events.
pub fn page_name(value: Option<&str>) -> Option<&str> {
    let value = value?;
    (LOCAL_PAGES.contains(&value)
        || value
            .strip_prefix("acc-")
            .is_some_and(|id| ACCOUNT_SECTIONS.contains(&id)))
    .then_some(value)
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViewFrame {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}
impl ViewFrame {
    fn fits(self, width: f64, height: f64) -> bool {
        [self.x, self.y, self.width, self.height, width, height]
            .iter()
            .all(|v| v.is_finite() && (0. ..=20_000.).contains(v))
            && self.width >= 1.
            && self.height >= 1.
            && self.x + self.width <= width + 1.
            && self.y + self.height <= height + 1.
    }
}
fn account_url(app: &AppHandle, section: &str) -> Result<tauri::Url, String> {
    if !ACCOUNT_SECTIONS.contains(&section) {
        return Err("Unknown account settings page.".into());
    }
    let sign_in = app
        .try_state::<crate::screen::sign_in::SignIn>()
        .ok_or("Account services aren't ready.")?;
    let mut url = sign_in
        .app_url()
        .join("settings")
        .map_err(|_| "The Neb address is invalid.")?;
    url.query_pairs_mut()
        .append_pair("embed", "1")
        .append_pair("section", section);
    Ok(url)
}

/// Window::add_child must be invoked off the command/UI thread. This is a synchronous
/// function dispatched by Tauri's async command annotation, just like the Windows path.
#[tauri::command(async)]
pub fn mac_settings_account_view(
    webview: Webview,
    section: Option<String>,
    frame: Option<ViewFrame>,
) -> Result<(), String> {
    super::require_settings_window(&webview)?;
    let _serial = VIEW_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let app = webview.app_handle();
    let existing = app.get_webview(ACCOUNT_VIEW);
    let Some(section) = section else {
        if let Some(view) = existing {
            view.hide().map_err(|_| "Couldn't hide account settings.")?;
        }
        return Ok(());
    };
    let window = webview.window();
    let scale = window
        .scale_factor()
        .map_err(|_| "The Settings window is unavailable.")?;
    let size = window
        .inner_size()
        .map_err(|_| "The Settings window is unavailable.")?
        .to_logical::<f64>(scale);
    let frame = frame
        .filter(|f| f.fits(size.width, size.height))
        .ok_or("Invalid account view bounds.")?;
    let url = account_url(app, &section)?;
    let position = tauri::LogicalPosition::new(frame.x, frame.y);
    let size = tauri::LogicalSize::new(frame.width, frame.height);
    let failed = |_| "Couldn't open your account settings just now.".to_owned();
    if let Some(view) = existing {
        if view.url().ok().as_ref() != Some(&url) {
            view.navigate(url).map_err(failed)?;
        }
        view.set_position(position).map_err(failed)?;
        view.set_size(size).map_err(failed)?;
        return view.show().map_err(failed);
    }
    let allowed = app
        .try_state::<crate::screen::sign_in::SignIn>()
        .ok_or("Account services aren't ready.")?
        .app_url()
        .clone();
    let builder = tauri::webview::WebviewBuilder::new(ACCOUNT_VIEW, WebviewUrl::External(url))
        .on_navigation(move |target| crate::origin::may_navigate(&allowed, target))
        .on_permission_request(|_, _| tauri::webview::PermissionResponse::Deny)
        .on_new_window(|url, _| {
            if crate::origin::may_open_external_link(&url) {
                tauri::async_runtime::spawn_blocking(move || {
                    crate::origin::open_in_mac_browser(&url)
                });
            }
            tauri::webview::NewWindowResponse::Deny
        });
    window
        .add_child(builder, position, size)
        .map(|_| ())
        .map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn links_accept_only_fixed_local_or_account_pages() {
        for name in LOCAL_PAGES {
            assert_eq!(page_name(Some(name)), Some(*name));
        }
        for name in ACCOUNT_SECTIONS {
            let value = format!("acc-{name}");
            assert_eq!(page_name(Some(&value)), Some(value.as_str()));
        }
        for invalid in [
            "acc-",
            "https://evil.test",
            "acc-voice');alert(1)",
            "../privacy",
            "acc-unknown",
        ] {
            assert_eq!(page_name(Some(invalid)), None);
        }
        assert_eq!(page_name(None), None);
    }
    #[test]
    fn child_view_is_bounded_to_the_settings_viewport() {
        let frame = ViewFrame {
            x: 200.,
            y: 0.,
            width: 640.,
            height: 700.,
        };
        assert!(frame.fits(840., 700.));
        assert!(!frame.fits(600., 700.));
        for value in [-1., f64::NAN, f64::INFINITY, 20_001.] {
            assert!(!ViewFrame { x: value, ..frame }.fits(840., 700.));
        }
        assert!(!ViewFrame { width: 0., ..frame }.fits(840., 700.));
    }
}
