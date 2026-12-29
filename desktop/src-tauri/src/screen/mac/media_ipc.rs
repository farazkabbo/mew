//! Explicitly provisioned mpv/IINA sockets. Kernel peer credentials and an owner-approved
//! code pin authorize only fixed playback operations; this module grants no capture authority.
use super::{Failure, Track};
use crate::{browser_companion_auth as auth, screen::music::Control};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, Metadata, OpenOptions},
    io::{Read, Write},
    os::{
        fd::FromRawFd,
        unix::{
            ffi::OsStrExt,
            fs::{FileTypeExt, MetadataExt, OpenOptionsExt},
            net::UnixStream,
        },
    },
    path::{Component, Path, PathBuf},
    time::{Duration, Instant},
};

const MAX_CONFIG: u64 = 4096;
const MAX_LINE: usize = 8192;
const MAX_BYTES: usize = 65536;
const TICK: Duration = Duration::from_millis(3);
#[path = "media_local.rs"]
pub(super) mod local;
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Producer {
    Mpv,
    Iina,
}
impl Producer {
    fn name(self) -> &'static str {
        match self {
            Self::Mpv => "mpv",
            Self::Iina => "iina",
        }
    }
    fn app(self) -> &'static str {
        match self {
            Self::Mpv => "io.mpv",
            Self::Iina => "com.colliderli.iina",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Mpv => "mpv",
            Self::Iina => "IINA",
        }
    }
}
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Pin {
    version: u8,
    producer: Producer,
    executable: PathBuf,
    identifier: String,
    code_hash: String,
}
impl Pin {
    fn valid(&self, producer: Producer) -> bool {
        self.version == 1
            && self.producer == producer
            && self.executable.is_absolute()
            && self
                .executable
                .to_str()
                .is_some_and(|s| s.len() <= 2048 && !s.chars().any(char::is_control))
            && self.executable.file_name().and_then(|s| s.to_str())
                == Some(match producer {
                    Producer::Mpv => "mpv",
                    Producer::Iina => "IINA",
                })
            && !self.identifier.is_empty()
            && self.identifier.len() <= 255
            && self
                .identifier
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            && (producer != Producer::Iina || self.identifier == "com.colliderli.iina")
            && (40..=128).contains(&self.code_hash.len())
            && self.code_hash.len().is_multiple_of(2)
            && self
                .code_hash
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Stamp {
    device: u64,
    inode: u64,
}
impl Stamp {
    fn of(m: &Metadata) -> Self {
        Self {
            device: m.dev(),
            inode: m.ino(),
        }
    }
}
#[derive(Clone, PartialEq, Eq)]
struct Endpoint {
    directory: PathBuf,
    config: PathBuf,
    socket: PathBuf,
    directory_stamp: Stamp,
    config_stamp: Stamp,
    socket_stamp: Stamp,
    pin: Pin,
}
// Intentionally no Debug implementation: process paths and pin material never enter diagnostics.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct MpvIdentity {
    endpoint: Endpoint,
    peer: auth::MediaPeer,
    source: String,
    playing: bool,
}
#[derive(Clone, PartialEq, Eq)]
pub(super) enum Identity {
    Mpv(Box<MpvIdentity>),
    Local(Box<local::Identity>),
}
impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DedicatedMediaIdentity")
    }
}
unsafe extern "C" {
    fn geteuid() -> u32;
}
fn secure(path: &Path, kind: u8) -> Result<Metadata, Failure> {
    let m = fs::symlink_metadata(path).map_err(|_| Failure::Unavailable)?;
    let mode = if kind == 0 { 0o700 } else { 0o600 };
    if m.uid() != unsafe { geteuid() }
        || m.mode() & 0o777 != mode
        || m.file_type().is_symlink()
        || match kind {
            0 => !m.is_dir(),
            1 => !m.is_file() || m.nlink() != 1,
            _ => !m.file_type().is_socket(),
        }
    {
        return Err(Failure::Unavailable);
    }
    Ok(m)
}
fn directory() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let m = fs::symlink_metadata(&home).ok()?;
    if !home.is_absolute()
        || !m.is_dir()
        || m.file_type().is_symlink()
        || m.uid() != unsafe { geteuid() }
        || m.mode() & 0o022 != 0
        || home.canonicalize().ok()? != home
    {
        return None;
    }
    Some(home.join(".neb-media"))
}
fn endpoint(directory: &Path, producer: Producer) -> Result<Option<Endpoint>, Failure> {
    let config = directory.join(format!("{}.json", producer.name()));
    // An absent opt-in is normal. Any existing unsafe pin is a refusal, never guessed.
    match fs::symlink_metadata(&config) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Failure::Unavailable),
        Ok(_) => {}
    }
    let directory_stamp = Stamp::of(&secure(directory, 0)?);
    let before = secure(&config, 1)?;
    if before.len() > MAX_CONFIG {
        return Err(Failure::Unavailable);
    }
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(0x100)
        .open(&config)
        .map_err(|_| Failure::Unavailable)?;
    if Stamp::of(&file.metadata().map_err(|_| Failure::Unavailable)?) != Stamp::of(&before) {
        return Err(Failure::Changed);
    }
    let mut bytes = Vec::new();
    file.take(MAX_CONFIG + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Failure::Unavailable)?;
    if bytes.len() as u64 > MAX_CONFIG {
        return Err(Failure::Unavailable);
    }
    let pin: Pin = serde_json::from_slice(&bytes).map_err(|_| Failure::Unavailable)?;
    if !pin.valid(producer) {
        return Err(Failure::Unavailable);
    }
    let socket = directory.join(format!("{}.sock", producer.name()));
    if socket.as_os_str().as_bytes().len() >= 103 {
        return Err(Failure::Unavailable);
    }
    let socket_metadata = match fs::symlink_metadata(&socket) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Failure::Unavailable),
        Ok(_) => secure(&socket, 2)?,
    };
    let endpoint = Endpoint {
        directory: directory.to_path_buf(),
        config,
        socket,
        directory_stamp,
        config_stamp: Stamp::of(&before),
        socket_stamp: Stamp::of(&socket_metadata),
        pin,
    };
    endpoint.current()?;
    Ok(Some(endpoint))
}
impl Endpoint {
    fn current(&self) -> Result<(), Failure> {
        if Stamp::of(&secure(&self.directory, 0)?) != self.directory_stamp
            || Stamp::of(&secure(&self.config, 1)?) != self.config_stamp
            || Stamp::of(&secure(&self.socket, 2)?) != self.socket_stamp
        {
            return Err(Failure::Changed);
        }
        // An in-place pin rewrite must revoke the old peer too.
        let mut file = OpenOptions::new()
            .read(true)
            .custom_flags(0x100)
            .open(&self.config)
            .map_err(|_| Failure::Changed)?;
        let m = file.metadata().map_err(|_| Failure::Changed)?;
        if Stamp::of(&m) != self.config_stamp || m.len() > MAX_CONFIG {
            return Err(Failure::Changed);
        }
        let mut bytes = Vec::new();
        (&mut file)
            .take(MAX_CONFIG + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Failure::Changed)?;
        let pin: Pin = serde_json::from_slice(&bytes).map_err(|_| Failure::Changed)?;
        if pin != self.pin {
            return Err(Failure::Changed);
        }
        Ok(())
    }
}
fn live(valid: &dyn Fn() -> bool, deadline: Instant) -> Result<(), Failure> {
    if !valid() {
        Err(Failure::Cancelled)
    } else if Instant::now() >= deadline {
        Err(Failure::Timeout)
    } else {
        Ok(())
    }
}
// Nonblocking local connect: an unserviced/backlogged endpoint cannot hold the media worker.
fn connect(
    path: &Path,
    valid: &dyn Fn() -> bool,
    deadline: Instant,
) -> Result<UnixStream, Failure> {
    use std::ffi::c_void;
    #[repr(C)]
    struct Address {
        len: u8,
        family: u8,
        path: [u8; 104],
    }
    unsafe extern "C" {
        fn socket(domain: i32, kind: i32, protocol: i32) -> i32;
        fn fcntl(fd: i32, command: i32, argument: i32) -> i32;
        fn connect(fd: i32, address: *const c_void, len: u32) -> i32;
        fn getsockopt(fd: i32, level: i32, name: i32, value: *mut c_void, len: *mut u32) -> i32;
    }
    live(valid, deadline)?;
    let bytes = path.as_os_str().as_bytes();
    if bytes.is_empty() || bytes.len() >= 103 || bytes.contains(&0) {
        return Err(Failure::Unavailable);
    }
    let fd = unsafe { socket(1, 1, 0) }; // Darwin AF_UNIX, SOCK_STREAM.
    if fd < 0 {
        return Err(Failure::Unavailable);
    }
    let stream = unsafe { UnixStream::from_raw_fd(fd) };
    if unsafe { fcntl(fd, 2, 1) } != 0 {
        return Err(Failure::Unavailable);
    } // F_SETFD, FD_CLOEXEC.
    stream
        .set_nonblocking(true)
        .map_err(|_| Failure::Unavailable)?;
    let mut address = Address {
        len: (bytes.len() + 3) as u8,
        family: 1,
        path: [0; 104],
    };
    address.path[..bytes.len()].copy_from_slice(bytes);
    if unsafe { connect(fd, (&address as *const Address).cast(), address.len as u32) } == 0 {
        return Ok(stream);
    }
    let error = std::io::Error::last_os_error();
    if !matches!(error.raw_os_error(), Some(35 | 36)) {
        return Err(Failure::Unavailable);
    }
    loop {
        live(valid, deadline)?;
        let (mut value, mut len) = (0i32, 4u32);
        if unsafe {
            getsockopt(
                fd,
                0xffff,
                0x1007,
                (&mut value as *mut i32).cast(),
                &mut len,
            )
        } != 0
            || len != 4
            || value != 0
        {
            return Err(Failure::Unavailable);
        }
        match stream.peer_addr() {
            Ok(_) => return Ok(stream),
            Err(e) if e.raw_os_error() == Some(57) => std::thread::sleep(TICK), // ENOTCONN.
            Err(_) => return Err(Failure::Unavailable),
        }
    }
}
struct Session {
    socket: UnixStream,
    buffered: Vec<u8>,
    bytes: usize,
    messages: usize,
    id: i64,
}
impl Session {
    fn new(socket: UnixStream) -> Result<Self, Failure> {
        socket
            .set_nonblocking(true)
            .map_err(|_| Failure::Unavailable)?;
        Ok(Self {
            socket,
            buffered: Vec::new(),
            bytes: 0,
            messages: 0,
            id: 0,
        })
    }
    fn request(
        &mut self,
        command: Value,
        valid: &dyn Fn() -> bool,
        deadline: Instant,
    ) -> Result<Option<Value>, Failure> {
        live(valid, deadline)?;
        self.id += 1;
        let mut message = serde_json::to_vec(&json!({"command":command,"request_id":self.id}))
            .map_err(|_| Failure::Unavailable)?;
        message.push(b'\n');
        let mut sent = 0;
        while sent < message.len() {
            live(valid, deadline)?;
            match self.socket.write(&message[sent..]) {
                Ok(0) => return Err(Failure::Unavailable),
                Ok(count) => sent += count,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(TICK),
                Err(_) => return Err(Failure::Unavailable),
            }
        }
        loop {
            live(valid, deadline)?;
            if let Some(end) = self.buffered.iter().position(|b| *b == b'\n') {
                if end > MAX_LINE {
                    return Err(Failure::Unavailable);
                }
                let tail = self.buffered.split_off(end + 1);
                let line = std::mem::replace(&mut self.buffered, tail);
                self.messages += 1;
                if self.messages > 128 {
                    return Err(Failure::Unavailable);
                }
                let reply: Value =
                    serde_json::from_slice(&line[..end]).map_err(|_| Failure::Unavailable)?;
                let object = reply.as_object().ok_or(Failure::Unavailable)?;
                if object.contains_key("event") && !object.contains_key("request_id") {
                    if !object["event"]
                        .as_str()
                        .is_some_and(|s| !s.is_empty() && s.len() <= 128)
                    {
                        return Err(Failure::Unavailable);
                    }
                    continue;
                }
                if object.get("request_id").and_then(Value::as_i64) != Some(self.id) {
                    return Err(Failure::Changed);
                }
                return match object.get("error").and_then(Value::as_str) {
                    Some("success") => Ok(Some(object.get("data").cloned().unwrap_or(Value::Null))),
                    Some("property unavailable" | "property not found") => Ok(None),
                    _ => Err(Failure::Unavailable),
                };
            }
            if self.buffered.len() > MAX_LINE || self.bytes >= MAX_BYTES {
                return Err(Failure::Unavailable);
            }
            let mut part = [0; 1024];
            match self.socket.read(&mut part) {
                Ok(0) => return Err(Failure::Unavailable),
                Ok(count) => {
                    self.bytes += count;
                    if self.bytes > MAX_BYTES {
                        return Err(Failure::Unavailable);
                    }
                    self.buffered.extend_from_slice(&part[..count]);
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(TICK),
                Err(_) => return Err(Failure::Unavailable),
            }
        }
    }
    fn property(
        &mut self,
        name: &str,
        valid: &dyn Fn() -> bool,
        deadline: Instant,
    ) -> Result<Option<Value>, Failure> {
        self.request(json!(["get_property", name]), valid, deadline)
    }
}
fn safe_text(value: &str, optional: bool) -> Option<String> {
    if value.chars().any(char::is_control) {
        return None;
    }
    let s = value.trim();
    let lower = s.to_ascii_lowercase();
    if s.len() > 512
        || (!optional && s.is_empty())
        || s.chars().any(char::is_control)
        || ["file:", "http://", "https://", "/users/", "/volumes/"]
            .iter()
            .any(|p| lower.contains(p))
    {
        return None;
    }
    Some(s.to_owned())
}
fn source(path: &str, cwd: Option<&str>) -> Option<String> {
    if path.is_empty() || path.len() > 2048 || path.chars().any(char::is_control) {
        return None;
    }
    if path.starts_with("https://") {
        let url = reqwest::Url::parse(path).ok()?;
        return (url.scheme() == "https"
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && !path.chars().any(char::is_whitespace))
        .then(|| path.to_owned());
    }
    let file = if path.starts_with("file:///") {
        reqwest::Url::parse(path).ok()?.to_file_path().ok()?
    } else if path.contains("://") {
        return None;
    } else if Path::new(path).is_absolute() {
        PathBuf::from(path)
    } else {
        PathBuf::from(cwd?).join(path)
    };
    if !file.is_absolute() || file.components().any(|c| matches!(c, Component::ParentDir)) {
        return None;
    }
    let value = file.to_str()?;
    ((value.starts_with("/Users/") || value.starts_with("/Volumes/"))
        && !value.chars().any(char::is_control))
    .then(|| value.to_owned())
}
#[derive(Clone, Debug, PartialEq)]
struct Snapshot {
    key: String,
    title: String,
    artist: String,
    playing: bool,
}
fn snapshot(
    session: &mut Session,
    valid: &dyn Fn() -> bool,
    deadline: Instant,
) -> Result<Option<Snapshot>, Failure> {
    let idle = session
        .property("idle-active", valid, deadline)?
        .and_then(|v| v.as_bool())
        .ok_or(Failure::Unavailable)?;
    if idle {
        return Ok(None);
    }
    let path = session
        .property("path", valid, deadline)?
        .and_then(|v| v.as_str().map(str::to_owned))
        .ok_or(Failure::Unavailable)?;
    let cwd = if !Path::new(&path).is_absolute() && !path.contains("://") {
        session
            .property("working-directory", valid, deadline)?
            .and_then(|v| v.as_str().map(str::to_owned))
    } else {
        None
    };
    let source = source(&path, cwd.as_deref()).ok_or(Failure::Unavailable)?;
    let title = session
        .property("media-title", valid, deadline)?
        .and_then(|v| v.as_str().and_then(|s| safe_text(s, false)))
        .ok_or(Failure::Unavailable)?;
    let artist = match session.property("metadata/by-key/artist", valid, deadline)? {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(value)) => safe_text(&value, true).ok_or(Failure::Unavailable)?,
        _ => return Err(Failure::Unavailable),
    };
    let paused = session
        .property("pause", valid, deadline)?
        .and_then(|v| v.as_bool())
        .ok_or(Failure::Unavailable)?;
    let eof = session
        .property("eof-reached", valid, deadline)?
        .and_then(|v| v.as_bool())
        .ok_or(Failure::Unavailable)?;
    if eof {
        return Ok(None);
    }
    let position = session
        .property("playlist-pos", valid, deadline)?
        .and_then(|v| v.as_i64())
        .filter(|v| (0..100_000).contains(v))
        .ok_or(Failure::Unavailable)?;
    let entry = session
        .property(&format!("playlist/{position}/id"), valid, deadline)?
        .and_then(|v| v.as_i64())
        .filter(|v| *v >= 0)
        .ok_or(Failure::Unavailable)?;
    let playing = session
        .property(&format!("playlist/{position}/playing"), valid, deadline)?
        .and_then(|v| v.as_bool())
        .ok_or(Failure::Unavailable)?;
    if !playing {
        return Err(Failure::Changed);
    }
    let hash = Sha256::digest(
        serde_json::to_vec(&(source, entry, &title, &artist)).map_err(|_| Failure::Unavailable)?,
    );
    Ok(Some(Snapshot {
        key: format!("mpv-ipc:{hash:x}"),
        title,
        artist,
        playing: !paused,
    }))
}
fn open(
    endpoint: &Endpoint,
    expected: Option<&auth::MediaPeer>,
    valid: &dyn Fn() -> bool,
    deadline: Instant,
) -> Result<(Session, auth::MediaPeer), Failure> {
    live(valid, deadline)?;
    endpoint.current()?;
    let socket = connect(&endpoint.socket, valid, deadline)?;
    let peer = auth::authenticate_media(
        &socket,
        &endpoint.pin.identifier,
        &endpoint.pin.code_hash,
        &endpoint.pin.executable,
    )
    .map_err(|_| Failure::Unavailable)?;
    if expected.is_some_and(|p| p != &peer) {
        return Err(Failure::Changed);
    }
    endpoint.current()?;
    live(valid, deadline)?;
    Ok((Session::new(socket)?, peer))
}
fn query(
    endpoint: Endpoint,
    valid: &dyn Fn() -> bool,
    deadline: Instant,
) -> Result<Option<Track>, Failure> {
    let (mut session, peer) = open(&endpoint, None, valid, deadline)?;
    let first = snapshot(&mut session, valid, deadline)?;
    let second = snapshot(&mut session, valid, deadline)?;
    endpoint.current()?;
    if !auth::media_alive(&peer) || first != second {
        return Err(Failure::Changed);
    }
    live(valid, deadline)?;
    Ok(first.map(|read| Track {
        app: endpoint.pin.producer.app().into(),
        pid: peer.pid(),
        launch: peer.launch(),
        track: read.key.clone(),
        title: read.title,
        artist: read.artist,
        playing: read.playing,
        browser: None,
        companion: None,
        ipc: Some(Identity::Mpv(Box::new(MpvIdentity {
            endpoint,
            peer,
            source: read.key,
            playing: read.playing,
        }))),
        art: None,
        artwork_url: None,
    }))
}
pub(super) fn configured() -> bool {
    local::configured()
        || directory().is_some_and(|dir| {
            [Producer::Mpv, Producer::Iina]
                .iter()
                .any(|p| fs::symlink_metadata(dir.join(format!("{}.json", p.name()))).is_ok())
        })
}
#[derive(Default)]
pub(super) struct Providers {
    generation: Option<u64>,
    suspended: [Option<Failure>; 2],
    local: local::Providers,
}
impl Providers {
    pub(super) fn query_before(
        &mut self,
        generation: u64,
        valid: &dyn Fn() -> bool,
        deadline: Instant,
    ) -> Result<super::read_policy::Reading, Failure> {
        if self.generation != Some(generation) {
            self.generation = Some(generation);
            self.suspended.fill(None);
        }
        if !configured() {
            return Ok(super::read_policy::Reading {
                track: None,
                native_warning: None,
            });
        }
        live(valid, deadline)?;
        let directory = directory().ok_or(Failure::Unavailable)?;
        let endpoints = [Producer::Mpv, Producer::Iina]
            .into_iter()
            .enumerate()
            .filter(|(i, _)| self.suspended[*i].is_none())
            .map(|(i, p)| endpoint(&directory, p).map(|e| e.map(|e| (i, e))))
            .collect::<Result<Vec<_>, _>>()?;
        let endpoints: Vec<_> = endpoints.into_iter().flatten().collect();
        let mut selected = None;
        for (index, (provider, endpoint)) in endpoints.iter().enumerate() {
            live(valid, deadline)?;
            let remaining = deadline.saturating_duration_since(Instant::now());
            let slice = deadline.min(
                Instant::now()
                    + remaining
                        / ((endpoints.len() - index) as u32 + u32::from(local::configured())),
            );
            match query(endpoint.clone(), valid, slice) {
                Ok(track) => selected = super::select(selected, track)?,
                Err(error @ (Failure::Denied | Failure::Timeout)) => {
                    self.suspended[*provider] = Some(error)
                }
                Err(error) => return Err(error),
            }
        }
        let local = self.local.query_before(generation, valid, deadline)?;
        Ok(super::read_policy::Reading {
            track: super::select(selected, local.track)?,
            native_warning: self
                .suspended
                .iter()
                .flatten()
                .copied()
                .next()
                .or(local.native_warning),
        })
    }
}
pub(super) fn accepts(track: &Track) -> bool {
    track.ipc.as_ref().is_some_and(|id| match id {
        Identity::Local(id) => local::accepts(track, id),
        Identity::Mpv(id) => {
            id.endpoint.pin.producer.app() == track.app
                && id.peer.pid() == track.pid
                && id.peer.launch() == track.launch
                && id.source == track.track
                && id.playing == track.playing
                && super::hashed_native_key(&track.track, "mpv-ipc:")
        }
    })
}
pub(super) fn label(track: &Track) -> Option<&'static str> {
    if !accepts(track) {
        return None;
    }
    track.ipc.as_ref().map(|id| match id {
        Identity::Mpv(id) => id.endpoint.pin.producer.label(),
        Identity::Local(id) => local::label(id),
    })
}
pub(super) fn capabilities(track: &Track) -> Option<(bool, bool, bool)> {
    if !accepts(track) {
        return None;
    }
    track.ipc.as_ref().map(|id| match id {
        Identity::Mpv(_) => (true, true, false),
        Identity::Local(id) => local::capabilities(id),
    })
}
fn command(control: Control, playing: bool) -> Value {
    match control {
        Control::PlayPause => json!(["set_property", "pause", playing]),
        Control::Next => json!(["playlist-next", "weak"]),
        Control::Previous => json!(["playlist-prev", "weak"]),
    }
}
pub(super) fn control(
    track: &Track,
    control: Control,
    valid: &dyn Fn() -> bool,
) -> Result<(), Failure> {
    let deadline = Instant::now() + super::TIMEOUT;
    let id = track
        .ipc
        .as_ref()
        .filter(|_| accepts(track))
        .ok_or(Failure::Changed)?;
    let id = match id {
        Identity::Local(id) => return local::control(track, id, control, valid),
        Identity::Mpv(id) => id,
    };
    let (mut session, peer) = open(&id.endpoint, Some(&id.peer), valid, deadline)?;
    let expected = Snapshot {
        key: id.source.clone(),
        title: track.title.clone(),
        artist: track.artist.clone(),
        playing: id.playing,
    };
    dispatch(&mut session, &expected, control, valid, deadline, || {
        id.endpoint.current()?;
        if !auth::media_alive(&peer) {
            return Err(Failure::Changed);
        }
        Ok(())
    })
}
fn dispatch(
    session: &mut Session,
    expected: &Snapshot,
    control: Control,
    valid: &dyn Fn() -> bool,
    deadline: Instant,
    verify_peer: impl FnOnce() -> Result<(), Failure>,
) -> Result<(), Failure> {
    for _ in 0..2 {
        let current = snapshot(session, valid, deadline)?.ok_or(Failure::Changed)?;
        if &current != expected {
            return Err(Failure::Changed);
        }
    }
    verify_peer()?;
    live(valid, deadline)?;
    // One request only. A partial write, lost reply, player error or timeout never retries.
    match session.request(command(control, expected.playing), valid, deadline)? {
        Some(_) => Ok(()),
        None => Err(Failure::Unavailable),
    }
}

