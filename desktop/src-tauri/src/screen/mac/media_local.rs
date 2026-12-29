//! Explicit, owner-pinned loopback transports. No discovery, DNS, remote address or proxy.
use super::super::{Failure, Track};
use super::{directory, live, secure, Stamp};
use crate::{browser_companion_auth as auth, screen::music::Control};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    time::{Duration, Instant},
};

#[path = "media_clementine.rs"]
mod clementine;
#[path = "media_roon.rs"]
mod roon;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Producer {
    Roon,
    Clementine,
}
impl Producer {
    fn name(self) -> &'static str {
        match self {
            Self::Roon => "roon",
            Self::Clementine => "clementine",
        }
    }
    fn app(self) -> &'static str {
        match self {
            Self::Roon => "com.roon.local-zone",
            Self::Clementine => "org.clementine-player.clementine",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Roon => "Roon zone",
            Self::Clementine => "Clementine",
        }
    }
}
// Pin/token contents intentionally never implement Debug or enter a renderer/log.
#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Config {
    pub version: u8,
    pub producer: Producer,
    pub executable: PathBuf,
    pub identifier: String,
    pub code_hash: String,
    pub port: u16,
    #[serde(default)]
    pub core_id: Option<String>,
    #[serde(default)]
    pub zone_id: Option<String>,
    #[serde(default)]
    pub auth_code: Option<u32>,
}
fn bounded(value: &str, max: usize) -> bool {
    !value.is_empty() && value.len() <= max && !value.chars().any(char::is_control)
}
impl Config {
    fn valid(&self, producer: Producer) -> bool {
        self.version == 1
            && self.producer == producer
            && self.port > 0
            && self.executable.is_absolute()
            && self.executable.to_str().is_some_and(|v| bounded(v, 2048))
            && bounded(&self.identifier, 255)
            && self
                .identifier
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            && (40..=128).contains(&self.code_hash.len())
            && self.code_hash.len().is_multiple_of(2)
            && self
                .code_hash
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            && match producer {
                Producer::Roon => {
                    self.core_id.as_deref().is_some_and(|v| bounded(v, 256))
                        && self.zone_id.as_deref().is_some_and(|v| bounded(v, 256))
                        && self.auth_code.is_none()
                }
                Producer::Clementine => {
                    self.core_id.is_none()
                        && self.zone_id.is_none()
                        && self.auth_code.is_some_and(|v| v <= i32::MAX as u32)
                }
            }
    }
}
#[derive(Clone, PartialEq, Eq)]
struct Endpoint {
    config: Config,
    file: PathBuf,
    directory: PathBuf,
    directory_stamp: Stamp,
    file_stamp: Stamp,
    contents: [u8; 32],
}
fn read_file(file: &PathBuf) -> Result<(Vec<u8>, Stamp), Failure> {
    let before = secure(file, 1)?;
    if before.len() > 8192 {
        return Err(Failure::Unavailable);
    }
    let opened = OpenOptions::new()
        .read(true)
        .custom_flags(0x100)
        .open(file)
        .map_err(|_| Failure::Unavailable)?;
    let meta = opened.metadata().map_err(|_| Failure::Unavailable)?;
    if Stamp::of(&meta) != Stamp::of(&before) {
        return Err(Failure::Changed);
    }
    let mut bytes = Vec::new();
    opened
        .take(8193)
        .read_to_end(&mut bytes)
        .map_err(|_| Failure::Unavailable)?;
    if bytes.len() > 8192 {
        return Err(Failure::Unavailable);
    }
    Ok((bytes, Stamp::of(&before)))
}
fn load(producer: Producer) -> Result<Option<Endpoint>, Failure> {
    load_mode(producer, false)
}
fn load_mode(producer: Producer, setup: bool) -> Result<Option<Endpoint>, Failure> {
    let Some(directory) = directory() else {
        return Ok(None);
    };
    let file = directory.join(format!("{}.json", producer.name()));
    match fs::symlink_metadata(&file) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Failure::Unavailable),
        Ok(_) => {}
    }
    let directory_stamp = Stamp::of(&secure(&directory, 0)?);
    let (bytes, file_stamp) = read_file(&file)?;
    let config: Config = serde_json::from_slice(&bytes).map_err(|_| Failure::Unavailable)?;
    if !config.valid(producer) {
        let mut ready = config.clone();
        ready.core_id = Some("setup".into());
        ready.zone_id = Some("setup".into());
        if producer != Producer::Roon
            || config.core_id.is_some()
            || config.zone_id.is_some()
            || !ready.valid(producer)
        {
            return Err(Failure::Unavailable);
        }
        if !setup {
            return Ok(None);
        }
    }
    let result = Endpoint {
        config,
        file,
        directory,
        directory_stamp,
        file_stamp,
        contents: Sha256::digest(&bytes).into(),
    };
    result.current()?;
    Ok(Some(result))
}
impl Endpoint {
    fn current(&self) -> Result<(), Failure> {
        let (bytes, stamp) = read_file(&self.file)?;
        if Stamp::of(&secure(&self.directory, 0)?) != self.directory_stamp
            || stamp != self.file_stamp
            || <[u8; 32]>::from(Sha256::digest(bytes)) != self.contents
        {
            return Err(Failure::Changed);
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Snapshot {
    pub key: String,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub can_next: bool,
    pub can_previous: bool,
    pub reported: bool,
}
#[derive(Clone, PartialEq, Eq)]
pub(in crate::screen::mac::media) struct Identity {
    endpoint: Endpoint,
    peer: auth::MediaPeer,
    snapshot: Snapshot,
}
impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PairedLocalMediaIdentity")
    }
}
pub(super) struct Transport<'a> {
    socket: TcpStream,
    endpoint: Endpoint,
    peer: auth::MediaPeer,
    valid: &'a dyn Fn() -> bool,
    deadline: Instant,
    bytes: usize,
}
impl<'a> Transport<'a> {
    fn connect(
        endpoint: Endpoint,
        expected: Option<&auth::MediaPeer>,
        valid: &'a dyn Fn() -> bool,
        deadline: Instant,
    ) -> Result<Option<Self>, Failure> {
        live(valid, deadline)?;
        endpoint.current()?;
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, endpoint.config.port));
        let timeout = deadline
            .saturating_duration_since(Instant::now())
            .min(Duration::from_millis(150));
        if timeout.is_zero() {
            return Err(Failure::Timeout);
        }
        let socket = match TcpStream::connect_timeout(&address, timeout) {
            Ok(v) => v,
            Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => return Ok(None),
            Err(e) if e.kind() == io::ErrorKind::TimedOut => return Err(Failure::Timeout),
            Err(_) => return Err(Failure::Unavailable),
        };
        socket
            .set_nonblocking(true)
            .map_err(|_| Failure::Unavailable)?;
        live(valid, deadline)?;
        let pin = &endpoint.config;
        // Before any protocol handshake, PIN or Roon token is written.
        let peer = auth::authenticate_loopback_media(
            &socket,
            &pin.identifier,
            &pin.code_hash,
            &pin.executable,
        )
        .map_err(|_| Failure::Unavailable)?;
        if expected.is_some_and(|v| v != &peer) {
            return Err(Failure::Changed);
        }
        let result = Self {
            socket,
            endpoint,
            peer,
            valid,
            deadline,
            bytes: 0,
        };
        result.verify()?;
        Ok(Some(result))
    }
    pub fn bind_core(&mut self, core: &str) -> Result<(), Failure> {
        self.verify()?;
        if !bounded(core, 256)
            || self
                .endpoint
                .config
                .core_id
                .as_deref()
                .is_some_and(|old| old != core)
        {
            return Err(Failure::Changed);
        }
        self.endpoint.config.core_id = Some(core.into());
        Ok(())
    }
    pub fn config(&self) -> &Config {
        &self.endpoint.config
    }
    pub fn check(&self) -> Result<(), Failure> {
        live(self.valid, self.deadline)
    }
    pub fn verify(&self) -> Result<(), Failure> {
        self.check()?;
        self.endpoint.current()?;
        let pin = self.config();
        let current = auth::authenticate_loopback_media(
            &self.socket,
            &pin.identifier,
            &pin.code_hash,
            &pin.executable,
        )
        .map_err(|_| Failure::Changed)?;
        if current != self.peer || !auth::media_alive(&self.peer) {
            return Err(Failure::Changed);
        }
        Ok(())
    }
    pub fn peer(&self) -> &auth::MediaPeer {
        &self.peer
    }
    pub fn token(&self) -> Result<Option<String>, Failure> {
        self.verify()?;
        let file = self.endpoint.directory.join("roon-token.json");
        match fs::symlink_metadata(&file) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(Failure::Unavailable),
            Ok(_) => {}
        }
        let (bytes, _) = read_file(&file)?;
        let token: Token = serde_json::from_slice(&bytes).map_err(|_| Failure::Unavailable)?;
        if Some(token.core_id.as_str()) != self.config().core_id.as_deref()
            || !bounded(&token.token, 2048)
        {
            return Err(Failure::Changed);
        }
        Ok(Some(token.token))
    }
    pub fn save_token(&self, token: &str) -> Result<(), Failure> {
        self.verify()?;
        if !bounded(token, 2048) {
            return Err(Failure::Unavailable);
        }
        let core_id = self.config().core_id.as_ref().ok_or(Failure::Unavailable)?;
        let target = self.endpoint.directory.join("roon-token.json");
        if fs::symlink_metadata(&target).is_ok() {
            let _ = secure(&target, 1)?;
        }
        let temporary = self
            .endpoint
            .directory
            .join(format!(".roon-token-{}.tmp", uuid::Uuid::new_v4()));
        let result = (|| {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .custom_flags(0x100)
                .open(&temporary)
                .map_err(|_| Failure::Unavailable)?;
            let body = serde_json::to_vec(&Token {
                core_id: core_id.clone(),
                token: token.into(),
            })
            .map_err(|_| Failure::Unavailable)?;
            file.write_all(&body).map_err(|_| Failure::Unavailable)?;
            file.sync_all().map_err(|_| Failure::Unavailable)?;
            self.verify()?;
            fs::rename(&temporary, &target).map_err(|_| Failure::Unavailable)
        })();
        let _ = fs::remove_file(&temporary);
        result
    }
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Token {
    core_id: String,
    token: String,
}
fn io_failure(failure: Failure) -> io::Error {
    io::Error::new(
        match failure {
            Failure::Cancelled => io::ErrorKind::ConnectionAborted,
            Failure::Timeout => io::ErrorKind::TimedOut,
            _ => io::ErrorKind::PermissionDenied,
        },
        "Local media transport unavailable",
    )
}
pub(super) fn failure(error: &io::Error) -> Failure {
    match error.kind() {
        io::ErrorKind::ConnectionAborted => Failure::Cancelled,
        io::ErrorKind::TimedOut => Failure::Timeout,
        _ => Failure::Unavailable,
    }
}
impl Read for Transport<'_> {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if output.is_empty() {
            return Ok(0);
        }
        loop {
            self.check().map_err(io_failure)?;
            if self.bytes >= 2 * 1024 * 1024 {
                return Err(io_failure(Failure::Unavailable));
            }
            let limit = output.len().min(2 * 1024 * 1024 - self.bytes);
            match self.socket.read(&mut output[..limit]) {
                Ok(count) => {
                    self.bytes += count;
                    return Ok(count);
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(3))
                }
                Err(e) => return Err(e),
            }
        }
    }
}
impl Write for Transport<'_> {
    fn write(&mut self, input: &[u8]) -> io::Result<usize> {
        loop {
            self.check().map_err(io_failure)?;
            match self.socket.write(input) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(3))
                }
                other => return other,
            }
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        self.check().map_err(io_failure)
    }
}
pub(super) fn configured() -> bool {
    directory().is_some_and(|d| {
        [Producer::Roon, Producer::Clementine]
            .iter()
            .any(|p| fs::symlink_metadata(d.join(format!("{}.json", p.name()))).is_ok())
    })
}
fn run(
    transport: Transport<'_>,
    expected: Option<(&Snapshot, Control)>,
) -> Result<Option<Snapshot>, Failure> {
    match transport.config().producer {
        Producer::Roon => roon::run(transport, expected),
        Producer::Clementine => clementine::run(transport, expected),
    }
}
#[derive(Default)]
pub(super) struct Providers {
    generation: Option<u64>,
    suspended: [Option<Failure>; 2],
}
impl Providers {
    pub fn query_before(
        &mut self,
        generation: u64,
        valid: &dyn Fn() -> bool,
        deadline: Instant,
    ) -> Result<super::super::read_policy::Reading, Failure> {
        if self.generation != Some(generation) {
            self.generation = Some(generation);
            self.suspended.fill(None);
        }
        let mut track = None;
        let producers = [Producer::Roon, Producer::Clementine];
        for (index, producer) in producers.into_iter().enumerate() {
            if self.suspended[index].is_some() {
                continue;
            }
            let Some(endpoint) = load(producer)? else {
                continue;
            };
            let remaining = deadline.saturating_duration_since(Instant::now());
            let end = deadline.min(Instant::now() + remaining / (producers.len() - index) as u32);
            let read = (|| {
                let Some(transport) = Transport::connect(endpoint.clone(), None, valid, end)?
                else {
                    return Ok(None);
                };
                let peer = transport.peer().clone();
                let read = run(transport, None)?;
                endpoint.current()?;
                live(valid, end)?;
                if !auth::media_alive(&peer) {
                    return Err(Failure::Changed);
                }
                Ok(read.map(|read| Track {
                    app: producer.app().into(),
                    pid: peer.pid(),
                    launch: peer.launch(),
                    track: read.key.clone(),
                    title: read.title.clone(),
                    artist: read.artist.clone(),
                    playing: read.playing,
                    browser: None,
                    companion: None,
                    ipc: Some(super::Identity::Local(Box::new(Identity {
                        endpoint,
                        peer,
                        snapshot: read,
                    }))),
                    art: None,
                    artwork_url: None,
                }))
            })();
            match read {
                Ok(read) => track = super::super::select(track, read)?,
                Err(e @ (Failure::Denied | Failure::Timeout)) => self.suspended[index] = Some(e),
                Err(e) => return Err(e),
            }
        }
        Ok(super::super::read_policy::Reading {
            track,
            native_warning: self.suspended.iter().flatten().copied().next(),
        })
    }
}
pub(super) fn accepts(track: &Track, id: &Identity) -> bool {
    id.endpoint.config.producer.app() == track.app
        && id.peer.pid() == track.pid
        && id.peer.launch() == track.launch
        && id.snapshot.key == track.track
        && id.snapshot.title == track.title
        && id.snapshot.artist == track.artist
        && id.snapshot.playing == track.playing
}
pub(super) fn label(id: &Identity) -> &'static str {
    id.endpoint.config.producer.label()
}
pub(super) fn capabilities(id: &Identity) -> (bool, bool, bool) {
    (
        id.snapshot.can_next,
        id.snapshot.can_previous,
        id.snapshot.reported,
    )
}
pub(super) fn control(
    track: &Track,
    id: &Identity,
    control: Control,
    valid: &dyn Fn() -> bool,
) -> Result<(), Failure> {
    if !accepts(track, id) {
        return Err(Failure::Changed);
    }
    let Some(transport) = Transport::connect(
        id.endpoint.clone(),
        Some(&id.peer),
        valid,
        Instant::now() + super::super::TIMEOUT,
    )?
    else {
        return Err(Failure::Changed);
    };
    run(transport, Some((&id.snapshot, control))).map(|_| ())
}

