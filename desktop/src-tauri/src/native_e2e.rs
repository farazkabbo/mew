//! Explicit debug-only native UI harness. It never enters the installed app's setup path.
//! Real Settings HTML/IPC/runtime and WKWebView/CSP are exercised with private synthetic data.
use crate::screen::mac::{preview_request, runtime, settings};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::PathBuf,
    sync::atomic::Ordering,
};
use tauri::{
    ipc::CapabilityBuilder, AppHandle, Manager, Webview, WebviewUrl, WebviewWindowBuilder,
};

const CONTROL: &str = "native-e2e-control";
const DENIED: &str = "native-e2e-denied";
const IDENTIFIER: &str = "app.mew.desktop.e2e";
const IMAGE_PATH: &str = "/synthetic-fixture/pixel.png";
// Generated, opaque 1x1 PNG. No acquisition, real pixels, account or draft are involved.
const PIXEL: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 4, 0,
    0, 0, 181, 28, 12, 2, 0, 0, 0, 11, 73, 68, 65, 84, 120, 156, 99, 248, 255, 31, 0, 3, 0, 1, 255,
    252, 37, 220, 81, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

struct Profile(PathBuf);
/// Only the harness's synthetic loopback server; never the owner's configured app origin.
pub(crate) struct AccountOrigin(pub tauri::Url);

fn private_profile() -> Result<Profile, String> {
    unsafe extern "C" {
        fn geteuid() -> u32;
    }
    let path = PathBuf::from(
        std::env::var_os("NEB_NATIVE_E2E_DIR")
            .ok_or("Native tests require an explicit private profile.")?,
    );
    let meta = fs::symlink_metadata(&path).map_err(|_| "Native test profile is missing.")?;
    let parent = std::env::temp_dir()
        .canonicalize()
        .map_err(|_| "Temporary directory is unavailable.")?;
    if !meta.is_dir()
        || meta.permissions().mode() & 0o777 != 0o700
        || meta.uid() != unsafe { geteuid() }
        || path.canonicalize().ok().as_ref() != Some(&path)
        || path.parent() != Some(parent.as_path())
        || !path
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.starts_with("neb-native-e2e-"))
    {
        return Err("Native tests refuse an unisolated profile.".into());
    }
    Ok(Profile(path))
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    Inspect,
    Cancel,
    OpenSettings,
    CloseSettings,
    SelectSettings { page: String },
    ResizeSettings { compact: bool },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AccountView {
    title: String,
    hidden: bool,
    width: f64,
    window_width: f64,
    parent_width: f64,
    parent_document: serde_json::Value,
    local_settings_denied: bool,
}

