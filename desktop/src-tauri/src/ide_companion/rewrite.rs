//! One explicit selected-source request on its own authenticated companion connection.
use super::{deadline::DeadlineIo, protocol as wire, Broker};
use crate::{
    browser_companion::auth,
    screen::{
        mac::{
            capture_session, native_apps, runtime, service_call, source_access, source_consent,
            source_write,
        },
        secret::SecretBytes,
    },
};
use serde::Deserialize;
use serde_json::json;
use std::{
    io::{self, Read},
    os::unix::net::UnixStream,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
use tauri::AppHandle;

const HANDSHAKE: Duration = Duration::from_secs(5);
const GENERATION: Duration = Duration::from_secs(90);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    #[serde(rename = "type")]
    kind: String,
    version: u32,
    request: String,
    selection: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ack {
    #[serde(rename = "type")]
    kind: String,
    version: u32,
    request: String,
}

fn acknowledged(value: &Ack, kind: &str, nonce: &str) -> bool {
    value.kind == kind && value.version == 1 && value.request == nonce
}

fn denied() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "Selected source refused")
}

fn reject(socket: &mut UnixStream, code: &'static str) -> io::Result<()> {
    let mut io = DeadlineIo::new(socket, Instant::now() + HANDSHAKE)?;
    wire::write(&mut io, &json!({"type":"reject","version":1,"code":code}))
}

/// While the service runs, the companion sends nothing. A read distinguishes EOF, unexpected
/// traffic and a disconnected producer from a live peer awaiting an offer. Never call this
/// during ordinary Ready/Result reads.
fn waiting(mut socket: &UnixStream) -> bool {
    let mut byte = [0];
    matches!(socket.read(&mut byte), Err(error) if error.kind() == io::ErrorKind::WouldBlock)
}

fn nonce() -> io::Result<String> {
    let mut random = [0; 16];
    getrandom::fill(&mut random).map_err(|_| wire::invalid())?;
    Ok(uuid::Builder::from_random_bytes(random)
        .into_uuid()
        .to_string())
}

fn exchange_ack<T: serde::Serialize>(
    socket: &UnixStream,
    message: &T,
    kind: &str,
    expected: &str,
) -> Result<(), String> {
    let exchange = || -> io::Result<()> {
        let mut stream = socket.try_clone()?;
        let mut io = DeadlineIo::new(&mut stream, Instant::now() + HANDSHAKE)?;
        wire::write(&mut io, message)?;
        let value =
            serde_json::from_slice(&wire::read_frame(&mut io)?).map_err(|_| wire::invalid())?;
        if acknowledged(&value, kind, expected) && waiting(socket) {
            Ok(())
        } else {
            Err(denied())
        }
    };
    exchange().map_err(|_| "Source context changed.".to_owned())
}

