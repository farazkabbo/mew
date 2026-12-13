//! Source-only operation authority. This never grants pixels, generic input or browser access.
use super::{app_policy, call_signals, native_apps, pipeline::Target, privacy, runtime, target};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};
use tauri::AppHandle;
unsafe extern "C" {
    fn neb_source_single_window(pid: i32, x: f64, y: f64, width: f64, height: f64) -> i32;
}
pub(crate) fn supported(bundle: &str) -> bool {
    matches!(
        bundle,
        "com.panic.Nova" | "app.cyan.markedit" | "org.vim.MacVim"
    )
}
/// Only the main queue queries AppKit. Existing read approval pins exact signed code.
pub(super) fn authorized_main(app: &AppHandle, expected: &Target) -> bool {
    if !supported(&expected.process.bundle_id) || !privacy::accessibility_trusted() {
        return false;
    }
    let Ok(r) = runtime::of(app) else {
        return false;
    };
    let (c, reset) = r.snapshot();
    if reset
        || !c.is_on()
        || c.paused
        || !c.privacy.let_neb_click
        || !c.privacy.show_in_captures
        || app_policy::blocked_app(&expected.process.bundle_id, &c.privacy.blocked_apps).is_some()
        || privacy::frontmost_process_identity().as_ref() != Some(&expected.process)
    {
        return false;
    }
    let Some(grant) = native_apps::grant(app, &expected.process, false) else {
        return false;
    };
    let identity = target::AppIdentity {
        pid: expected.process.pid,
        bundle_id: Some(expected.process.bundle_id.clone()),
    };
    if !target::frontmost_window_candidate(&identity)
        .is_some_and(|w| w.id == expected.window_id && w.bounds == expected.quartz_points)
    {
        return false;
    }
    let b = expected.quartz_points;
    if unsafe { neb_source_single_window(expected.process.pid, b.x, b.y, b.width, b.height) } != 1 {
        return false;
    }
    if c.privacy.pause_during_calls {
        let signals = call_signals::sample(Instant::now() + Duration::from_millis(100), &|| true);
        if signals.state != call_signals::SignalState::KnownSignalsIdle {
            return false;
        }
    }
    grant.current(app, &expected.process, false)
        && privacy::frontmost_process_identity().as_ref() == Some(&expected.process)
}
fn main<T: Send + 'static>(
    app: &AppHandle,
    task: impl FnOnce(&AppHandle) -> T + Send + 'static,
) -> Option<T> {
    if objc2::MainThreadMarker::new().is_some() {
        return Some(task(app));
    }
    let deadline = Instant::now() + Duration::from_millis(450);
    let (send, receive) = mpsc::sync_channel(1);
    let handle = app.clone();
    app.run_on_main_thread(move || {
        if Instant::now() < deadline {
            let answer = task(&handle);
            if Instant::now() < deadline {
                let _ = send.send(answer);
            }
        }
    })
    .ok()?;
    receive
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .ok()
}
/// Discovery only; caller must establish authorized source access before any operation.
pub(super) fn candidate(app: &AppHandle) -> Option<Target> {
    main(app, |_| {
        let process = privacy::frontmost_process_identity()?;
        if !supported(&process.bundle_id) {
            return None;
        }
        let identity = target::AppIdentity {
            pid: process.pid,
            bundle_id: Some(process.bundle_id.clone()),
        };
        let window = target::frontmost_window_candidate(&identity)?;
        Some(Target {
            process,
            window_id: window.id,
            quartz_points: window.bounds,
        })
    })
    .flatten()
}
pub(crate) fn current(app: &AppHandle, target: &Target) -> bool {
    let target = target.clone();
    main(app, move |app| authorized_main(app, &target)).unwrap_or(false)
}
/// Nova's per-workspace runtime must identify the actual focused native document, not just an app.
pub(crate) fn document_matches(app: &AppHandle, target: &Target, document: &str) -> bool {
    if target.process.bundle_id != "com.panic.Nova" {
        return true;
    }
    let target = target.clone();
    let expected = document.to_owned();
    main(app, move |app| {
        if !authorized_main(app, &target) {
            return false;
        }
        unsafe extern "C" {
            fn neb_source_document(pid: i32, output: *mut u8, capacity: i32) -> i32;
        }
        let mut bytes = [0u8; 4096];
        let length = unsafe {
            neb_source_document(target.process.pid, bytes.as_mut_ptr(), bytes.len() as i32)
        };
        let found = if length > 0 && (length as usize) < bytes.len() {
            std::str::from_utf8(&bytes[..length as usize])
                .ok()
                .and_then(|value| {
                    let url = reqwest::Url::parse(value).ok()?;
                    if url.scheme() != "file"
                        || url
                            .host_str()
                            .is_some_and(|h| !h.is_empty() && h != "localhost")
                    {
                        return None;
                    }
                    let path = url.to_file_path().ok()?.canonicalize().ok()?;
                    if !path.is_file() {
                        return None;
                    }
                    let value = path.to_str()?;
                    document_id(value)
                })
        } else {
            None
        };
        crate::screen::secret::wipe(&mut bytes);
        found.as_deref() == Some(expected.as_str()) && authorized_main(app, &target)
    })
    .unwrap_or(false)
}
fn document_id(path: &str) -> Option<String> {
    use sha2::{Digest, Sha256};
    if !(path.starts_with("/Users/") || path.starts_with("/Volumes/"))
        || path.chars().any(char::is_control)
        || path.len() > 2048
    {
        return None;
    }
    let mut hash = Sha256::new();
    hash.update(b"neb:nova-source:v1\0");
    hash.update(path.as_bytes());
    let hex = format!("{:x}", hash.finalize());
    Some(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_producers_are_exact_and_do_not_include_generic_web_or_terminal_apps() {
        for bundle in ["com.panic.Nova", "app.cyan.markedit", "org.vim.MacVim"] {
            assert!(supported(bundle));
        }
        for bundle in [
            "com.panic.nova",
            "com.panic.NovaExtensionService",
            "com.apple.Terminal",
            "com.google.Chrome",
            "app.other.editor",
        ] {
            assert!(!supported(bundle));
        }
    }
}
