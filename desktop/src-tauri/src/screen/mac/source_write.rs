//! Explicit source-only writing sends only the student's instruction. No capture/source upload.
use super::{hand::Writing, service_call};
use crate::screen::{protocol::LineSplitter, secret::SecretBytes};
use tauri::AppHandle;

pub(super) fn generate(
    app: &AppHandle,
    account: &[u8; 32],
    request: &str,
    producer: &str,
    current: &dyn Fn() -> bool,
) -> Result<String, String> {
    if !current() || !super::source_access::supported(producer) {
        return Err("Source writing is no longer authorized.".into());
    }
    let label = match producer {
        "app.cyan.markedit" => "markedit.exe",
        "com.panic.Nova" => "nova.exe",
        "org.vim.MacVim" => "macvim.exe",
        _ => return Err("Unsupported source producer.".into()),
    };
    let body = SecretBytes::from_vec(
        serde_json::to_vec(&serde_json::json!({
            "transcript": request,
            "app": label,
            "scope": "window",
            "context": "source_only"
        }))
        .map_err(|_| "Couldn't prepare source writing.")?,
    );
    let mut lines = LineSplitter::default();
    let mut writing = Writing::default();
    let reply = service_call::post_stream_bound(
        app,
        "api/screen/write",
        body.as_slice(),
        account,
        &|| !current(),
        |chunk| {
            if current() {
                for line in lines.push(chunk) {
                    writing.feed(&line);
                }
            }
        },
    );
    if !current() {
        return Err("Source writing was cancelled.".into());
    }
    reply.map_err(|e| e.to_string())?;
    if let Some(line) = lines.finish() {
        writing.feed(&line);
    }
    writing.take_prepared()
}
