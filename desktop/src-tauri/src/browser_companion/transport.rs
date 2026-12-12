//! Authenticated socket lifecycle and deadline-bound request exchange for the pairing broker.
use super::*;
use std::{os::unix::net::UnixListener, sync::atomic::Ordering};

/// Nonblocking I/O with one absolute deadline. Darwin rejects SO_RCVTIMEO updates after
/// a peer closes, even with a valid buffered frame. poll also lets us read that final frame
/// without changing socket timeout options or allowing fragmented input to extend the budget.
struct DeadlineIo<'a> {
    socket: &'a mut UnixStream,
    deadline: Instant,
}
#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}
unsafe extern "C" {
    fn poll(fds: *mut PollFd, count: u32, timeout_ms: i32) -> i32;
}
impl<'a> DeadlineIo<'a> {
    fn new(socket: &'a mut UnixStream, deadline: Instant) -> io::Result<Self> {
        socket.set_nonblocking(true)?;
        Ok(Self { socket, deadline })
    }
    fn wait(&self, events: i16) -> io::Result<()> {
        use std::os::fd::AsRawFd;
        loop {
            let remaining = self
                .deadline
                .checked_duration_since(Instant::now())
                .ok_or_else(|| io::Error::from(io::ErrorKind::TimedOut))?;
            let milliseconds = remaining
                .as_millis()
                .saturating_add(1)
                .min(i32::MAX as u128) as i32;
            let mut fd = PollFd {
                fd: self.socket.as_raw_fd(),
                events,
                revents: 0,
            };
            let ready = unsafe { poll(&mut fd, 1, milliseconds) };
            if Instant::now() >= self.deadline {
                return Err(io::ErrorKind::TimedOut.into());
            }
            if ready > 0 {
                if fd.revents & 0x20 != 0 {
                    return Err(io::ErrorKind::InvalidInput.into());
                }
                // HUP/ERR still permit a final buffered read; the actual I/O reports EOF/error.
                return Ok(());
            }
            if ready == 0 {
                continue;
            }
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
    }
}
impl Read for DeadlineIo<'_> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        loop {
            self.wait(1)?;
            match self.socket.read(bytes) {
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) =>
                {
                    continue
                }
                result => return result,
            }
        }
    }
}
impl Write for DeadlineIo<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        loop {
            self.wait(4)?;
            match self.socket.write(bytes) {
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) =>
                {
                    continue
                }
                result => return result,
            }
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        self.socket.flush()
    }
}
fn exchange(
    socket: &mut UnixStream,
    request: wire::Request,
    guard: &mut wire::ReplyGuard,
    deadline: Instant,
    kind: ListenerKind,
    wake: Option<(i32, u64)>,
) -> io::Result<wire::Response> {
    let mut stream = DeadlineIo::new(socket, deadline)?;
    let mut wake_expiry = None;
    let write = match kind {
        ListenerKind::Classic => {
            wire::write_message(&mut stream, &wire::Message::Request(request.clone()))
        }
        ListenerKind::Safari => {
            let (frame, expires) = safari::request_frame(&request, deadline)?;
            wake_expiry = Some(expires);
            wire::write_frame(&mut stream, &frame)
        }
    };
    write.map_err(|e| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Browser request framing failed: {e:?}"),
        )
    })?;
    if let Some(expires) = wake_expiry {
        safari::wake_background(wake, expires);
    }
    let Some(wire::Message::Response(response)) = wire::read_message(&mut stream).map_err(|e| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Browser reply framing failed: {e:?}"),
        )
    })?
    else {
        return Err(invalid());
    };
    if Instant::now() >= deadline {
        return Err(unavailable());
    }
    guard.accept(&request, &response).map_err(|e| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Browser reply identity failed: {e:?}"),
        )
    })?;
    Ok(response)
}
/// Capture and media own independent cancellation counters. The wire epoch belongs to
/// this serialized connection; the validated reply is mapped back only to its native job.
fn exchange_job(
    socket: &mut UnixStream,
    mut request: wire::Request,
    sequence: u64,
    guard: &mut wire::ReplyGuard,
    deadline: Instant,
    kind: ListenerKind,
    wake: Option<(i32, u64)>,
) -> io::Result<wire::Response> {
    let caller_generation = request.generation;
    request.sequence = sequence;
    request.generation = sequence;
    let mut response = exchange(socket, request, guard, deadline, kind, wake)?;
    response.generation = caller_generation;
    Ok(response)
}
fn idle_socket_is_open(socket: &UnixStream) -> bool {
    use std::{ffi::c_void, os::fd::AsRawFd};
    unsafe extern "C" {
        fn recv(fd: i32, buffer: *mut c_void, length: usize, flags: i32) -> isize;
    }
    let mut byte = 0u8;
    let result = unsafe {
        recv(
            socket.as_raw_fd(),
            (&mut byte as *mut u8).cast(),
            1,
            2 | 0x80,
        )
    };
    // EOF or unsolicited bytes invalidate the connection; only an empty, open socket waits.
    result < 0 && io::Error::last_os_error().kind() == io::ErrorKind::WouldBlock
}
fn configured_origin(origin: &str) -> bool {
    let Ok(config) =
        serde_json::from_str::<wire::HostConfig>(include_str!("../../browser-companion.json"))
    else {
        return false;
    };
    config.validate().is_ok()
        && (config.firefox_addon_ids.iter().any(|id| id == origin)
            || config
                .chrome_extension_ids
                .iter()
                .any(|id| origin == format!("chrome-extension://{id}/")))
}
#[derive(Clone, Copy)]
pub(super) enum ListenerKind {
    Classic,
    Safari,
}
fn serve(server: &Arc<Server>, mut socket: UnixStream, kind: ListenerKind) -> io::Result<()> {
    let classic_peer = match kind {
        ListenerKind::Classic => Some(auth::authenticate_host(&socket)?),
        ListenerKind::Safari => {
            auth::authenticate_safari_extension(&socket)?;
            None
        }
    };
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut stream = DeadlineIo::new(&mut socket, deadline)?;
    let first = wire::read_message(&mut stream).map_err(|_| invalid())?;
    let (peer, origin, hello, pair_requested) = match (kind, first) {
        (ListenerKind::Classic, Some(wire::Message::HostHello(host))) => {
            if !configured_origin(&host.origin) {
                return Err(denied());
            }
            let (hello, pair) = match wire::read_message(&mut stream).map_err(|_| invalid())? {
                Some(wire::Message::Hello(hello)) => (hello, false),
                Some(wire::Message::Pair(hello)) => (hello, true),
                _ => return Err(invalid()),
            };
            (classic_peer.ok_or_else(denied)?, host.origin, hello, pair)
        }
        (ListenerKind::Safari, Some(wire::Message::SafariHostHello(host))) => {
            let peer = auth::authenticate_safari_browser(
                &socket,
                host.host_pid,
                host.host_launch_unix_ms,
            )?;
            let (hello, origin) = safari::identity(&host)?;
            // The socket is still owned by the exact extension after host validation.
            auth::authenticate_safari_extension(&socket)?;
            (peer, origin, hello, host.pair_requested)
        }
        _ => return Err(invalid()),
    };
    let wake = peer.safari_wake_target();
    let id = random_id();
    let pairing_id = random_id();
    if !wire::is_id(&id) || !wire::is_id(&pairing_id) || !auth::browser_alive(&peer) {
        return Err(denied());
    }
    let identity = Pairing {
        pairing_id,
        browser_identifier: peer.identifier.clone(),
        team: peer.team.clone(),
        origin,
        profile_id: hello.profile_id.clone(),
    };
    let (tx, rx) = mpsc::sync_channel(1);
    {
        let mut state = server.state.lock().map_err(|_| unavailable())?;
        if !pair_requested && !trusted(&state.registry, &identity) {
            return Err(denied());
        }
        // A new authenticated connection for this exact profile replaces its previous epoch.
        state.connections.retain(|_, c| {
            if same_identity(&c.identity, &identity) {
                let _ = c.socket.shutdown(Shutdown::Both);
                false
            } else {
                true
            }
        });
        state.connections.insert(
            id.clone(),
            Connection {
                peer,
                identity,
                pair_requested,
                pending_until: Instant::now() + PAIR_TIMEOUT,
                queue: tx,
                socket: socket.try_clone()?,
            },
        );
    }
    let result = connection_loop(server, &id, &hello.profile_id, &mut socket, rx, kind, wake);
    let _ = socket.shutdown(Shutdown::Both);
    if let Ok(mut state) = server.state.lock() {
        state.connections.remove(&id);
    }
    result
}
fn connection_loop(
    server: &Arc<Server>,
    id: &str,
    profile: &str,
    socket: &mut UnixStream,
    rx: mpsc::Receiver<Work>,
    kind: ListenerKind,
    wake: Option<(i32, u64)>,
) -> io::Result<()> {
    let mut guard = wire::ReplyGuard::new(profile).map_err(|_| invalid())?;
    let mut sequence = 0u64;
    let mut warmed = false;
    loop {
        if !idle_socket_is_open(socket) {
            return Err(unavailable());
        }
        let current = server.current(id);
        if !current {
            let state = server.state.lock().map_err(|_| unavailable())?;
            let c = state.connections.get(id).ok_or_else(unavailable)?;
            if !c.pair_requested
                || Instant::now() >= c.pending_until
                || !auth::browser_alive(&c.peer)
            {
                return Err(denied());
            }
        }
        if current && !warmed {
            sequence = sequence.checked_add(1).ok_or_else(invalid)?;
            let request = wire::Request {
                version: wire::VERSION,
                nonce: random_id(),
                generation: 1,
                sequence,
                profile_id: profile.into(),
                operation: wire::Operation::Probe,
                window_id: None,
                tab_id: None,
                document_id: None,
                media_id: None,
                action: None,
            };
            exchange(
                socket,
                request,
                &mut guard,
                Instant::now() + REQUEST_TIMEOUT,
                kind,
                wake,
            )?;
            warmed = true;
        }
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(work) => {
                if !server.current(id) || !work.live() {
                    let _ = work.reply.send(Err(denied()));
                    continue;
                }
                sequence = sequence.checked_add(1).ok_or_else(invalid)?;
                let result = exchange_job(
                    socket,
                    work.request,
                    sequence,
                    &mut guard,
                    work.deadline,
                    kind,
                    wake,
                );
                let fatal = result.is_err();
                let _ = work.reply.send(result);
                if fatal {
                    return Err(unavailable());
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}
fn prepare_directory(path: &Path) -> io::Result<()> {
    if let Err(e) = fs::create_dir(path) {
        if e.kind() != io::ErrorKind::AlreadyExists {
            return Err(e);
        }
    }
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_dir()
        || metadata.file_type().is_symlink()
        || metadata.uid() != unsafe { geteuid() }
    {
        return Err(denied());
    }
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    secure_metadata(path, true)
}
pub(super) fn bind_socket(path: &Path) -> io::Result<UnixListener> {
    if let Ok(before) = fs::symlink_metadata(path) {
        if !before.file_type().is_socket() || before.uid() != unsafe { geteuid() } {
            return Err(denied());
        }
        match UnixStream::connect(path) {
            Ok(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::AddrInUse,
                    "Browser companion already running",
                ))
            }
            Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => {}
            Err(e) => return Err(e),
        }
        let after = fs::symlink_metadata(path)?;
        if before.ino() != after.ino()
            || before.dev() != after.dev()
            || !after.file_type().is_socket()
        {
            return Err(denied());
        }
        fs::remove_file(path)?;
    }
    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}
pub fn start() -> io::Result<Arc<Server>> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(denied)?;
    let mut parent = home.clone();
    for part in ["Library", "Application Support"] {
        parent.push(part);
        let m = fs::symlink_metadata(&parent)?;
        if !m.is_dir()
            || m.file_type().is_symlink()
            || m.uid() != unsafe { geteuid() }
            || m.mode() & 0o022 != 0
        {
            return Err(denied());
        }
    }
    let directory = parent.join("app.mew.desktop");
    prepare_directory(&directory)?;
    let registry_path = directory.join("browser-pairings.json");
    let registry = load_registry(&registry_path)?;
    let socket_path = directory.join("browser.sock");
    let listener = bind_socket(&socket_path)?;
    let server = Arc::new(Server {
        registry_path,
        socket_inode: fs::symlink_metadata(&socket_path)?.ino(),
        socket_path,
        state: Mutex::new(State {
            registry,
            connections: HashMap::new(),
        }),
        clients: AtomicUsize::new(0),
        safari: Mutex::new(safari::Endpoint::default()),
    });
    spawn_listener(&server, listener, ListenerKind::Classic)?;
    // Safari is optional: missing App Group setup must not disable the existing browsers.
    safari::start(&server);
    Ok(server)
}
pub(super) fn spawn_listener(
    server: &Arc<Server>,
    listener: UnixListener,
    kind: ListenerKind,
) -> io::Result<()> {
    let weak = Arc::downgrade(server);
    std::thread::Builder::new()
        .name("neb-browser-listener".into())
        .spawn(move || loop {
            let Some(server) = weak.upgrade() else {
                break;
            };
            match listener.accept() {
                Ok((socket, _)) => {
                    if server.clients.fetch_add(1, Ordering::AcqRel) >= MAX_CLIENTS {
                        server.clients.fetch_sub(1, Ordering::AcqRel);
                        continue;
                    }
                    let handle = server.clone();
                    if std::thread::Builder::new()
                        .name("neb-browser-profile".into())
                        .spawn(move || {
                            let _ = serve(&handle, socket, kind);
                            handle.clients.fetch_sub(1, Ordering::AcqRel);
                        })
                        .is_err()
                    {
                        server.clients.fetch_sub(1, Ordering::AcqRel);
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    drop(server);
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(_) => break,
            }
        })?;
    Ok(())
}

#[cfg(test)]
mod transport_tests {
    use super::*;
    fn request(sequence: u64) -> wire::Request {
        wire::Request {
            version: 1,
            nonce: "1".repeat(32),
            generation: 3,
            sequence,
            profile_id: "2".repeat(32),
            operation: wire::Operation::Probe,
            window_id: None,
            tab_id: None,
            document_id: None,
            media_id: None,
            action: None,
        }
    }
    #[test]
    fn complete_buffered_reply_remains_readable_after_peer_closes() {
        let (mut app, mut extension) = UnixStream::pair().unwrap();
        let r = request(1);
        let response = wire::Response {
            version: 1,
            nonce: r.nonce,
            generation: r.generation,
            sequence: r.sequence,
            profile_id: r.profile_id,
            status: wire::Status::Error,
            window: None,
            media: None,
            discovered: None,
            error: Some(wire::ErrorCode::NoMedia),
        };
        wire::write_message(&mut extension, &wire::Message::Response(response)).unwrap();
        drop(extension);
        let mut stream =
            DeadlineIo::new(&mut app, Instant::now() + Duration::from_secs(1)).unwrap();
        assert!(matches!(
            wire::read_message(&mut stream),
            Ok(Some(wire::Message::Response(_)))
        ));
        assert!(matches!(wire::read_message(&mut stream), Ok(None)));
    }
    #[test]
    fn independent_native_generations_share_one_monotonic_wire_epoch() {
        let (mut app, mut extension) = UnixStream::pair().unwrap();
        let worker = std::thread::spawn(move || {
            for epoch in [1, 2] {
                let Some(wire::Message::Request(r)) = wire::read_message(&mut extension).unwrap()
                else {
                    panic!("request required")
                };
                assert_eq!(r.generation, epoch);
                assert_eq!(r.sequence, epoch);
                wire::write_message(
                    &mut extension,
                    &wire::Message::Response(wire::Response {
                        version: 1,
                        nonce: r.nonce,
                        generation: r.generation,
                        sequence: r.sequence,
                        profile_id: r.profile_id,
                        status: wire::Status::Error,
                        window: None,
                        media: None,
                        discovered: None,
                        error: Some(wire::ErrorCode::NoMedia),
                    }),
                )
                .unwrap();
            }
        });
        let mut guard = wire::ReplyGuard::new(&"2".repeat(32)).unwrap();
        for (sequence, generation) in [(1, 10), (2, 2)] {
            let mut r = request(1);
            r.generation = generation;
            let response = exchange_job(
                &mut app,
                r,
                sequence,
                &mut guard,
                Instant::now() + Duration::from_secs(2),
                ListenerKind::Classic,
                None,
            )
            .unwrap();
            assert_eq!(response.generation, generation);
        }
        worker.join().unwrap();
    }
    #[test]
    fn safari_exchange_wraps_the_actual_deadline_and_keeps_reply_guard_identity() {
        let (mut app, mut extension) = UnixStream::pair().unwrap();
        let worker = std::thread::spawn(move || {
            let bytes = wire::read_frame(&mut extension).unwrap().unwrap();
            let envelope: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(envelope["type"], "safariRequest");
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis();
            assert!(envelope["deadlineUnixMs"].as_u64().unwrap() as u128 >= now);
            let mut r: wire::Request = serde_json::from_value(envelope["request"].clone()).unwrap();
            r.validate().unwrap();
            // A signed transport is still not permission to substitute another request's reply.
            r.nonce = "9".repeat(32);
            wire::write_message(
                &mut extension,
                &wire::Message::Response(wire::Response {
                    version: 1,
                    nonce: r.nonce,
                    generation: r.generation,
                    sequence: r.sequence,
                    profile_id: r.profile_id,
                    status: wire::Status::Error,
                    window: None,
                    media: None,
                    discovered: None,
                    error: Some(wire::ErrorCode::NoMedia),
                }),
            )
            .unwrap();
        });
        let mut guard = wire::ReplyGuard::new(&"2".repeat(32)).unwrap();
        assert!(exchange_job(
            &mut app,
            request(1),
            1,
            &mut guard,
            Instant::now() + Duration::from_secs(2),
            ListenerKind::Safari,
            None
        )
        .is_err());
        worker.join().unwrap();
    }
    #[test]
    fn error_reply_is_bound_and_consumes_sequence_without_becoming_proof() {
        let (mut app, mut extension) = UnixStream::pair().unwrap();
        let worker = std::thread::spawn(move || {
            for _ in 0..2 {
                let Some(wire::Message::Request(r)) = wire::read_message(&mut extension).unwrap()
                else {
                    panic!("request required")
                };
                let response = wire::Response {
                    version: 1,
                    nonce: r.nonce,
                    generation: r.generation,
                    sequence: r.sequence,
                    profile_id: r.profile_id,
                    status: wire::Status::Error,
                    window: None,
                    media: None,
                    discovered: None,
                    error: Some(wire::ErrorCode::Private),
                };
                wire::write_message(&mut extension, &wire::Message::Response(response)).unwrap();
            }
        });
        let mut guard = wire::ReplyGuard::new(&"2".repeat(32)).unwrap();
        let response = exchange(
            &mut app,
            request(1),
            &mut guard,
            Instant::now() + Duration::from_secs(1),
            ListenerKind::Classic,
            None,
        )
        .unwrap();
        assert_eq!(response.status, wire::Status::Error);
        assert!(response.window.is_none());
        assert!(exchange(
            &mut app,
            request(1),
            &mut guard,
            Instant::now() + Duration::from_secs(1),
            ListenerKind::Classic,
            None,
        )
        .is_err());
        worker.join().unwrap();
    }
    #[test]
    fn fragmented_frame_cannot_extend_the_native_deadline() {
        let (mut app, mut extension) = UnixStream::pair().unwrap();
        let worker = std::thread::spawn(move || {
            let _ = wire::read_message(&mut extension).unwrap();
            extension.write_all(&[100]).unwrap();
            std::thread::sleep(Duration::from_millis(150));
        });
        let start = Instant::now();
        let mut guard = wire::ReplyGuard::new(&"2".repeat(32)).unwrap();
        assert!(exchange(
            &mut app,
            request(1),
            &mut guard,
            start + Duration::from_millis(30),
            ListenerKind::Classic,
            None,
        )
        .is_err());
        assert!(start.elapsed() < Duration::from_millis(130));
        worker.join().unwrap();
    }
    #[test]
    fn stale_socket_cleanup_never_unlinks_a_live_listener_or_regular_file() {
        let dir = PathBuf::from("/tmp").join(format!("neb-broker-socket-{}", random_id()));
        prepare_directory(&dir).unwrap();
        let path = dir.join("browser.sock");
        let listener = bind_socket(&path).unwrap();
        assert!(bind_socket(&path).is_err());
        assert!(path.exists());
        drop(listener);
        let listener = bind_socket(&path).unwrap();
        drop(listener);
        fs::remove_file(&path).unwrap();
        fs::write(&path, b"unrelated").unwrap();
        assert!(bind_socket(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"unrelated");
        fs::remove_dir_all(dir).unwrap();
    }
}
