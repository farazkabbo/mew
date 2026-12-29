//! Fixed producer-owned source edits and explicitly requested selection excerpts.
use super::{app_policy, capture_session, native_apps, pipeline::Target, privacy, runtime, target};
use crate::screen::secret::SecretBytes;
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};
use tauri::AppHandle;

const SOURCE: &str = include_str!("../../../../../ide-companion/markedit/source.js");
const BRIDGE: &str = include_str!("../../../../../ide-companion/markedit/bridge.js");
const REFUSED: &str = "MarkEdit's local source, focus or approval changed. Leave one writable local document and window open, then try again.";
const UNCERTAIN: &str = "The MarkEdit edit could not be confirmed. Inspect the document and use MarkEdit Undo if needed; this edit will not be retried.";
const TIMEOUT: Duration = Duration::from_secs(5);
const MAX_REPLY: u64 = 1024;
const MAX_EXCERPT_REPLY: u64 = 16_384;

/// Non-cloneable local ownership. Debug intentionally omits opaque source identifiers.
pub(crate) struct Snapshot {
    target: Target,
    grant: native_apps::Grant,
    token: SecretBytes,
    file: String,
    revision: String,
    start: u32,
    end: u32,
    length: u32,
    expires: Instant,
}
impl Snapshot {
    pub(crate) fn is_insertion(&self) -> bool {
        self.start == self.end
    }
}
impl std::fmt::Debug for Snapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MarkEditSourceSnapshot")
            .finish_non_exhaustive()
    }
}

#[derive(Deserialize)]
#[serde(tag = "status", rename_all = "camelCase", deny_unknown_fields)]
enum Reply {
    Ready {
        token: String,
        file: String,
        revision: String,
        start: u32,
        end: u32,
        length: u32,
        #[serde(default)]
        selected: Option<String>,
    },
    Armed {},
    Current {},
    Applied {},
    Refused {},
    Uncertain {},
}

#[derive(Serialize)]
struct Operation<'a> {
    operation: &'static str,
    token: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<&'a str>,
}
#[derive(Serialize)]
struct Bounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}
#[derive(Serialize)]
struct NativeTarget<'a> {
    bundle: &'a str,
    pid: i32,
    launch: f64,
    window: u32,
    bounds: Bounds,
}
#[derive(Serialize)]
struct Wire<'a> {
    source: &'static str,
    target: NativeTarget<'a>,
    request: Operation<'a>,
}

pub(crate) fn supports(bundle: &str) -> bool {
    bundle == "app.cyan.markedit"
}
fn hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn metadata_valid(
    token: &str,
    file: &str,
    revision: &str,
    start: u32,
    end: u32,
    length: u32,
) -> bool {
    hex(token, 32)
        && hex(file, 64)
        && hex(revision, 64)
        && start <= end
        && end <= length
        && length <= 4_000_000
}
fn one_window(expected: &Target, windows: &[target::WindowSnapshot]) -> bool {
    let mut eligible = windows
        .iter()
        .filter(|w| w.pid == expected.process.pid && w.layer == 0);
    eligible
        .next()
        .is_some_and(|w| w.id == expected.window_id && w.bounds == expected.quartz_points)
        && eligible.next().is_none()
}
/// Main-queue metadata only. A read grant authorizes this source proof, never pixels or AX input.
fn native_current_main(
    app: &AppHandle,
    expected: &Target,
    grant: Option<&native_apps::Grant>,
) -> bool {
    if !supports(&expected.process.bundle_id) || !privacy::accessibility_trusted() {
        return false;
    }
    let Ok(runtime) = runtime::of(app) else {
        return false;
    };
    let (config, reset) = runtime.snapshot();
    if reset
        || !config.is_on()
        || config.paused
        || !config.privacy.let_neb_click
        || !config.privacy.show_in_captures
        || app_policy::blocked_app(&expected.process.bundle_id, &config.privacy.blocked_apps)
            .is_some()
        || privacy::frontmost_process_identity().as_ref() != Some(&expected.process)
    {
        return false;
    }
    let approved = grant.map_or_else(
        || native_apps::grant(app, &expected.process, false).is_some(),
        |grant| grant.current(app, &expected.process, false),
    );
    if !approved {
        return false;
    }
    let identity = target::AppIdentity {
        pid: expected.process.pid,
        bundle_id: Some(expected.process.bundle_id.clone()),
    };
    target::frontmost_window_candidate(&identity)
        .is_some_and(|w| w.id == expected.window_id && w.bounds == expected.quartz_points)
        && target::visible_windows().is_some_and(|windows| one_window(expected, &windows))
        && capture_session::binding::focused_window_matches(
            expected.process.pid,
            expected.quartz_points,
        )
        && privacy::frontmost_process_identity().as_ref() == Some(&expected.process)
}
fn native_current(app: &AppHandle, expected: &Target, grant: Option<&native_apps::Grant>) -> bool {
    if objc2::MainThreadMarker::new().is_some() {
        return native_current_main(app, expected, grant);
    }
    let app = app.clone();
    let expected = expected.clone();
    let grant = grant.cloned();
    let deadline = Instant::now() + Duration::from_millis(450);
    let (send, receive) = mpsc::sync_channel(1);
    let handle = app.clone();
    if app
        .run_on_main_thread(move || {
            if Instant::now() >= deadline {
                return;
            }
            let result = native_current_main(&handle, &expected, grant.as_ref());
            let _ = send.send(result && Instant::now() < deadline);
        })
        .is_err()
    {
        return false;
    }
    receive
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .unwrap_or(false)
}

