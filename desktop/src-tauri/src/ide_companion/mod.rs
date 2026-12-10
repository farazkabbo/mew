//! Explicit user-invoked IDE edit broker. Prepared text lives only in one wiping RAM slot.
mod deadline;
pub mod protocol;
mod server;
mod transaction;
use crate::screen::{
    mac::{capture_session, pipeline, service_call},
    secret::SecretBytes,
};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};
struct Pending {
    target: pipeline::Target,
    generation: u64,
    account: [u8; 32],
    text: SecretBytes,
    expires: Instant,
    epoch: u64,
}
struct Broker {
    pending: Mutex<Option<Pending>>,
    epoch: AtomicU64,
    clients: std::sync::atomic::AtomicUsize,
    jetbrains_ready: AtomicBool,
    xcode_ready: AtomicBool,
}
pub fn supports(bundle: &str) -> bool {
    crate::browser_companion::auth::editor_identifier(bundle)
}
pub fn setup(app: &AppHandle) -> Result<(), String> {
    let broker = Arc::new(Broker {
        pending: Mutex::new(None),
        epoch: AtomicU64::new(1),
        clients: std::sync::atomic::AtomicUsize::new(0),
        jetbrains_ready: AtomicBool::new(false),
        xcode_ready: AtomicBool::new(false),
    });
    if !app.manage(broker.clone()) {
        return Err("IDE companion already initialized.".into());
    }
    let (jetbrains, xcode) = server::start(app, &broker);
    broker.jetbrains_ready.store(jetbrains, Ordering::Release);
    broker.xcode_ready.store(xcode, Ordering::Release);
    // One bounded janitor replaces one sleeping thread per preparation.
    let weak = Arc::downgrade(&broker);
    let expiry_app = app.clone();
    let janitor = std::thread::Builder::new()
        .name("neb-ide-expiry".into())
        .spawn(move || loop {
            std::thread::park_timeout(Duration::from_millis(250));
            let Some(b) = weak.upgrade() else {
                break;
            };
            let expired = if let Ok(mut pending) = b.pending.lock() {
                let had = pending.is_some();
                expire(&mut pending, Instant::now());
                had && pending.is_none()
            } else {
                false
            };
            if expired {
                crate::mac_shortcut::release_escape(&expiry_app);
            }
        });
    if janitor.is_err() {
        broker.jetbrains_ready.store(false, Ordering::Release);
        broker.xcode_ready.store(false, Ordering::Release);
        return Err("IDE expiry service is unavailable.".into());
    }
    if !jetbrains && !xcode {
        return Err("IDE companion is unavailable.".into());
    }
    Ok(())
}
pub fn cancel(app: &AppHandle) {
    if let Some(b) = app.try_state::<Arc<Broker>>() {
        b.epoch.fetch_add(1, Ordering::AcqRel);
        if let Ok(mut p) = b.pending.lock() {
            *p = None;
        }
    }
    crate::mac_shortcut::release_escape(app);
}
pub fn engaged(app: &AppHandle) -> bool {
    let Some(b) = app.try_state::<Arc<Broker>>() else {
        return false;
    };
    b.clients.load(Ordering::Acquire) > 0
        || b.pending
            .lock()
            .is_ok_and(|p| p.as_ref().is_some_and(|p| Instant::now() < p.expires))
}
fn expire(pending: &mut Option<Pending>, now: Instant) {
    if pending.as_ref().is_some_and(|p| now >= p.expires) {
        *pending = None;
    }
}
fn pending_matches(
    p: &Pending,
    epoch: u64,
    now: Instant,
    generation: u64,
    account: [u8; 32],
) -> bool {
    now < p.expires && p.epoch == epoch && p.generation == generation && p.account == account
}
pub fn has_pending(app: &AppHandle, generation: u64, account: [u8; 32]) -> bool {
    let Some(b) = app.try_state::<Arc<Broker>>() else {
        return false;
    };
    let Ok(slot) = b.pending.lock() else {
        return false;
    };
    slot.as_ref().is_some_and(|p| {
        pending_matches(
            p,
            b.epoch.load(Ordering::Acquire),
            Instant::now(),
            generation,
            account,
        )
    })
}
fn live(app: &AppHandle, b: &Broker, p: &Pending) -> bool {
    let Ok(runtime) = crate::screen::mac::runtime::of(app) else {
        return false;
    };
    let (config, reset) = runtime.snapshot();
    !reset
        && config.is_on()
        && !config.paused
        && config.privacy.let_neb_click
        && config.privacy.show_in_captures
        && runtime.generation.load(Ordering::Acquire) == p.generation
        && Instant::now() < p.expires
        && b.epoch.load(Ordering::Acquire) == p.epoch
        && service_call::credential_stamp(app).ok() == Some(p.account)
        && capture_session::is_target_current(app, &p.target, p.generation)
}
pub fn prepare(
    app: &AppHandle,
    target: &pipeline::Target,
    generation: u64,
    account: [u8; 32],
    text: String,
) -> Result<(), String> {
    let text = SecretBytes::from_vec(text.into_bytes());
    cancel(app);
    let b = app
        .try_state::<Arc<Broker>>()
        .ok_or("IDE companion is unavailable.")?;
    let ready = if target.process.bundle_id == "com.apple.dt.Xcode" {
        &b.xcode_ready
    } else {
        &b.jetbrains_ready
    };
    if !ready.load(Ordering::Acquire) {
        return Err("The IDE companion is not configured. Follow the local IDE companion setup guide first.".into());
    }
    if !supports(&target.process.bundle_id)
        || !std::str::from_utf8(text.as_slice()).is_ok_and(protocol::valid_text)
    {
        return Err("Prepared IDE edit is invalid.".into());
    }
    let p = Pending {
        target: target.clone(),
        generation,
        account,
        text,
        expires: Instant::now() + Duration::from_secs(120),
        epoch: b.epoch.load(Ordering::Acquire),
    };
    if !live(app, &b, &p) {
        return Err("The target or privacy settings changed.".into());
    }
    crate::mac_shortcut::reserve_escape(app)?;
    let installed = (|| {
        let mut slot = b
            .pending
            .lock()
            .map_err(|_| "IDE companion is unavailable.")?;
        // A cancellation between validation and installation must not resurrect a pending edit.
        if b.epoch.load(Ordering::Acquire) != p.epoch {
            return Err("The prepared edit was cancelled.".to_owned());
        }
        *slot = Some(p);
        Ok(())
    })();
    if installed.is_err() {
        crate::mac_shortcut::release_escape(app);
    }
    installed
}
#[cfg(test)]
mod tests {
    use super::*;
    fn pending(now: Instant) -> Pending {
        Pending {
            target: pipeline::Target {
                process: crate::screen::mac::privacy::ProcessIdentity {
                    pid: 42,
                    bundle_id: "com.jetbrains.intellij.ce".into(),
                    launch_time_bits: 1f64.to_bits(),
                },
                window_id: 3,
                quartz_points: crate::screen::mac::target::Rect::new(0., 0., 100., 100.).unwrap(),
            },
            generation: 9,
            account: [1; 32],
            text: SecretBytes::from_vec(b"synthetic".to_vec()),
            expires: now + Duration::from_secs(120),
            epoch: 4,
        }
    }
    #[test]
    fn pending_identity_expiry_replacement_and_single_slot_are_bound() {
        let now = Instant::now();
        let p = pending(now);
        assert!(pending_matches(&p, 4, now, 9, [1; 32]));
        assert!(!pending_matches(&p, 5, now, 9, [1; 32]));
        assert!(!pending_matches(&p, 4, now, 10, [1; 32]));
        assert!(!pending_matches(&p, 4, now, 9, [2; 32]));
        assert!(!pending_matches(&p, 4, p.expires, 9, [1; 32]));
        let mut slot = Some(p);
        expire(&mut slot, now);
        assert!(slot.is_some());
        expire(&mut slot, now + Duration::from_secs(120));
        assert!(slot.is_none());
    }
}
