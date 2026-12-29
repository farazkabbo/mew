//! Roon's public MOO/1 transport. Only an explicitly pinned local core/zone is addressed.
//! This is zone-session control, not proof of a currently playing queue-item identity.
use super::super::safe_text;
use super::{failure, Config, Failure, Snapshot, Transport};
use crate::screen::music::Control;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use tungstenite::{protocol::WebSocketConfig, Message, WebSocket};
const TRANSPORT: &str = "com.roonlabs.transport:2";
const MAX_MESSAGE: usize = 512 * 1024;

struct Packet {
    verb: String,
    name: String,
    id: u64,
    body: Value,
}
fn encode(verb: &str, name: &str, id: u64, body: Option<&Value>) -> Result<Vec<u8>, Failure> {
    if !matches!(verb, "REQUEST" | "COMPLETE" | "CONTINUE")
        || name.is_empty()
        || name.len() > 128
        || name.bytes().any(|b| b <= 32 || b >= 127)
    {
        return Err(Failure::Unavailable);
    }
    let data = body
        .map(serde_json::to_vec)
        .transpose()
        .map_err(|_| Failure::Unavailable)?;
    let mut head = format!("MOO/1 {verb} {name}\nRequest-Id: {id}\n");
    if let Some(data) = &data {
        head.push_str(&format!(
            "Content-Length: {}\nContent-Type: application/json\n",
            data.len()
        ));
    }
    head.push('\n');
    let mut bytes = head.into_bytes();
    if let Some(data) = data {
        bytes.extend(data);
    }
    if bytes.len() > MAX_MESSAGE {
        return Err(Failure::Unavailable);
    }
    Ok(bytes)
}
fn parse(bytes: &[u8]) -> Result<Packet, Failure> {
    if bytes.len() > MAX_MESSAGE {
        return Err(Failure::Unavailable);
    }
    let split = bytes
        .windows(2)
        .position(|v| v == b"\n\n")
        .ok_or(Failure::Unavailable)?;
    if split > 4096 {
        return Err(Failure::Unavailable);
    }
    let text = std::str::from_utf8(&bytes[..split]).map_err(|_| Failure::Unavailable)?;
    let mut lines = text.lines();
    let mut first = lines.next().ok_or(Failure::Unavailable)?.split(' ');
    if first.next() != Some("MOO/1") {
        return Err(Failure::Unavailable);
    }
    let verb = first.next().ok_or(Failure::Unavailable)?;
    let name = first.next().ok_or(Failure::Unavailable)?;
    if first.next().is_some()
        || !matches!(verb, "REQUEST" | "COMPLETE" | "CONTINUE")
        || name.len() > 128
        || name.is_empty()
    {
        return Err(Failure::Unavailable);
    }
    let mut headers = std::collections::BTreeMap::new();
    for line in lines {
        let (key, value) = line.split_once(": ").ok_or(Failure::Unavailable)?;
        if !matches!(
            key,
            "Request-Id" | "Content-Length" | "Content-Type" | "Logging"
        ) || headers.insert(key, value).is_some()
        {
            return Err(Failure::Unavailable);
        }
    }
    let id = headers
        .get("Request-Id")
        .ok_or(Failure::Unavailable)?
        .parse::<u64>()
        .map_err(|_| Failure::Unavailable)?;
    let body = &bytes[split + 2..];
    let content = if let Some(length) = headers.get("Content-Length") {
        if length.parse::<usize>().ok() != Some(body.len())
            || headers.get("Content-Type") != Some(&"application/json")
        {
            return Err(Failure::Unavailable);
        }
        serde_json::from_slice(body).map_err(|_| Failure::Unavailable)?
    } else {
        if !body.is_empty() || headers.contains_key("Content-Type") {
            return Err(Failure::Unavailable);
        }
        json!({})
    };
    Ok(Packet {
        verb: verb.into(),
        name: name.into(),
        id,
        body: content,
    })
}
fn ws_failure(error: tungstenite::Error) -> Failure {
    match error {
        tungstenite::Error::Io(error) => failure(&error),
        _ => Failure::Unavailable,
    }
}
struct Wire<S: Read + Write> {
    socket: WebSocket<S>,
    next: u64,
    core: String,
}
impl<S: Read + Write> Wire<S> {
    fn send(
        &mut self,
        verb: &str,
        name: &str,
        id: u64,
        body: Option<&Value>,
    ) -> Result<(), Failure> {
        let frame = encode(verb, name, id, body)?;
        self.socket
            .send(Message::Binary(frame.into()))
            .map_err(ws_failure)
    }
    fn request(
        &mut self,
        name: &str,
        body: Option<&Value>,
        expected: &str,
    ) -> Result<Value, Failure> {
        let id = self.next;
        self.next = self.next.checked_add(1).ok_or(Failure::Unavailable)?;
        self.send("REQUEST", name, id, body)?;
        for _ in 0..128 {
            let incoming = match self.socket.read().map_err(ws_failure)? {
                Message::Binary(data) => parse(&data)?,
                Message::Ping(_) | Message::Pong(_) => {
                    self.socket.flush().map_err(ws_failure)?;
                    continue;
                }
                _ => return Err(Failure::Unavailable),
            };
            if incoming.verb == "REQUEST" {
                let (reply, continuing, data) = match incoming.name.as_str() {
                    "com.roonlabs.ping:1/ping" => ("Success", false, None),
                    "com.roonlabs.pairing:1/get_pairing" | "com.roonlabs.pairing:1/pair" => {
                        ("Success", false, Some(json!({"paired_core_id":self.core})))
                    }
                    "com.roonlabs.pairing:1/subscribe_pairing" => (
                        "Subscribed",
                        true,
                        Some(json!({"paired_core_id":self.core})),
                    ),
                    "com.roonlabs.pairing:1/unsubscribe_pairing" => ("Unsubscribed", false, None),
                    _ => return Err(Failure::Unavailable),
                };
                self.send(
                    if continuing { "CONTINUE" } else { "COMPLETE" },
                    reply,
                    incoming.id,
                    data.as_ref(),
                )?;
                continue;
            }
            if incoming.id != id {
                return Err(Failure::Changed);
            }
            if incoming.name == expected {
                return Ok(incoming.body);
            }
            // Owner approval can arrive while the explicit local setup command is waiting.
            if expected == "Registered"
                && incoming.verb == "CONTINUE"
                && matches!(incoming.name.as_str(), "Unregistered" | "Unauthorized")
            {
                continue;
            }
            return Err(Failure::Denied);
        }
        Err(Failure::Unavailable)
    }
}
fn text(value: &Value, key: &str, limit: usize) -> Result<String, Failure> {
    let value = value
        .get(key)
        .and_then(Value::as_str)
        .ok_or(Failure::Unavailable)?;
    if value.is_empty() || value.len() > limit || value.chars().any(char::is_control) {
        return Err(Failure::Unavailable);
    }
    Ok(value.into())
}
fn flag(value: &Value, key: &str) -> Result<bool, Failure> {
    value
        .get(key)
        .and_then(Value::as_bool)
        .ok_or(Failure::Unavailable)
}
fn selected_zone<'a>(body: &'a Value, zone: &str) -> Result<&'a Value, Failure> {
    let zones = body
        .get("zones")
        .and_then(Value::as_array)
        .filter(|a| a.len() <= 128)
        .ok_or(Failure::Unavailable)?;
    let mut matches = zones
        .iter()
        .filter(|v| v.get("zone_id").and_then(Value::as_str) == Some(zone));
    let result = matches.next().ok_or(Failure::Changed)?;
    if matches.next().is_some() {
        return Err(Failure::Ambiguous);
    }
    Ok(result)
}
fn project(
    core: &str,
    zone: &str,
    zones: &Value,
    queue: &Value,
) -> Result<Option<(Snapshot, bool)>, Failure> {
    let value = selected_zone(zones, zone)?;
    let playing = match value.get("state").and_then(Value::as_str) {
        Some("playing") => true,
        Some("paused") => false,
        Some("stopped" | "loading") => return Ok(None),
        _ => return Err(Failure::Unavailable),
    };
    let now = value.get("now_playing").ok_or(Failure::Unavailable)?;
    let lines = now
        .get("two_line")
        .or_else(|| now.get("one_line"))
        .ok_or(Failure::Unavailable)?;
    let title = text(lines, "line1", 512)
        .ok()
        .and_then(|v| safe_text(&v, false))
        .ok_or(Failure::Unavailable)?;
    let artist = match lines.get("line2") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(v)) => safe_text(v, true).ok_or(Failure::Unavailable)?,
        _ => return Err(Failure::Unavailable),
    };
    let items = queue
        .get("items")
        .and_then(Value::as_array)
        .filter(|a| a.len() <= 1)
        .ok_or(Failure::Unavailable)?;
    let mut ids = Vec::new();
    for item in items {
        let id = item.get("queue_item_id").ok_or(Failure::Unavailable)?;
        if !(id.is_u64()
            || id.as_str().is_some_and(|v| {
                !v.is_empty() && v.len() <= 256 && !v.chars().any(char::is_control)
            }))
        {
            return Err(Failure::Unavailable);
        }
        ids.push(id.clone());
    }
    let can_next = flag(value, "is_next_allowed")?;
    let can_previous = flag(value, "is_previous_allowed")?;
    let toggle = flag(
        value,
        if playing {
            "is_pause_allowed"
        } else {
            "is_play_allowed"
        },
    )?;
    let identity = json!([
        core,
        zone,
        ids,
        title,
        artist,
        now.get("length"),
        now.get("image_key"),
        can_next,
        can_previous,
        toggle
    ]);
    let hash = Sha256::digest(serde_json::to_vec(&identity).map_err(|_| Failure::Unavailable)?);
    Ok(Some((
        Snapshot {
            key: format!("roon-zone:{hash:x}"),
            title,
            artist,
            playing,
            can_next,
            can_previous,
            reported: true,
        },
        toggle,
    )))
}
impl<S: Read + Write> Wire<S> {
    fn snapshot(
        &mut self,
        zone: &str,
        subscription: u64,
    ) -> Result<Option<(Snapshot, bool)>, Failure> {
        let zones = self.request(&format!("{TRANSPORT}/get_zones"), None, "Success")?;
        let queue = self.request(&format!("{TRANSPORT}/subscribe_queue"), Some(&json!({"zone_or_output_id":zone,"max_item_count":1,"subscription_key":subscription})), "Subscribed")?;
        self.request(
            &format!("{TRANSPORT}/unsubscribe_queue"),
            Some(&json!({"subscription_key":subscription})),
            "Unsubscribed",
        )?;
        project(&self.core, zone, &zones, &queue)
    }
}
fn connect(transport: Transport<'_>) -> Result<Wire<Transport<'_>>, Failure> {
    transport.verify()?;
    let port = transport.config().port;
    let mut limits = WebSocketConfig::default();
    limits.max_message_size = Some(MAX_MESSAGE);
    limits.max_frame_size = Some(MAX_MESSAGE);
    limits.write_buffer_size = 0;
    limits.max_write_buffer_size = MAX_MESSAGE;
    let (socket, _) = tungstenite::client::client_with_config(
        format!("ws://127.0.0.1:{port}/api"),
        transport,
        Some(limits),
    )
    .map_err(|e| match e {
        tungstenite::HandshakeError::Failure(e) => ws_failure(e),
        _ => Failure::Unavailable,
    })?;
    Ok(Wire {
        socket,
        next: 0,
        core: String::new(),
    })
}
fn register(
    wire: &mut Wire<Transport<'_>>,
    expected_core: Option<&str>,
) -> Result<String, Failure> {
    let info = wire.request("com.roonlabs.registry:1/info", None, "Success")?;
    let core = text(&info, "core_id", 256)?;
    if expected_core.is_some_and(|v| v != core) {
        return Err(Failure::Changed);
    }
    wire.core = core.clone();
    wire.socket.get_mut().bind_core(&core)?;
    wire.socket.get_ref().verify()?;
    let mut options = json!({"extension_id":"app.mew.desktop.local-media","display_name":"Neb local zone controls","display_version":"1","publisher":"Neb","email":"","website":"https://github.com/farazkabbo/mew","required_services":[TRANSPORT],"optional_services":[],"provided_services":["com.roonlabs.ping:1","com.roonlabs.pairing:1"]});
    if let Some(token) = wire.socket.get_ref().token()? {
        options["token"] = Value::String(token);
    }
    let accepted = wire.request(
        "com.roonlabs.registry:1/register",
        Some(&options),
        "Registered",
    )?;
    if text(&accepted, "core_id", 256)? != core {
        return Err(Failure::Changed);
    }
    let token = text(&accepted, "token", 2048)?;
    wire.socket.get_ref().save_token(&token)?;
    Ok(core)
}
pub(super) fn run(
    transport: Transport<'_>,
    expected: Option<(&Snapshot, Control)>,
) -> Result<Option<Snapshot>, Failure> {
    let Config {
        core_id, zone_id, ..
    } = transport.config().clone();
    let core = core_id.ok_or(Failure::Unavailable)?;
    let zone = zone_id.ok_or(Failure::Unavailable)?;
    let mut wire = connect(transport)?;
    register(&mut wire, Some(&core))?;
    let first = wire.snapshot(&zone, 0)?;
    let second = wire.snapshot(&zone, 1)?;
    if first != second {
        return Err(Failure::Changed);
    }
    if let Some((expected, control)) = expected {
        let Some((current, toggle)) = first else {
            return Err(Failure::Changed);
        };
        if &current != expected {
            return Err(Failure::Changed);
        }
        let allowed = match control {
            Control::Next => current.can_next,
            Control::Previous => current.can_previous,
            Control::PlayPause => toggle,
        };
        if !allowed {
            return Err(Failure::Unavailable);
        }
        wire.socket.get_ref().verify()?;
        let command = match control {
            Control::Next => "next",
            Control::Previous => "previous",
            Control::PlayPause if current.playing => "pause",
            Control::PlayPause => "play",
        };
        wire.request(
            &format!("{TRANSPORT}/control"),
            Some(&json!({"zone_or_output_id":zone,"control":command})),
            "Success",
        )?;
        return Ok(None);
    }
    wire.socket.get_ref().verify()?;
    Ok(first.map(|v| v.0))
}
/// Explicit terminal setup reads identifiers only; it never queries playback/queue or controls.
pub(super) fn discover(
    transport: Transport<'_>,
) -> Result<(String, Vec<(String, String)>), Failure> {
    let mut wire = connect(transport)?;
    let core = register(&mut wire, None)?;
    let zones = wire.request(&format!("{TRANSPORT}/get_zones"), None, "Success")?;
    let values = zones
        .get("zones")
        .and_then(Value::as_array)
        .filter(|v| v.len() <= 128)
        .ok_or(Failure::Unavailable)?;
    let mut out = Vec::new();
    for zone in values {
        out.push((
            text(zone, "zone_id", 256)?,
            text(zone, "display_name", 256)?,
        ));
    }
    wire.socket.get_ref().verify()?;
    Ok((core, out))
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use tungstenite::protocol::Role;

    #[derive(Default)]
    struct Duplex {
        input: Cursor<Vec<u8>>,
        output: Vec<u8>,
    }
    impl Read for Duplex {
        fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
            self.input.read(bytes)
        }
    }
    impl Write for Duplex {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.output.extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    fn packet(verb: &str, name: &str, id: u64, body: Option<Value>) -> Message {
        // Script the producer's public MOO framing independently of the client encoder.
        let payload = body.map(|value| serde_json::to_vec(&value).unwrap());
        let mut bytes = format!("MOO/1 {verb} {name}\nRequest-Id: {id}\n").into_bytes();
        if let Some(payload) = &payload {
            bytes.extend_from_slice(
                format!(
                    "Content-Length: {}\nContent-Type: application/json\n",
                    payload.len()
                )
                .as_bytes(),
            );
        }
        bytes.push(b'\n');
        if let Some(payload) = payload {
            bytes.extend(payload);
        }
        Message::Binary(bytes.into())
    }
    fn scripted(messages: Vec<Message>) -> Wire<Duplex> {
        // Real Tungstenite framing in both directions, with no socket or player process.
        let mut producer = WebSocket::from_raw_socket(Duplex::default(), Role::Server, None);
        for message in messages {
            producer.send(message).unwrap();
        }
        let input = producer.get_ref().output.clone();
        Wire {
            socket: WebSocket::from_raw_socket(
                Duplex {
                    input: Cursor::new(input),
                    output: Vec::new(),
                },
                Role::Client,
                None,
            ),
            next: 0,
            core: "pinned-core".into(),
        }
    }
    fn sent(wire: &Wire<Duplex>) -> (Vec<Packet>, usize) {
        let mut producer = WebSocket::from_raw_socket(
            Duplex {
                input: Cursor::new(wire.socket.get_ref().output.clone()),
                output: Vec::new(),
            },
            Role::Server,
            None,
        );
        let mut packets = Vec::new();
        let mut pongs = 0;
        while let Ok(message) = producer.read() {
            match message {
                Message::Binary(bytes) => packets.push(parse(&bytes).unwrap()),
                Message::Pong(_) => pongs += 1,
                other => panic!("unexpected client frame: {other:?}"),
            }
        }
        (packets, pongs)
    }
    fn zones() -> Value {
        json!({"zones":[{"zone_id":"zone","state":"playing","is_next_allowed":true,"is_previous_allowed":false,"is_pause_allowed":true,"is_play_allowed":false,"now_playing":{"two_line":{"line1":"Track","line2":"Artist"},"length":20}}]})
    }
    #[test]
    fn strict_moo_framing_correlates_utf8_bytes_and_rejects_ambiguity() {
        let bytes = encode("COMPLETE", "Success", 9, Some(&json!({"title":"é"}))).unwrap();
        let packet = parse(&bytes).unwrap();
        assert_eq!(packet.id, 9);
        assert_eq!(packet.body["title"], "é");
        for bad in [b"MOO/1 COMPLETE Success\nRequest-Id: 1\nRequest-Id: 2\n\n".as_slice(),b"MOO/1 COMPLETE Success\nRequest-Id: 1\nContent-Length: 4\nContent-Type: application/json\n\n{}".as_slice(),b"MOO/2 COMPLETE Success\nRequest-Id: 1\n\n".as_slice()] { assert!(parse(bad).is_err()); }
        assert!(encode("REQUEST", "run\nanything", 1, None).is_err());
    }
    #[test]
    fn zone_session_identity_uses_explicit_flags_without_inventing_current_queue_item() {
        let queue = json!({"items":[{"queue_item_id":77}]});
        let first = project("core", "zone", &zones(), &queue).unwrap().unwrap();
        assert!(first.0.reported);
        assert!(first.0.can_next);
        assert!(!first.0.can_previous);
        assert!(first.1);
        assert!(first.0.key.starts_with("roon-zone:"));
        assert_ne!(
            project("other-core", "zone", &zones(), &queue)
                .unwrap()
                .unwrap()
                .0
                .key,
            first.0.key
        );
        assert_ne!(
            project("core", "zone", &zones(), &json!({"items":[]}))
                .unwrap()
                .unwrap()
                .0
                .key,
            first.0.key
        );
        assert!(project("core", "other-zone", &zones(), &queue).is_err());
        let mut duplicate = zones();
        let extra = duplicate["zones"][0].clone();
        duplicate["zones"].as_array_mut().unwrap().push(extra);
        assert!(project("core", "zone", &duplicate, &queue).is_err());
    }
    #[test]
    fn malformed_private_and_unknown_playback_evidence_refuses() {
        let queue = json!({"items":[]});
        for value in ["https://private.example/track", "/Users/private/song"] {
            let mut zones = zones();
            zones["zones"][0]["now_playing"]["two_line"]["line1"] = json!(value);
            assert!(project("core", "zone", &zones, &queue).is_err());
        }
        let mut zones = zones();
        zones["zones"][0]["is_next_allowed"] = Value::Null;
        assert!(project("core", "zone", &zones, &queue).is_err());
    }

    #[test]
    fn websocket_snapshot_sends_only_fixed_zone_queue_reads_with_correlated_ids() {
        let mut wire = scripted(vec![
            packet("COMPLETE", "Success", 0, Some(zones())),
            packet(
                "CONTINUE",
                "Subscribed",
                1,
                Some(json!({"items":[{"queue_item_id":77}]})),
            ),
            packet("COMPLETE", "Unsubscribed", 2, None),
        ]);
        let snapshot = wire.snapshot("zone", 17).unwrap().unwrap();
        assert_eq!(snapshot.0.title, "Track");
        assert_eq!(snapshot.0.artist, "Artist");
        let (requests, pongs) = sent(&wire);
        assert_eq!(pongs, 0);
        assert_eq!(requests.len(), 3);
        for (id, request) in requests.iter().enumerate() {
            assert_eq!(request.verb, "REQUEST");
            assert_eq!(request.id, id as u64);
        }
        assert_eq!(requests[0].name, "com.roonlabs.transport:2/get_zones");
        assert_eq!(requests[0].body, json!({}));
        assert_eq!(requests[1].name, "com.roonlabs.transport:2/subscribe_queue");
        assert_eq!(
            requests[1].body,
            json!({"zone_or_output_id":"zone","max_item_count":1,"subscription_key":17})
        );
        assert_eq!(
            requests[2].name,
            "com.roonlabs.transport:2/unsubscribe_queue"
        );
        assert_eq!(requests[2].body, json!({"subscription_key":17}));
    }

    #[test]
    fn websocket_registration_waits_for_approval_and_answers_only_fixed_local_services() {
        let mut wire = scripted(vec![
            Message::Ping(vec![1, 2, 3].into()),
            packet("CONTINUE", "Unregistered", 0, None),
            packet("REQUEST", "com.roonlabs.ping:1/ping", 80, None),
            packet(
                "REQUEST",
                "com.roonlabs.pairing:1/subscribe_pairing",
                81,
                Some(json!({"subscription_key":4})),
            ),
            packet(
                "CONTINUE",
                "Registered",
                0,
                Some(json!({"core_id":"pinned-core","token":"synthetic-local-token"})),
            ),
        ]);
        let registered = wire
            .request(
                "com.roonlabs.registry:1/register",
                Some(&json!({"extension_id":"synthetic-neb"})),
                "Registered",
            )
            .unwrap();
        assert_eq!(registered["core_id"], "pinned-core");
        let (messages, pongs) = sent(&wire);
        assert_eq!(pongs, 1);
        assert_eq!(messages.len(), 3);
        assert_eq!(messages[0].verb, "REQUEST");
        assert_eq!(messages[0].name, "com.roonlabs.registry:1/register");
        assert_eq!(
            (
                messages[1].verb.as_str(),
                messages[1].name.as_str(),
                messages[1].id
            ),
            ("COMPLETE", "Success", 80)
        );
        assert_eq!(
            (
                messages[2].verb.as_str(),
                messages[2].name.as_str(),
                messages[2].id
            ),
            ("CONTINUE", "Subscribed", 81)
        );
        assert_eq!(messages[2].body, json!({"paired_core_id":"pinned-core"}));
    }

    #[test]
    fn websocket_control_is_dispatched_once_even_when_ack_is_lost_denied_or_miscorrelated() {
        for (responses, outcome) in [
            (vec![packet("COMPLETE", "Success", 0, None)], Ok(json!({}))),
            (Vec::new(), Err(Failure::Unavailable)),
            (
                vec![packet("COMPLETE", "Unauthorized", 0, None)],
                Err(Failure::Denied),
            ),
            (
                vec![packet("COMPLETE", "Success", 1, None)],
                Err(Failure::Changed),
            ),
        ] {
            let mut wire = scripted(responses);
            assert_eq!(
                wire.request(
                    "com.roonlabs.transport:2/control",
                    Some(&json!({"zone_or_output_id":"zone","control":"next"})),
                    "Success",
                ),
                outcome
            );
            let (messages, _) = sent(&wire);
            assert_eq!(messages.len(), 1);
            assert_eq!(messages[0].verb, "REQUEST");
            assert_eq!(messages[0].id, 0);
            assert_eq!(messages[0].name, "com.roonlabs.transport:2/control");
            assert_eq!(
                messages[0].body,
                json!({"zone_or_output_id":"zone","control":"next"})
            );
        }
    }

    #[test]
    fn websocket_unknown_services_text_frames_and_wrong_read_ids_fail_without_followup_requests() {
        for (responses, failure) in [
            (
                vec![packet("REQUEST", "arbitrary.service:1/run", 8, None)],
                Failure::Unavailable,
            ),
            (
                vec![Message::Text("not a binary MOO message".into())],
                Failure::Unavailable,
            ),
            (
                vec![packet("COMPLETE", "Success", 999, Some(zones()))],
                Failure::Changed,
            ),
        ] {
            let mut wire = scripted(responses);
            assert_eq!(wire.snapshot("zone", 0), Err(failure));
            let (messages, _) = sent(&wire);
            assert_eq!(messages.len(), 1);
            assert_eq!(messages[0].name, "com.roonlabs.transport:2/get_zones");
        }
    }
}
