//! Consent for one current producer excerpt. The AppKit prompt receives only approved preview
//! data in process. The original producer owns the source snapshot across the bounded dialog.
use super::{pipeline::Target, source_access};
use crate::screen::secret::SecretBytes;
use std::{
    ffi::c_void,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, OnceLock,
    },
    time::{Duration, Instant},
};
use tauri::AppHandle;

const TIMEOUT: Duration = Duration::from_secs(30);
const REFUSED: &str = "Sharing was cancelled or the selected source changed.";

unsafe extern "C" {
    fn neb_source_consent_open(token: u64, pid: i32, launch: f64, timeout_ms: u32) -> bool;
    fn neb_source_consent_present(
        token: u64,
        bytes: *const u8,
        length: usize,
        live: unsafe extern "C" fn(*const c_void) -> bool,
        context: *const c_void,
    ) -> bool;
    fn neb_source_consent_finish(token: u64) -> bool;
    fn neb_source_consent_cancel(token: u64);
}

fn valid_excerpt(excerpt: &str) -> bool {
    static UNSAFE_DISPLAY: OnceLock<regex::Regex> = OnceLock::new();
    !excerpt.trim().is_empty()
        && excerpt.len() <= 6000
        && excerpt.encode_utf16().count() <= 2000
        && !UNSAFE_DISPLAY
            .get_or_init(|| {
                regex::Regex::new(r"[\p{Cc}\p{Cf}&&[^\n\t]]")
                    .expect("valid excerpt display pattern")
            })
            .is_match(excerpt)
}

struct Consent {
    app: AppHandle,
    token: u64,
    deadline: Instant,
    live: Arc<AtomicBool>,
}

impl Drop for Consent {
    fn drop(&mut self) {
        self.live.store(false, Ordering::Release);
        let token = self.token;
        let _ = self.app.run_on_main_thread(move || {
            // Only this nonce can dismiss its owned dialog.
            unsafe { neb_source_consent_cancel(token) }
        });
    }
}

impl Consent {
    fn main(
        &self,
        current: &dyn Fn() -> bool,
        operation: impl FnOnce(u64, &Arc<AtomicBool>) -> bool + Send + 'static,
    ) -> Result<(), String> {
        if !current() || Instant::now() >= self.deadline {
            return Err(REFUSED.into());
        }
        let (send, receive) = mpsc::sync_channel(1);
        let (token, deadline) = (self.token, self.deadline);
        let live = self.live.clone();
        self.app
            .run_on_main_thread(move || {
                if live.load(Ordering::Acquire) && Instant::now() < deadline {
                    let result = operation(token, &live);
                    let _ = send.send(result);
                }
            })
            .map_err(|_| REFUSED)?;
        while current() && Instant::now() < deadline {
            let wait = deadline
                .saturating_duration_since(Instant::now())
                .min(Duration::from_millis(25));
            match receive.recv_timeout(wait) {
                Ok(true) if current() && Instant::now() < deadline => return Ok(()),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                _ => break,
            }
        }
        Err(REFUSED.into())
    }
}

unsafe extern "C" fn present_is_current(context: *const c_void) -> bool {
    // The synchronous SDK call holds its Arc until the prompt and its timer are finished.
    unsafe { &*context.cast::<AtomicBool>() }.load(Ordering::Acquire)
}

/// Installs the activation/window observer before arming and keeps it through resume. The
/// callbacks run on the caller's worker so producer IPC can still dispatch to the main thread.
pub(crate) fn confirm(
    app: &AppHandle,
    target: &Target,
    excerpt: &str,
    current: &dyn Fn() -> bool,
    arm: &dyn Fn() -> Result<(), String>,
    resume: &dyn Fn() -> Result<(), String>,
) -> Result<(), String> {
    if objc2::MainThreadMarker::new().is_some()
        || !valid_excerpt(excerpt)
        || !current()
        || !source_access::current(app, target)
    {
        return Err(REFUSED.into());
    }
    let mut random = [0; 8];
    getrandom::fill(&mut random).map_err(|_| REFUSED)?;
    let token = u64::from_ne_bytes(random);
    let consent = Consent {
        app: app.clone(),
        token,
        deadline: Instant::now() + TIMEOUT,
        live: Arc::new(AtomicBool::new(true)),
    };
    let pid = target.process.pid;
    let launch = f64::from_bits(target.process.launch_time_bits);
    let deadline = consent.deadline;
    consent.main(current, move |token, _| {
        let remaining = deadline.saturating_duration_since(Instant::now());
        unsafe { neb_source_consent_open(token, pid, launch, remaining.as_millis() as u32) }
    })?;
    arm()?;
    if !source_access::current(app, target) {
        return Err(REFUSED.into());
    }
    let preview = SecretBytes::from_vec(excerpt.as_bytes().to_vec());
    consent.main(current, move |token, live| {
        // The bytes remain valid throughout the synchronous call.
        unsafe {
            neb_source_consent_present(
                token,
                preview.as_slice().as_ptr(),
                preview.len(),
                present_is_current,
                Arc::as_ptr(live).cast(),
            )
        }
    })?;
    if !source_access::current(app, target) {
        return Err(REFUSED.into());
    }
    resume()?;
    if !source_access::current(app, target) {
        return Err(REFUSED.into());
    }
    consent.main(current, |token, _| unsafe {
        neb_source_consent_finish(token)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excerpt_requires_displayable_exact_content_with_a_utf16_bound() {
        for valid in ["a\tb\nc", "🪐", &"🪐".repeat(1000)] {
            assert!(valid_excerpt(valid));
        }
        for invalid in [
            "",
            " \t\n",
            "a\u{001b}b",
            "a\u{0085}b",
            "a\u{202e}b",
            "a\u{200d}b",
            &"🪐".repeat(1001),
        ] {
            assert!(!valid_excerpt(invalid));
        }
    }
}
