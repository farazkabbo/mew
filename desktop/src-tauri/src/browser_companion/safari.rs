//! Optional Safari endpoint. App Group access and mutual native identity are required.
#[path = "safari_identity.rs"]
mod identity;
#[cfg(not(test))]
unsafe extern "C" {
    fn neb_safari_wake(pid: i32, launch_unix_ms: u64, expires_unix_ms: u64);
}
pub(super) fn wake_background(target: Option<(i32, u64)>, expires: u64) {
    // Synthetic tests never message a browser. The optional hint has no request payload.
    #[cfg(not(test))]
    if let Some((pid, launch)) = target {
        unsafe { neb_safari_wake(pid, launch, expires) };
    }
    #[cfg(test)]
    let _ = (target, expires);
}
use super::*;
use objc2_foundation::{NSBundle, NSFileManager, NSString};

#[derive(Clone, Serialize)]
pub struct Status {
    pub available: bool,
    pub message: &'static str,
}
impl Default for Status {
    fn default() -> Self {
        Self {
            available: false,
            message: "Safari companion is not configured in this build.",
        }
    }
}
#[derive(Default)]
pub(super) struct Endpoint {
    path: Option<PathBuf>,
    inode: u64,
    status: Status,
}
impl Endpoint {
    pub fn status(&self) -> Status {
        self.status.clone()
    }
}
impl Drop for Endpoint {
    fn drop(&mut self) {
        if let Some(path) = &self.path {
            if fs::symlink_metadata(path).is_ok_and(|m| {
                m.ino() == self.inode
                    && m.file_type().is_socket()
                    && m.uid() == unsafe { geteuid() }
            }) {
                let _ = fs::remove_file(path);
            }
        }
    }
}
pub(super) fn identity(host: &wire::SafariHostHello) -> io::Result<(wire::Hello, String)> {
    host.validate().map_err(|_| invalid())?;
    Ok((
        wire::Hello {
            version: wire::VERSION,
            profile_id: identity::profile_id(&host.os_profile, &host.profile_id)
                .ok_or_else(invalid)?,
        },
        identity::origin(&host.os_profile).ok_or_else(invalid)?,
    ))
}
fn configured_group() -> io::Result<Option<String>> {
    let Some(value) =
        NSBundle::mainBundle().objectForInfoDictionaryKey(&NSString::from_str("NebSafariAppGroup"))
    else {
        return Ok(None);
    };
    let value = value
        .downcast::<NSString>()
        .map_err(|_| denied())?
        .to_string();
    auth::require_app_group(&value)?;
    Ok(Some(value))
}
fn endpoint_path(group: &str) -> io::Result<PathBuf> {
    let url = NSFileManager::defaultManager()
        .containerURLForSecurityApplicationGroupIdentifier(&NSString::from_str(group))
        .ok_or_else(denied)?;
    let directory = PathBuf::from(url.path().ok_or_else(denied)?.to_string()).canonicalize()?;
    let metadata = fs::symlink_metadata(&directory)?;
    if !metadata.is_dir()
        || metadata.file_type().is_symlink()
        || metadata.uid() != unsafe { geteuid() }
        || metadata.mode() & 0o022 != 0
    {
        return Err(denied());
    }
    // Do not chmod or remove the OS-managed group root. Only this fixed socket is owned here.
    Ok(directory.join("neb-safari.sock"))
}
pub(super) fn start(server: &Arc<Server>) {
    let result = (|| -> io::Result<Option<Endpoint>> {
        let Some(group) = configured_group()? else {
            return Ok(None);
        };
        let path = endpoint_path(&group)?;
        let listener = transport::bind_socket(&path)?;
        let endpoint = Endpoint {
            inode: fs::symlink_metadata(&path)?.ino(),
            path: Some(path),
            status: Status {
                available: true,
                message: "Enable Neb in Safari Settings → Extensions, then pair this profile.",
            },
        };
        transport::spawn_listener(server, listener, transport::ListenerKind::Safari)?;
        Ok(Some(endpoint))
    })();
    if let Ok(mut endpoint) = server.safari.lock() {
        match result {
            Ok(Some(ready)) => *endpoint = ready,
            Ok(None) => (),
            Err(_) => {
                endpoint.status = Status {
                    available: false,
                    message:
                        "Safari connection is unavailable. Check signed App Group configuration.",
                }
            }
        }
    }
}

// Safari's web/native bridge needs an absolute expiry while it awaits browser APIs.
// This is a separate envelope; classic native-messaging requests retain their original shape.
pub(super) fn request_frame(
    request: &wire::Request,
    deadline: Instant,
) -> io::Result<(Vec<u8>, u64)> {
    request.validate().map_err(|_| invalid())?;
    let remaining = deadline
        .checked_duration_since(Instant::now())
        .ok_or(io::ErrorKind::TimedOut)?;
    if remaining > Duration::from_secs(15) {
        return Err(invalid());
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| invalid())?;
    let expires = u64::try_from(now.as_millis() + remaining.as_millis()).map_err(|_| invalid())?;
    let frame = serde_json::to_vec(
        &serde_json::json!({"type":"safariRequest", "deadlineUnixMs":expires, "request":request}),
    )
    .map_err(|_| invalid())?;
    if frame.len() > wire::MAX_FRAME_BYTES {
        return Err(invalid());
    }
    Ok((frame, expires))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn request() -> wire::Request {
        wire::Request {
            version: 1,
            nonce: "1".repeat(32),
            generation: 1,
            sequence: 1,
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
    fn safari_dispatch_preserves_wire_identity_and_carries_only_the_real_remaining_deadline() {
        let request = request();
        let before = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis();
        let (frame, wake_expiry) =
            request_frame(&request, Instant::now() + Duration::from_millis(400)).unwrap();
        let value: serde_json::Value = serde_json::from_slice(&frame).unwrap();
        assert_eq!(value["type"], "safariRequest");
        assert_eq!(value["request"]["nonce"], request.nonce);
        assert_eq!(value["request"]["profileId"], request.profile_id);
        let expiry = value["deadlineUnixMs"].as_u64().unwrap() as u128;
        assert_eq!(expiry, u128::from(wake_expiry));
        assert!(expiry >= before && expiry <= before + 450);
        assert!(request_frame(&request, Instant::now() - Duration::from_millis(1)).is_err());
    }
}
