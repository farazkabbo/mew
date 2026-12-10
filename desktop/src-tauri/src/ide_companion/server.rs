use super::{
    deadline::DeadlineIo,
    protocol::{self as wire, Context, Incoming},
    *,
};
use crate::browser_companion::auth;
use std::{
    fs, io,
    os::unix::{
        fs::{FileTypeExt, MetadataExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    sync::atomic::Ordering,
};
use tauri::Emitter;
unsafe extern "C" {
    fn geteuid() -> u32;
}
fn denied() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "IDE edit refused")
}
fn directory(path: &Path) -> io::Result<()> {
    if let Err(e) = fs::create_dir(path) {
        if e.kind() != io::ErrorKind::AlreadyExists {
            return Err(e);
        }
    }
    let m = fs::symlink_metadata(path)?;
    if !m.is_dir() || m.file_type().is_symlink() || m.uid() != unsafe { geteuid() } {
        return Err(denied());
    }
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}
fn bind(path: &Path) -> io::Result<UnixListener> {
    if let Ok(m) = fs::symlink_metadata(path) {
        if !m.file_type().is_socket() || m.uid() != unsafe { geteuid() } {
            return Err(denied());
        }
        match UnixStream::connect(path) {
            Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => {}
            _ => return Err(denied()),
        }
        let after = fs::symlink_metadata(path)?;
        if m.ino() != after.ino() || m.dev() != after.dev() || !after.file_type().is_socket() {
            return Err(denied());
        }
        fs::remove_file(path)?;
    }
    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}