fn account_view(app: &AppHandle) -> Result<Option<AccountView>, String> {
    let Some(view) = app.get_webview(settings::account::ACCOUNT_VIEW) else {
        return Ok(None);
    };
    let local_settings_denied = settings::require_settings_window(&view).is_err();
    let scale = view
        .window()
        .scale_factor()
        .map_err(|_| "Test window is unavailable.")?;
    let window_width = view
        .window()
        .inner_size()
        .map_err(|_| "Test window is unavailable.")?
        .to_logical::<f64>(scale)
        .width;
    let parent_width = app
        .get_webview(settings::SETTINGS_WINDOW)
        .ok_or("Test Settings is closed.")?
        .size()
        .map_err(|_| "Test Settings is unavailable.")?
        .to_logical::<f64>(scale)
        .width;
    let (send, receive) = std::sync::mpsc::channel();
    app.get_webview(settings::SETTINGS_WINDOW)
        .ok_or("Test Settings is closed.")?
        .eval_with_callback("({ width: innerWidth, frame: (() => { const r = document.getElementById('settings-content').getBoundingClientRect(); return {x:r.x,y:r.y,width:r.width,height:r.height}; })(), message: document.getElementById('account-loading').textContent })", move |value| { let _ = send.send(value); })
        .map_err(|_| "Couldn't inspect the bundled Settings document.")?;
    let parent_document = receive
        .recv_timeout(std::time::Duration::from_secs(5))
        .map_err(|_| "Bundled Settings document did not respond.")?;
    let parent_document =
        serde_json::from_str(&parent_document).map_err(|_| "Invalid Settings inspection.")?;
    let (send, receive) = std::sync::mpsc::channel();
    view.with_webview(move |platform| {
        // Tauri invokes this on the UI thread while the actual WKWebView is alive.
        let native = unsafe { &*platform.inner().cast::<objc2_web_kit::WKWebView>() };
        let _ = send.send(AccountView {
            // SAFETY: `with_webview` supplies a live WKWebView on its UI thread.
            title: unsafe { native.title() }
                .map(|title| title.to_string())
                .unwrap_or_default(),
            hidden: native.isHidden(),
            width: native.frame().size.width,
            window_width,
            parent_width,
            parent_document,
            local_settings_denied,
        });
    })
    .map_err(|_| "Couldn't inspect the synthetic account view.")?;
    receive
        .recv_timeout(std::time::Duration::from_secs(5))
        .map(Some)
        .map_err(|_| "Synthetic account view did not respond.".into())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct View {
    generation: u64,
    settings_open: bool,
    identifier: String,
    profile: String,
    account_service_absent: bool,
    account_url: Option<String>,
    account: Option<AccountView>,
}

#[tauri::command(async)]
fn native_e2e_control(window: Webview, action: Action) -> Result<View, String> {
    if window.label() != CONTROL
        || window.window().label() != CONTROL
        || !window.url().is_ok_and(|url| {
            crate::screen::is_local_page(&url, None)
                && matches!(url.path(), "" | "/" | "/index.html")
        })
    {
        return Err("Not allowed.".into());
    }
    let app = window.app_handle();
    let inspect_account = matches!(action, Action::Inspect);
    match action {
        Action::Inspect => {}
        Action::Cancel => runtime::cancel(app),
        Action::OpenSettings => settings::open(app)?,
        Action::CloseSettings => {
            if let Some(settings) = app.get_window(settings::SETTINGS_WINDOW) {
                settings
                    .close()
                    .map_err(|_| "Couldn't close test settings.")?;
            }
        }
        Action::SelectSettings { page } => {
            let page = settings::account::page_name(Some(&page)).ok_or("Unknown Settings page.")?;
            app.get_webview(settings::SETTINGS_WINDOW)
                .ok_or("Test Settings is closed.")?
                .eval(format!("window.showSettingsPage('{page}');"))
                .map_err(|_| "Couldn't select the test Settings page.")?;
        }
        Action::ResizeSettings { compact } => {
            let size = if compact { (640., 520.) } else { (1040., 780.) };
            app.get_window(settings::SETTINGS_WINDOW)
                .ok_or("Test Settings is closed.")?
                .set_size(tauri::LogicalSize::new(size.0, size.1))
                .map_err(|_| "Couldn't resize test Settings.")?;
        }
    }
    Ok(View {
        generation: runtime::of(app)?.generation.load(Ordering::Acquire),
        settings_open: app.get_window(settings::SETTINGS_WINDOW).is_some(),
        identifier: app.config().identifier.clone(),
        profile: app.state::<Profile>().0.to_string_lossy().into_owned(),
        account_service_absent: app.try_state::<crate::screen::sign_in::SignIn>().is_none(),
        account_url: app
            .get_webview(settings::account::ACCOUNT_VIEW)
            .and_then(|view| view.url().ok())
            .map(|url| url.to_string()),
        account: if inspect_account {
            account_view(app)?
        } else {
            None
        },
    })
}

fn fixture_response(
    context: tauri::UriSchemeContext<'_, tauri::Wry>,
    request: tauri::http::Request<Vec<u8>>,
) -> tauri::http::Response<Vec<u8>> {
    let scheme = request.uri().scheme_str().unwrap_or_default();
    let permitted = context.webview_label() == CONTROL
        && preview_request::allowed(request.method(), request.uri(), scheme)
        && request.uri().path() == IMAGE_PATH;
    tauri::http::Response::builder()
        .status(if permitted { 200 } else { 404 })
        .header("Content-Type", "image/png")
        .header("Cache-Control", "no-store")
        .body(if permitted {
            PIXEL.to_vec()
        } else {
            Vec::new()
        })
        .expect("fixed test response")
}

fn test_window(app: &AppHandle, label: &str, page: &str) -> tauri::Result<()> {
    let expected = format!("/{page}");
    WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()))
        .title("Neb · isolated native test")
        .inner_size(900., 700.)
        .incognito(true)
        .on_navigation(move |url| {
            crate::screen::is_local_page(url, None)
                && (url.path() == expected
                    || (expected == "/index.html" && matches!(url.path(), "" | "/")))
        })
        .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
        .build()?;
    Ok(())
}