/// The fixed script lives in argv; user replacement and opaque identifiers travel only on stdin.
fn exchange(
    app: &AppHandle,
    target: &Target,
    grant: Option<&native_apps::Grant>,
    request: Operation<'_>,
    valid: &dyn Fn() -> bool,
) -> Result<Reply, String> {
    if objc2::MainThreadMarker::new().is_some()
        || !valid()
        || !native_current(app, target, grant)
        || !valid()
    {
        return Err(REFUSED.into());
    }
    let bounds = target.quartz_points;
    let max_reply = if request.operation == "snapshotSelection" {
        MAX_EXCERPT_REPLY
    } else {
        MAX_REPLY
    };
    let input = Wire {
        source: SOURCE,
        target: NativeTarget {
            bundle: &target.process.bundle_id,
            pid: target.process.pid,
            launch: f64::from_bits(target.process.launch_time_bits) + 978_307_200.0,
            window: target.window_id,
            bounds: Bounds {
                x: bounds.x,
                y: bounds.y,
                width: bounds.width,
                height: bounds.height,
            },
        },
        request,
    };
    let bytes = SecretBytes::from_vec(serde_json::to_vec(&input).map_err(|_| REFUSED)?);
    if bytes.as_slice().len() > 131_072 || !valid() {
        return Err(REFUSED.into());
    }
    let mut child = Command::new("/usr/bin/osascript")
        .args(["-l", "JavaScript", "-e", BRIDGE])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| REFUSED)?;
    let Some(mut stdin) = child.stdin.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(REFUSED.into());
    };
    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(REFUSED.into());
    };
    let (write_send, write_receive) = mpsc::sync_channel(1);
    let writer = std::thread::Builder::new()
        .name("neb-markedit-write".into())
        .spawn(move || {
            let ok = stdin.write_all(bytes.as_slice()).is_ok();
            drop(stdin);
            let _ = write_send.send(ok);
        });
    let (read_send, read_receive) = mpsc::sync_channel(1);
    let reader = std::thread::Builder::new()
        .name("neb-markedit-read".into())
        .spawn(move || {
            let mut bytes = Vec::new();
            let ok = stdout.take(max_reply + 1).read_to_end(&mut bytes).is_ok();
            let bytes = SecretBytes::from_vec(bytes);
            let _ = read_send.send((ok, bytes));
        });
    if writer.is_err() || reader.is_err() {
        let _ = child.kill();
        let _ = child.wait();
        return Err(UNCERTAIN.into());
    }
    let deadline = Instant::now() + TIMEOUT;
    let finished = loop {
        if !valid() || Instant::now() >= deadline {
            break None;
        }
        match child.try_wait() {
            Ok(Some(exit)) => break Some(exit.success()),
            Ok(None) => std::thread::sleep(Duration::from_millis(15)),
            Err(_) => break None,
        }
    };
    if finished != Some(true) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(UNCERTAIN.into());
    }
    let _ = child.wait();
    let left = || deadline.saturating_duration_since(Instant::now());
    let (read, output) = read_receive.recv_timeout(left()).map_err(|_| UNCERTAIN)?;
    let wrote = write_receive.recv_timeout(left()).map_err(|_| UNCERTAIN)?;
    if !read
        || !wrote
        || output.as_slice().len() > max_reply as usize
        || !valid()
        || !native_current(app, target, grant)
        || !valid()
    {
        return Err(UNCERTAIN.into());
    }
    serde_json::from_slice(output.as_slice()).map_err(|_| UNCERTAIN.into())
}