fn listen(app: &AppHandle, b: &Arc<Broker>, path: PathBuf, xcode: bool) -> io::Result<()> {
    let listener = bind(&path)?;
    let weak = Arc::downgrade(b);
    let app = app.clone();
    std::thread::Builder::new()
        .name("neb-ide-listener".into())
        .spawn(move || loop {
            let Some(b) = weak.upgrade() else { break };
            match listener.accept() {
                Ok((socket, _)) => {
                    if b.clients.fetch_add(1, Ordering::AcqRel) >= 4 {
                        b.clients.fetch_sub(1, Ordering::AcqRel);
                        continue;
                    }
                    let app = app.clone();
                    let worker = b.clone();
                    if std::thread::Builder::new()
                        .name("neb-ide-edit".into())
                        .spawn(move || {
                            let _ = serve(&app, &worker, socket, xcode);
                            worker.clients.fetch_sub(1, Ordering::AcqRel);
                            crate::mac_shortcut::release_escape(&app);
                        })
                        .is_err()
                    {
                        b.clients.fetch_sub(1, Ordering::AcqRel);
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    drop(b);
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(_) => break,
            }
        })?;
    Ok(())
}
fn xcode_path() -> io::Result<Option<PathBuf>> {
    use objc2_foundation::{NSBundle, NSFileManager, NSString};
    let Some(value) =
        NSBundle::mainBundle().objectForInfoDictionaryKey(&NSString::from_str("NebIDEAppGroup"))
    else {
        return Ok(None);
    };
    let group = value
        .downcast::<NSString>()
        .map_err(|_| denied())?
        .to_string();
    auth::require_app_group(&group)?;
    let url = NSFileManager::defaultManager()
        .containerURLForSecurityApplicationGroupIdentifier(&NSString::from_str(&group))
        .ok_or_else(denied)?;
    let root = PathBuf::from(url.path().ok_or_else(denied)?.to_string()).canonicalize()?;
    let m = fs::symlink_metadata(&root)?;
    if !m.is_dir() || m.uid() != unsafe { geteuid() } || m.mode() & 0o022 != 0 {
        return Err(denied());
    }
    let dir = root.join("NebIDECompanion");
    directory(&dir)?;
    Ok(Some(dir.join("ide.sock")))
}
pub(super) fn start(app: &AppHandle, b: &Arc<Broker>) -> (bool, bool) {
    let classic = (|| -> io::Result<()> {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .ok_or_else(denied)?;
        let mut parent = home;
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
        let dir = parent.join("app.mew.desktop");
        directory(&dir)?;
        listen(app, b, dir.join("ide.sock"), false)
    })()
    .is_ok();
    let xcode = xcode_path()
        .ok()
        .flatten()
        .is_some_and(|path| listen(app, b, path, true).is_ok());
    (classic, xcode)
}
fn reject(stream: &mut DeadlineIo<'_>, code: &str) -> io::Result<()> {
    wire::write(
        stream,
        &serde_json::json!({"type":"reject","version":1,"code":code}),
    )
}
fn serve(app: &AppHandle, b: &Broker, mut socket: UnixStream, xcode: bool) -> io::Result<()> {
    // Authenticate before accepting any source-edit context. Xcode reports its independently
    // verified host PID in hello; the classic helper's actual parent must equal that PID.
    let transaction_deadline = Instant::now() + Duration::from_secs(5);
    auth::require_editor_sender(&socket, xcode)?;
    let mut io = DeadlineIo::new(&mut socket, transaction_deadline)?;
    let Incoming::Hello {
        version,
        ide,
        session,
        ide_pid,
        document,
        revision,
        start,
        end,
        length,
    } = wire::read(&mut io)?
    else {
        return Err(wire::invalid());
    };
    let c = Context {
        session,
        document,
        revision,
        start,
        end,
        length,
    };
    if version != 1 || !c.valid() || ide != if xcode { "xcode" } else { "jetbrains" } {
        return Err(wire::invalid());
    }
    let peer = auth::authenticate_editor(&socket, xcode, ide_pid)?;
    let mut io = DeadlineIo::new(&mut socket, transaction_deadline)?;
    let p = {
        let mut pending = b.pending.lock().map_err(|_| denied())?;
        if pending.as_ref().is_some_and(|p| {
            !peer.matches(
                p.target.process.pid,
                &p.target.process.bundle_id,
                p.target.process.launch_time_bits,
            )
        }) {
            drop(pending);
            return reject(&mut io, "changed");
        }
        let Some(p) = pending.take() else {
            return reject(&mut io, "noPending");
        };
        p
    };
    // Taking the slot consumes it even if transport or mutation later becomes uncertain.
    if !peer.matches(
        p.target.process.pid,
        &p.target.process.bundle_id,
        p.target.process.launch_time_bits,
    ) || !live(app, b, &p)
    {
        return reject(&mut io, "changed");
    }
    let deadline = transaction_deadline.min(p.expires);
    let mut io = DeadlineIo::new(&mut socket, deadline)?;
    let outcome = super::transaction::exchange(
        &mut io,
        &c,
        std::str::from_utf8(p.text.as_slice()).map_err(|_| denied())?,
        deadline,
        || {
            peer.matches(
                p.target.process.pid,
                &p.target.process.bundle_id,
                p.target.process.launch_time_bits,
            ) && live(app, b, &p)
        },
    )?;
    notify_result(app, &p, outcome.code());
    Ok(())
}

fn notify_result(app: &AppHandle, pending: &Pending, status: &str) {
    use crate::screen::{
        action_log::{self, Kind, Outcome, Source, Step},
        page,
        sign_in::SignIn,
    };
    let code = match status {
        "applied" => "applied",
        "refused" => "refused",
        _ => "unknown",
    };
    let text = match status { "applied" => "Source edit applied. Use Undo in the IDE to reverse it.", "refused" => "The IDE refused the prepared edit. No automatic retry was made.", _ => "The IDE result is uncertain. Check the document before preparing another edit; Neb will not retry it." };
    // Never send feedback into a replacement account/session.
    if service_call::credential_stamp(app).ok() != Some(pending.account) {
        return;
    }
    let Ok(runtime) = crate::screen::mac::runtime::of(app) else {
        return;
    };
    if runtime.generation.load(Ordering::Acquire) != pending.generation {
        return;
    }
    let outcome = match status {
        "applied" => Outcome::Done,
        "refused" => Outcome::Refused,
        _ => Outcome::Failed,
    };
    action_log::one_step(
        Source::Typing,
        "Apply prepared source edit",
        Step {
            kind: Kind::Type,
            label: "IDE source buffer".into(),
            at: None,
            announced: true,
            outcome,
            at_ms: 0,
            undoable: false, // Undo belongs to the IDE, not Neb's file-rename undo queue.
        },
    );
    let app = app.clone();
    let handle = app.clone();
    let account = pending.account;
    let generation = pending.generation;
    let epoch = pending.epoch;
    let _ = app.run_on_main_thread(move || {
        if handle
            .try_state::<Arc<Broker>>()
            .is_none_or(|b| b.epoch.load(Ordering::Acquire) != epoch)
            || service_call::credential_stamp(&handle).ok() != Some(account)
            || !crate::screen::mac::runtime::of(&handle)
                .is_ok_and(|r| r.generation.load(Ordering::Acquire) == generation)
        {
            return;
        }
        let _ = handle.emit("neb-ide-edit-result", code);
        if let (Some(window), Some(signin)) = (
            handle.get_webview_window(crate::MAIN),
            handle.try_state::<SignIn>(),
        ) {
            if page::require_app_page(&window, signin.app_url()).is_ok() {
                page::dispatch(&handle, page::SAY, serde_json::json!({"text":text}));
            }
        }
    });
}