pub(crate) fn run() {
    let profile = private_profile().unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(2)
    });
    let port: u16 = std::env::var("TAURI_WEBDRIVER_PORT")
        .ok()
        .and_then(|port| port.parse().ok())
        .filter(|port| *port != 0)
        .unwrap_or_else(|| {
            eprintln!("Native tests require an explicit loopback driver port.");
            std::process::exit(2)
        });
    let account_port: u16 = std::env::var("NEB_NATIVE_E2E_ACCOUNT_PORT")
        .ok()
        .and_then(|port| port.parse().ok())
        .filter(|port| *port != 0)
        .unwrap_or_else(|| {
            eprintln!("Native tests require an explicit synthetic account port.");
            std::process::exit(2)
        });
    let account_origin = AccountOrigin(
        tauri::Url::parse(&format!("http://127.0.0.1:{account_port}/"))
            .expect("fixed synthetic loopback origin"),
    );
    let mut context = crate::desktop_context();
    assert_eq!(context.config().identifier, IDENTIFIER);
    // Consume the actual Mac CSP instead of maintaining a permissive test-only copy.
    let mac: serde_json::Value =
        serde_json::from_str(include_str!("../tauri.macos.conf.json")).expect("Mac configuration");
    context.config_mut().app.security.csp =
        Some(serde_json::from_value(mac["app"]["security"]["csp"].clone()).expect("Mac CSP"));
    tauri::Builder::default()
        .plugin(tauri_plugin_wdio_webdriver::init_with_port(port))
        .manage(profile)
        .manage(account_origin)
        .invoke_handler(tauri::generate_handler![
            native_e2e_control,
            settings::mac_settings_status,
            settings::mac_settings_update,
            settings::account::mac_settings_account_view
        ])
        .register_uri_scheme_protocol("mewclip", fixture_response)
        .register_uri_scheme_protocol("mewhandoff", fixture_response)
        .setup(|app| {
            let handle = app.handle();
            let path = crate::screen::config::path_in(&handle.state::<Profile>().0);
            runtime::setup_native_e2e(handle, path).map_err(std::io::Error::other)?;
            handle.add_capability(
                CapabilityBuilder::new("native-test-controller")
                    .local(true)
                    .webview(CONTROL)
                    .permission("allow-native-e2e-control"),
            )?;
            handle.add_capability(
                CapabilityBuilder::new("native-test-settings")
                    .local(true)
                    .webview(settings::SETTINGS_WINDOW)
                    .permission("allow-mac-settings-status")
                    .permission("allow-mac-settings-account-view")
                    .permission("allow-mac-settings-update"),
            )?;
            test_window(handle, CONTROL, "index.html")?;
            test_window(handle, DENIED, "mac-screen-settings.html")?;
            settings::open(handle).map_err(std::io::Error::other)?;
            Ok(())
        })
        .run(context)
        .expect("isolated native test application");
}
