//! Hosted account pages inside the local Settings window. The remote child gets no native
//! capability; only the exact bundled parent may create, position or hide this view.
use serde::Deserialize;
use std::sync::{Arc, Mutex};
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
type Navigation = Arc<Mutex<AccountNavigation>>;
// Commands serialize creation/placement; page-load callbacks use only the per-view state.
// A reopened window gets fresh state, so an old callback cannot reveal its replacement.
static VIEW_LOCK: Mutex<Option<Navigation>> = Mutex::new(None);

#[derive(Default)]
struct AccountNavigation {
    requested: Option<tauri::Url>,
    ready: bool,
}
impl AccountNavigation {
    fn select(&mut self, url: tauri::Url) {
        self.requested = Some(url);
        self.ready = false;
    }

    fn hide(&mut self) {
        self.requested = None;
        self.ready = false;
    }

    fn finished(&mut self, loaded: &tauri::Url) -> bool {
        self.ready = self.requested.as_ref().is_some_and(|requested| {
            if loaded.origin() != requested.origin() {
                // Preserve the existing Clerk sign-in/refresh navigation policy.
                return crate::origin::may_navigate(requested, loaded);
            }
            if loaded.path() != requested.path() {
                return ["/sign-in", "/sign-up"].iter().any(|path| {
                    loaded.path() == *path || loaded.path().starts_with(&format!("{path}/"))
                });
            }
            ["section", "embed"].iter().all(|key| {
                loaded
                    .query_pairs()
                    .filter(|(name, _)| name == key)
                    .eq(requested.query_pairs().filter(|(name, _)| name == key))
            })
        });
        self.ready
    }
}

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
fn account_origin(app: &AppHandle) -> Result<tauri::Url, String> {
    #[cfg(all(feature = "native-e2e", debug_assertions))]
    {
        app.try_state::<crate::native_e2e::AccountOrigin>()
            .map(|origin| origin.0.clone())
            .ok_or("Synthetic account origin isn't configured.".into())
    }
    #[cfg(not(all(feature = "native-e2e", debug_assertions)))]
    {
        app.try_state::<crate::screen::sign_in::SignIn>()
            .map(|sign_in| sign_in.app_url().clone())
            .ok_or("Account services aren't ready.".into())
    }
}
fn account_url(app: &AppHandle, section: &str) -> Result<tauri::Url, String> {
    if !ACCOUNT_SECTIONS.contains(&section) {
        return Err("Unknown account settings page.".into());
    }
    let mut url = account_origin(app)?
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
    navigate: Option<bool>,
) -> Result<(), String> {
    super::require_settings_window(&webview)?;
    let mut current = VIEW_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let app = webview.app_handle();
    let existing = app.get_webview(ACCOUNT_VIEW);
    let Some(section) = section else {
        if let Some(state) = current.as_ref() {
            state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .hide();
        }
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
        let state =
            current.get_or_insert_with(|| Arc::new(Mutex::new(AccountNavigation::default())));
        // The committed native URL can still describe A while B is loading. Always
        // honor an explicit selection, including A -> B -> A. Placement alone never reloads.
        let (load, ready) = {
            let mut state = state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let load = navigate.unwrap_or(true) || state.requested.as_ref() != Some(&url);
            if load {
                state.select(url.clone());
            }
            (load, state.ready)
        };
        if load {
            view.hide().map_err(failed)?;
            view.navigate(url).map_err(failed)?;
        }
        view.set_position(position).map_err(failed)?;
        view.set_size(size).map_err(failed)?;
        if ready {
            view.show().map_err(failed)?;
        }
        return Ok(());
    }
    let mut navigation = AccountNavigation::default();
    navigation.select(url.clone());
    let state = Arc::new(Mutex::new(navigation));
    *current = Some(state.clone());
    let allowed = account_origin(app)?;
    let builder = tauri::webview::WebviewBuilder::new(ACCOUNT_VIEW, WebviewUrl::External(url))
        .on_page_load(move |view, payload| {
            if payload.event() != tauri::webview::PageLoadEvent::Finished
                || view.url().ok().as_ref() != Some(payload.url())
            {
                return;
            }
            let ready = state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .finished(payload.url());
            if ready {
                let _ = view.show();
            } else {
                let _ = view.hide();
            }
        })
        .on_navigation(move |target| {
            #[cfg(all(feature = "native-e2e", debug_assertions))]
            {
                target.origin() == allowed.origin()
            }
            #[cfg(not(all(feature = "native-e2e", debug_assertions)))]
            {
                crate::origin::may_navigate(&allowed, target)
            }
        })
        .on_permission_request(|_, _| tauri::webview::PermissionResponse::Deny)
        .on_new_window(|url, _| {
            #[cfg(all(feature = "native-e2e", debug_assertions))]
            let _ = url;
            #[cfg(not(all(feature = "native-e2e", debug_assertions)))]
            if crate::origin::may_open_external_link(&url) {
                tauri::async_runtime::spawn_blocking(move || {
                    crate::origin::open_in_mac_browser(&url)
                });
            }
            tauri::webview::NewWindowResponse::Deny
        });
    #[cfg(all(feature = "native-e2e", debug_assertions))]
    let builder = builder.incognito(true);
    window
        .add_child(builder, position, size)
        .map(|_| ())
        .map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn section(name: &str) -> tauri::Url {
        tauri::Url::parse(&format!(
            "https://neb.example/settings?embed=1&section={name}"
        ))
        .unwrap()
    }

    #[test]
    fn only_the_selected_document_can_become_ready() {
        let mut state = AccountNavigation::default();
        state.select(section("about"));
        assert!(state.finished(&section("about")));
        state.select(section("devices"));
        assert!(!state.ready);
        assert!(!state.finished(&section("about")));
        state.select(section("about"));
        assert!(!state.finished(&section("devices")));
        assert!(state.finished(&section("about")));
        state.hide();
        assert!(!state.finished(&section("about")));
    }

    #[test]
    fn authentication_refresh_keeps_its_existing_navigation_boundary() {
        let mut state = AccountNavigation::default();
        state.select(section("about"));
        for url in [
            "https://neb.example/settings?section=about&embed=1&__clerk_status=verified",
            "https://neb.example/sign-in",
            "https://neb.example/sign-up/verify-email-address",
            "https://clerk.neb.example/v1/client/handshake",
        ] {
            assert!(state.finished(&tauri::Url::parse(url).unwrap()), "{url}");
        }
        for url in [
            "https://neb.example/settings?section=voice&embed=1",
            "https://neb.example/settings?section=about&section=devices&embed=1",
            "https://neb.example/settings?section=about",
            "https://neb.example/notebook",
            "https://evil.example/settings?section=about&embed=1",
            "http://clerk.neb.example/sign-in",
        ] {
            assert!(!state.finished(&tauri::Url::parse(url).unwrap()), "{url}");
        }
    }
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