pub(super) fn configure_roon() -> Result<(), Failure> {
    let endpoint = load_mode(Producer::Roon, true)?.ok_or(Failure::Unavailable)?;
    let valid = || true;
    let transport = Transport::connect(
        endpoint.clone(),
        None,
        &valid,
        Instant::now() + Duration::from_secs(120),
    )?
    .ok_or(Failure::Unavailable)?;
    println!(
        "Enable Neb local zone controls in Roon Settings → Extensions. Waiting up to two minutes."
    );
    let (core, zones) = roon::discover(transport)?;
    if zones.is_empty() {
        return Err(Failure::Unavailable);
    }
    for (index, (_, label)) in zones.iter().enumerate() {
        println!("{}: {}", index + 1, label);
    }
    println!("Enter the number of the one zone Neb may control:");
    let mut answer = String::new();
    std::io::BufRead::read_line(
        &mut std::io::BufReader::new(std::io::stdin().take(32)),
        &mut answer,
    )
    .map_err(|_| Failure::Unavailable)?;
    let selected = answer
        .trim()
        .parse::<usize>()
        .ok()
        .filter(|v| *v > 0 && *v <= zones.len())
        .ok_or(Failure::Unavailable)?;
    let mut config = endpoint.config.clone();
    config.core_id = Some(core);
    config.zone_id = Some(zones[selected - 1].0.clone());
    if !config.valid(Producer::Roon) {
        return Err(Failure::Unavailable);
    }
    endpoint.current()?;
    let temporary = endpoint
        .directory
        .join(format!(".roon-setup-{}.tmp", uuid::Uuid::new_v4()));
    let outcome = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(0x100)
            .open(&temporary)
            .map_err(|_| Failure::Unavailable)?;
        file.write_all(&serde_json::to_vec(&config).map_err(|_| Failure::Unavailable)?)
            .map_err(|_| Failure::Unavailable)?;
        file.sync_all().map_err(|_| Failure::Unavailable)?;
        endpoint.current()?;
        fs::rename(&temporary, &endpoint.file).map_err(|_| Failure::Unavailable)
    })();
    let _ = fs::remove_file(temporary);
    outcome?;
    println!("Pinned one local Roon core and zone. No playback command was sent.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn config() -> Config {
        serde_json::from_value(json!({"version":1,"producer":"roon","executable":"/Applications/RoonServer.app/Contents/MacOS/RoonAppliance","identifier":"com.roon.RoonAppliance","codeHash":"a".repeat(40),"port":9330,"coreId":"exact-core","zoneId":"exact-zone"})).unwrap()
    }
    #[test]
    fn loopback_configuration_requires_exact_code_core_zone_and_bounded_port() {
        assert!(config().valid(Producer::Roon));
        for field in 0..7 {
            let mut value = config();
            match field {
                0 => value.port = 0,
                1 => value.core_id = None,
                2 => value.zone_id = Some("".into()),
                3 => value.identifier = "unexpected\nidentifier".into(),
                4 => value.code_hash = "A".repeat(40),
                5 => value.executable = "relative".into(),
                _ => value.auth_code = Some(123456),
            }
            assert!(!value.valid(Producer::Roon));
        }
        let mut value = config();
        value.producer = Producer::Clementine;
        value.core_id = None;
        value.zone_id = None;
        value.auth_code = Some(123456);
        assert!(value.valid(Producer::Clementine));
        value.auth_code = None;
        assert!(!value.valid(Producer::Clementine));
        let mut value = serde_json::to_value(json!({"version":1,"producer":"roon","executable":"/synthetic/mpv","identifier":"mpv","codeHash":"a".repeat(40),"port":9330,"coreId":"c","zoneId":"z"})).unwrap();
        value["host"] = json!("example.com");
        assert!(serde_json::from_value::<Config>(value).is_err());
    }
    #[test]
    fn cancellation_is_terminal_for_standard_read_exact_and_write_all() {
        assert_eq!(failure(&io_failure(Failure::Cancelled)), Failure::Cancelled);
        assert_eq!(
            io_failure(Failure::Cancelled).kind(),
            io::ErrorKind::ConnectionAborted
        );
        assert_eq!(failure(&io_failure(Failure::Timeout)), Failure::Timeout);
    }
    #[test]
    fn local_pins_refuse_links_permissions_replaced_files_and_changed_secret_values() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let directory =
            std::env::temp_dir().join(format!("neb-local-pin-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&directory).unwrap();
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
        let file = directory.join("roon.json");
        let bytes = b"synthetic pin, not a real credential";
        fs::write(&file, bytes).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        let endpoint = Endpoint {
            config: config(),
            file: file.clone(),
            directory: directory.clone(),
            directory_stamp: Stamp::of(&secure(&directory, 0).unwrap()),
            file_stamp: Stamp::of(&secure(&file, 1).unwrap()),
            contents: Sha256::digest(bytes).into(),
        };
        assert_eq!(endpoint.current(), Ok(()));
        fs::write(&file, b"modified pin").unwrap();
        assert_eq!(endpoint.current(), Err(Failure::Changed));
        fs::write(&file, bytes).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(endpoint.current().is_err());
        fs::remove_file(&file).unwrap();
        symlink(directory.join("target"), &file).unwrap();
        assert!(endpoint.current().is_err());
        fs::remove_dir_all(directory).unwrap();
    }
}