pub(crate) fn snapshot(
    app: &AppHandle,
    target: &Target,
    valid: &dyn Fn() -> bool,
) -> Result<Snapshot, String> {
    snapshot_impl(app, target, false, valid).map(|(snapshot, _)| snapshot)
}
pub(super) fn selection(
    app: &AppHandle,
    target: &Target,
    valid: &dyn Fn() -> bool,
) -> Result<(Snapshot, SecretBytes), String> {
    let (snapshot, selected) = snapshot_impl(app, target, true, valid)?;
    Ok((snapshot, selected.ok_or(REFUSED)?))
}
fn snapshot_impl(
    app: &AppHandle,
    target: &Target,
    with_excerpt: bool,
    valid: &dyn Fn() -> bool,
) -> Result<(Snapshot, Option<SecretBytes>), String> {
    if !supports(&target.process.bundle_id) || !valid() {
        return Err(REFUSED.into());
    }
    let grant = native_apps::grant(app, &target.process, false).ok_or(REFUSED)?;
    let mut random = [0u8; 16];
    getrandom::fill(&mut random).map_err(|_| REFUSED)?;
    let expected_token: String = random.iter().map(|v| format!("{v:02x}")).collect();
    let started = Instant::now();
    let reply = exchange(
        app,
        target,
        Some(&grant),
        Operation {
            operation: if with_excerpt {
                "snapshotSelection"
            } else {
                "snapshot"
            },
            token: &expected_token,
            file: None,
            text: None,
        },
        valid,
    )?;
    let Reply::Ready {
        token,
        file,
        revision,
        start,
        end,
        length,
        selected,
    } = reply
    else {
        return Err(REFUSED.into());
    };
    let selected = selected.map(|text| SecretBytes::from_vec(text.into_bytes()));
    if token != expected_token
        || !metadata_valid(&token, &file, &revision, start, end, length)
        || with_excerpt != selected.is_some()
        || selected.as_ref().is_some_and(|excerpt| {
            !std::str::from_utf8(excerpt.as_slice())
                .is_ok_and(|text| super::source_write::valid_excerpt(text, end - start))
        })
    {
        return Err(REFUSED.into());
    }
    Ok((
        Snapshot {
            target: target.clone(),
            grant,
            token: SecretBytes::from_vec(token.into_bytes()),
            file,
            revision,
            start,
            end,
            length,
            expires: started + Duration::from_secs(120),
        },
        selected,
    ))
}
fn owned(target: &Target, snapshot: &Snapshot) -> bool {
    target == &snapshot.target
        && Instant::now() < snapshot.expires
        && std::str::from_utf8(snapshot.token.as_slice()).is_ok_and(|token| {
            metadata_valid(
                token,
                &snapshot.file,
                &snapshot.revision,
                snapshot.start,
                snapshot.end,
                snapshot.length,
            )
        })
}
fn request<'a>(snapshot: &'a Snapshot, operation: &'static str) -> Operation<'a> {
    Operation {
        operation,
        token: std::str::from_utf8(snapshot.token.as_slice()).unwrap_or(""),
        file: Some(&snapshot.file),
        text: None,
    }
}
pub(crate) fn current(
    app: &AppHandle,
    target: &Target,
    snapshot: &Snapshot,
    valid: &dyn Fn() -> bool,
) -> bool {
    owned(target, snapshot)
        && valid()
        && matches!(
            exchange(
                app,
                target,
                Some(&snapshot.grant),
                request(snapshot, "current"),
                valid
            ),
            Ok(Reply::Current {})
        )
}
pub(super) fn consent_phase(
    app: &AppHandle,
    target: &Target,
    snapshot: &Snapshot,
    opening: bool,
    valid: &dyn Fn() -> bool,
) -> Result<(), String> {
    if !owned(target, snapshot) || !valid() {
        return Err(REFUSED.into());
    }
    let operation = if opening {
        "armSelection"
    } else {
        "resumeSelection"
    };
    let reply = exchange(
        app,
        target,
        Some(&snapshot.grant),
        request(snapshot, operation),
        valid,
    )?;
    match (opening, reply) {
        (true, Reply::Armed {}) | (false, Reply::Current {}) => Ok(()),
        _ => Err(REFUSED.into()),
    }
}
pub(crate) fn apply(
    app: &AppHandle,
    target: &Target,
    snapshot: Snapshot,
    text: &str,
    valid: &dyn Fn() -> bool,
) -> Result<(), String> {
    if !owned(target, &snapshot) || !valid() || !crate::ide_companion::protocol::valid_text(text) {
        return Err(REFUSED.into());
    }
    let mut request = request(
        &snapshot,
        if snapshot.is_insertion() {
            "apply"
        } else {
            "replace"
        },
    );
    request.text = Some(text);
    match exchange(app, target, Some(&snapshot.grant), request, valid)? {
        Reply::Applied {} => Ok(()),
        Reply::Uncertain {} => Err(UNCERTAIN.into()),
        _ => Err(REFUSED.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshot_metadata_is_strict_and_bounded() {
        assert!(metadata_valid(
            &"a".repeat(32),
            &"b".repeat(64),
            &"c".repeat(64),
            0,
            5,
            5
        ));
        assert!(!metadata_valid(
            &"A".repeat(32),
            &"b".repeat(64),
            &"c".repeat(64),
            0,
            5,
            5
        ));
        assert!(!metadata_valid(
            &"a".repeat(32),
            &"b".repeat(64),
            &"c".repeat(64),
            6,
            5,
            5
        ));
        assert!(!metadata_valid(
            &"a".repeat(32),
            &"b".repeat(64),
            &"c".repeat(64),
            0,
            0,
            4_000_001
        ));
        assert!(serde_json::from_str::<Reply>(r#"{"status":"applied","path":"secret"}"#).is_err());
        assert!(serde_json::from_str::<Reply>(r#"{"status":"current","text":"secret"}"#).is_err());
        assert!(!supports("app.cyan.markedit.fake"));
    }
}