pub(super) fn serve(
    app: &AppHandle,
    broker: &Broker,
    socket: &mut UnixStream,
    ide: &str,
    pid: i32,
    context: wire::Context,
) -> io::Result<()> {
    if !matches!(ide, "nova" | "macvim")
        || !context.valid()
        || !(1..=source_write::MAX_EXCERPT_UNITS).contains(&(context.end - context.start))
    {
        return reject(socket, "denied");
    }
    let peer = auth::authenticate_editor(socket, false, pid)?;
    let target = source_access::candidate(app).ok_or_else(denied)?;
    let peer_current = || {
        peer.source_kind() == ide
            && peer.matches(
                target.process.pid,
                &target.process.bundle_id,
                target.process.launch_time_bits,
            )
    };
    let grant = native_apps::grant(app, &target.process, false).ok_or_else(denied)?;
    let source_current = || {
        peer_current()
            && grant.current(app, &target.process, false)
            && source_access::current(app, &target)
            && source_access::document_matches(app, &target, &context.document)
    };
    if !source_current() || broker.rewriting.swap(true, Ordering::AcqRel) {
        return reject(socket, "changed");
    }
    struct Active<'a>(&'a Broker);
    impl Drop for Active<'_> {
        fn drop(&mut self) {
            self.0.rewriting.store(false, Ordering::Release);
        }
    }
    let _active = Active(broker);
    super::cancel(app);
    let epoch = broker.epoch.load(Ordering::Acquire);
    let runtime = runtime::of(app).map_err(|_| denied())?;
    let generation = runtime.generation.load(Ordering::Acquire);
    let account = service_call::credential_stamp(app).map_err(|_| denied())?;
    crate::mac_shortcut::reserve_escape(app).map_err(|_| denied())?;
    let session_live = || {
        let (config, reset) = runtime.snapshot();
        !reset
            && config.is_on()
            && !config.paused
            && config.privacy.let_neb_click
            && config.privacy.show_in_captures
            && broker.epoch.load(Ordering::Acquire) == epoch
            && runtime.generation.load(Ordering::Acquire) == generation
            && service_call::credential_stamp(app).ok() == Some(account)
    };
    let live = || session_live() && source_current();
    if !live() {
        return reject(socket, "changed");
    }
    let request_id = nonce()?;
    let mut io = DeadlineIo::new(socket, Instant::now() + HANDSHAKE)?;
    wire::write(
        &mut io,
        &json!({"type":"selectionRequest","version":1,"request":request_id}),
    )?;
    let bytes = SecretBytes::from_vec(wire::read_frame(&mut io)?);
    let Selection {
        kind,
        version,
        request,
        selection,
    } = serde_json::from_slice(bytes.as_slice()).map_err(|_| wire::invalid())?;
    drop(bytes);
    let selection = SecretBytes::from_vec(selection.into_bytes());
    let excerpt = std::str::from_utf8(selection.as_slice()).map_err(|_| wire::invalid())?;
    let units = context.end - context.start;
    if kind != "selection"
        || version != 1
        || request != request_id
        || !live()
        || source_write::reviewed_excerpt(app, excerpt, units).is_err()
    {
        return reject(socket, "denied");
    }
    #[derive(serde::Serialize)]
    struct Arm<'a> {
        r#type: &'static str,
        version: u32,
        request: &'a str,
        selection: &'a str,
    }
    let arm = || {
        if !live() {
            return Err("Source context changed.".into());
        }
        exchange_ack(
            socket,
            &Arm {
                r#type: "arm",
                version: 1,
                request: &request_id,
                selection: excerpt,
            },
            "armed",
            &request_id,
        )
    };
    let resume = || {
        if !live() {
            return Err("Source context changed.".into());
        }
        let challenge = nonce().map_err(|_| "Source context changed.")?;
        exchange_ack(
            socket,
            &json!({"type":"resume", "version":1, "request":request_id,
            "challenge":challenge}),
            "current",
            &challenge,
        )
    };
    // The exact source and its control are recorded before arming and checked after restore.
    // A companion ACK alone never discloses the preview to the server.
    if source_consent::confirm(
        app,
        &target,
        excerpt,
        &|| session_live() && waiting(socket),
        &arm,
        &resume,
    )
    .is_err()
        || !live()
        || !waiting(socket)
    {
        return reject(socket, "changed");
    }
    // A subsequent message, focus change, device revocation or cancelled producer invalidates
    // the one consent. This connection cannot request a second generation or edit.
    let deadline = Instant::now() + GENERATION;
    let input = capture_session::content_stamp();
    let unchanged =
        || capture_session::content_stamp() == input && live() && Instant::now() < deadline;
    let before_send = || {
        if !unchanged() || !waiting(socket) {
            return false;
        }
        let Ok(challenge) = nonce() else {
            return false;
        };
        exchange_ack(
            socket,
            &json!({"type":"verify", "version":1, "request":request_id,
            "challenge":challenge}),
            "current",
            &challenge,
        )
        .is_ok()
            && unchanged()
            && waiting(socket)
    };
    let generated = source_write::rewrite(
        app,
        &account,
        source_write::REWRITE_REQUEST,
        &target.process.bundle_id,
        excerpt,
        units,
        &|| unchanged() && waiting(socket),
        &before_send,
    );
    drop(selection);
    let Ok(replacement) = generated else {
        return reject(socket, "unavailable");
    };
    let replacement = SecretBytes::from_vec(replacement.into_bytes());
    if !unchanged() || !waiting(socket) {
        return reject(socket, "changed");
    }
    let deadline = Instant::now() + HANDSHAKE;
    let mut io = DeadlineIo::new(socket, deadline)?;
    super::transaction::exchange(
        &mut io,
        &context,
        std::str::from_utf8(replacement.as_slice()).map_err(|_| wire::invalid())?,
        deadline,
        || capture_session::content_stamp() == input && live(),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn producer_ack_requires_exact_nonce_type_and_shape() {
        let value = r#"{"type":"armed","version":1,"request":"preview-id"}"#;
        let parsed = serde_json::from_str(value).unwrap();
        assert!(acknowledged(&parsed, "armed", "preview-id"));
        assert!(!acknowledged(&parsed, "armed", "other"));
        let wrong_type = serde_json::from_str(&value.replace("armed", "approve")).unwrap();
        assert!(!acknowledged(&wrong_type, "armed", "preview-id"));
        assert!(serde_json::from_str::<Ack>(
            &value.replace("\"version\":1", "\"version\":1,\"selection\":\"private\"")
        )
        .is_err());
    }

    #[test]
    fn loss_or_early_message_precludes_upload_or_offer() {
        use std::io::Write;
        let (broker, mut peer) = UnixStream::pair().unwrap();
        broker.set_nonblocking(true).unwrap();
        assert!(waiting(&broker));
        peer.write_all(&[1]).unwrap();
        assert!(!waiting(&broker));
        drop(peer);
        assert!(!waiting(&broker));
    }
}