pub(super) fn configure_roon() -> Result<(), Failure> {
    local::configure_roon()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        collections::HashMap,
        io::{BufRead, BufReader},
        sync::{Arc, Mutex},
    };
    fn properties() -> HashMap<String, Value> {
        [
            ("idle-active", json!(false)),
            ("path", json!("/Users/synthetic/song.flac")),
            ("media-title", json!("Synthetic song")),
            ("metadata/by-key/artist", json!("Artist")),
            ("pause", json!(false)),
            ("eof-reached", json!(false)),
            ("playlist-pos", json!(0)),
            ("playlist/0/id", json!(7)),
            ("playlist/0/playing", json!(true)),
        ]
        .into_iter()
        .map(|(k, v)| (k.into(), v))
        .collect()
    }
    fn server(
        mut handler: impl FnMut(&Value) -> Option<Value> + Send + 'static,
    ) -> (Session, std::thread::JoinHandle<()>, Arc<Mutex<Vec<Value>>>) {
        let (client, server) = UnixStream::pair().unwrap();
        let calls = Arc::new(Mutex::new(Vec::new()));
        let captured = calls.clone();
        let thread = std::thread::spawn(move || {
            let mut reader = BufReader::new(server.try_clone().unwrap());
            let mut writer = server;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
                let request: Value = serde_json::from_str(&line).unwrap();
                captured.lock().unwrap().push(request["command"].clone());
                let Some(value) = handler(&request["command"]) else {
                    break;
                };
                let reply =
                    json!({"request_id":request["request_id"], "error":"success", "data":value});
                if writeln!(writer, "{reply}").is_err() {
                    break;
                }
            }
        });
        (Session::new(client).unwrap(), thread, calls)
    }
    fn expected() -> Snapshot {
        let props = properties();
        let (mut session, thread, _) =
            server(move |cmd| props.get(cmd[1].as_str().unwrap_or("")).cloned());
        let read = snapshot(
            &mut session,
            &|| true,
            Instant::now() + Duration::from_secs(1),
        )
        .unwrap()
        .unwrap();
        drop(session);
        thread.join().unwrap();
        read
    }
    #[test]
    fn source_paths_are_confined_and_metadata_never_exposes_sources() {
        assert_eq!(
            source("song.flac", Some("/Users/synthetic")),
            Some("/Users/synthetic/song.flac".into())
        );
        assert_eq!(
            source("file:///Volumes/Test/song.flac", None),
            Some("/Volumes/Test/song.flac".into())
        );
        assert!(source("https://example.com/song", None).is_some());
        for value in [
            "/etc/passwd",
            "/Users/synthetic/../secret",
            "http://example.com/song",
            "https://user:pass@example.com/song",
            "fd://0",
            "song.flac\n",
        ] {
            assert!(source(value, Some("/Users/synthetic")).is_none(), "{value}");
        }
        for value in [
            "/Users/private/song.flac",
            "https://example.com/private",
            "FILE:///Volumes/private",
            "Title\nnext",
        ] {
            assert!(safe_text(value, false).is_none());
        }
        let read = expected();
        assert!(super::super::hashed_native_key(&read.key, "mpv-ipc:"));
        assert!(!read.key.contains("Users"));
    }
    #[test]
    fn a_loaded_nonidle_non_eof_actual_playlist_entry_is_required() {
        for (property, value, expected_none) in [
            ("idle-active", json!(true), true),
            ("eof-reached", json!(true), true),
            ("playlist/0/playing", json!(false), false),
            ("pause", json!("false"), false),
            ("playlist-pos", json!(-1), false),
            ("media-title", json!("/Users/private/song"), false),
        ] {
            let mut props = properties();
            props.insert(property.into(), value);
            let (mut session, thread, _) =
                server(move |cmd| props.get(cmd[1].as_str().unwrap_or("")).cloned());
            let result = snapshot(
                &mut session,
                &|| true,
                Instant::now() + Duration::from_secs(1),
            );
            if expected_none {
                assert_eq!(result, Ok(None));
            } else {
                assert!(result.is_err());
            }
            drop(session);
            thread.join().unwrap();
        }
    }
    #[test]
    fn fixed_controls_dispatch_once_after_source_state_and_peer_preflight() {
        for control in [Control::PlayPause, Control::Next, Control::Previous] {
            let props = properties();
            let (mut session, thread, calls) = server(move |cmd| {
                if cmd[0] == "get_property" {
                    props.get(cmd[1].as_str().unwrap_or("")).cloned()
                } else {
                    Some(Value::Null)
                }
            });
            dispatch(
                &mut session,
                &expected(),
                control,
                &|| true,
                Instant::now() + Duration::from_secs(2),
                || Ok(()),
            )
            .unwrap();
            drop(session);
            thread.join().unwrap();
            let calls = calls.lock().unwrap();
            let writes: Vec<_> = calls.iter().filter(|c| c[0] != "get_property").collect();
            assert_eq!(writes, vec![&command(control, true)]);
        }
    }
    #[test]
    fn changed_sources_states_or_revoked_peer_never_dispatch() {
        for change in 0..3 {
            let mut props = properties();
            if change == 0 {
                props.insert("path".into(), json!("/Users/synthetic/other.flac"));
            }
            if change == 1 {
                props.insert("pause".into(), json!(true));
            }
            let (mut session, thread, calls) =
                server(move |cmd| props.get(cmd[1].as_str().unwrap_or("")).cloned());
            assert!(dispatch(
                &mut session,
                &expected(),
                Control::Next,
                &|| true,
                Instant::now() + Duration::from_secs(1),
                || Err(Failure::Cancelled)
            )
            .is_err());
            drop(session);
            thread.join().unwrap();
            assert!(calls.lock().unwrap().iter().all(|c| c[0] == "get_property"));
        }
    }
    #[test]
    fn an_uncertain_mutation_never_reconnects_or_repeats() {
        let props = properties();
        let (mut session, thread, calls) = server(move |cmd| {
            if cmd[0] == "get_property" {
                props.get(cmd[1].as_str().unwrap_or("")).cloned()
            } else {
                None
            }
        });
        assert_eq!(
            dispatch(
                &mut session,
                &expected(),
                Control::Next,
                &|| true,
                Instant::now() + Duration::from_secs(1),
                || Ok(())
            ),
            Err(Failure::Unavailable)
        );
        drop(session);
        thread.join().unwrap();
        assert_eq!(
            calls
                .lock()
                .unwrap()
                .iter()
                .filter(|c| c[0] != "get_property")
                .count(),
            1
        );
    }
    #[test]
    fn framing_correlations_size_deadline_and_cancellation_refuse() {
        for reply in [
            "{\"request_id\":9,\"error\":\"success\",\"data\":false}\n".to_owned(),
            "not-json\n".into(),
            format!("{}\n", "x".repeat(MAX_LINE + 1)),
        ] {
            let (client, mut writer) = UnixStream::pair().unwrap();
            let thread = std::thread::spawn(move || {
                let mut byte = [0];
                let _ = writer.read(&mut byte);
                let _ = writer.write_all(reply.as_bytes());
            });
            let mut session = Session::new(client).unwrap();
            assert!(session
                .property("pause", &|| true, Instant::now() + Duration::from_secs(1))
                .is_err());
            drop(session);
            thread.join().unwrap();
        }
        let (client, _server) = UnixStream::pair().unwrap();
        let mut session = Session::new(client).unwrap();
        assert_eq!(
            session.property("pause", &|| false, Instant::now() + Duration::from_secs(1)),
            Err(Failure::Cancelled)
        );
        assert_eq!(
            session.property("pause", &|| true, Instant::now() - Duration::from_millis(1)),
            Err(Failure::Timeout)
        );
    }
    #[test]
    fn pin_permissions_symlinks_replacements_and_in_place_rewrites_revoke() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let root = PathBuf::from("/tmp").join(format!("nmi-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        let config = root.join("mpv.json");
        let pin = json!({"version":1,"producer":"mpv","identifier":"mpv","codeHash":"a".repeat(40),"executable":"/usr/local/bin/mpv"});
        fs::write(&config, pin.to_string()).unwrap();
        fs::set_permissions(&config, fs::Permissions::from_mode(0o600)).unwrap();
        let socket = root.join("mpv.sock");
        let _listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        fs::set_permissions(&socket, fs::Permissions::from_mode(0o600)).unwrap();
        let endpoint = endpoint(&root, Producer::Mpv).unwrap().unwrap();
        assert_eq!(endpoint.current(), Ok(()));
        fs::write(&config, pin.to_string().replace("mpv\"", "other\"")).unwrap();
        assert_eq!(endpoint.current(), Err(Failure::Changed));
        fs::write(&config, pin.to_string()).unwrap();
        fs::set_permissions(&config, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(secure(&config, 1).is_err());
        fs::remove_file(&config).unwrap();
        symlink(root.join("other"), &config).unwrap();
        assert!(endpoint.current().is_err());
        fs::remove_dir_all(&root).unwrap();
    }
}
