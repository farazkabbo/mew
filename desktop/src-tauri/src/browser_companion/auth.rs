//! Mutual local peer authentication. Browser messages never substitute for OS process identity.
//! Browser/source peers retain Apple-anchored signatures; explicitly pinned media CLIs
//! use a separate loaded-code attestation and acquire no browser/source/capture authority.
use std::{
    ffi::c_void,
    io,
    os::{
        fd::AsRawFd,
        unix::{ffi::OsStrExt, net::UnixStream},
    },
    path::PathBuf,
};
type Cf = *const c_void;
#[repr(C)]
struct Range {
    location: isize,
    length: isize,
}
#[repr(C)]
#[derive(Default)]
struct BsdInfo {
    fields: [u32; 12],
    comm: [u8; 16],
    name: [u8; 32],
    tail: [u32; 6],
    seconds: u64,
    micros: u64,
}
#[link(name = "System")]
unsafe extern "C" {
    fn getpid() -> i32;
    fn geteuid() -> u32;
    fn getpeereid(fd: i32, uid: *mut u32, gid: *mut u32) -> i32;
    fn getsockopt(fd: i32, level: i32, name: i32, value: *mut c_void, len: *mut u32) -> i32;
    fn proc_pidpath(pid: i32, buffer: *mut c_void, size: u32) -> i32;
    fn proc_pidinfo(pid: i32, flavor: i32, arg: u64, buffer: *mut c_void, size: i32) -> i32;
    fn proc_listallpids(buffer: *mut c_void, size: i32) -> i32;
    fn neb_media_tcp_peer(fd: i32, pid: i32) -> i32;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(value: Cf);
    fn CFGetTypeID(value: Cf) -> usize;
    fn CFStringGetTypeID() -> usize;
    fn CFStringGetLength(value: Cf) -> isize;
    fn CFStringGetCharacters(value: Cf, range: Range, buffer: *mut u16);
    fn CFStringCreateWithBytes(
        allocator: Cf,
        bytes: *const u8,
        len: isize,
        encoding: u32,
        external: u8,
    ) -> Cf;
    fn CFNumberCreate(allocator: Cf, kind: isize, value: *const c_void) -> Cf;
    fn CFDictionaryCreateMutable(allocator: Cf, capacity: isize, keys: Cf, values: Cf) -> Cf;
    fn CFDictionarySetValue(dict: Cf, key: Cf, value: Cf);
    fn CFDictionaryGetValue(dict: Cf, key: Cf) -> Cf;
    fn CFDataGetTypeID() -> usize;
    fn CFDataGetLength(data: Cf) -> isize;
    fn CFDataGetBytePtr(data: Cf) -> *const u8;
    fn CFArrayGetCount(array: Cf) -> isize;
    fn CFArrayGetTypeID() -> usize;
    fn CFArrayGetValueAtIndex(array: Cf, index: isize) -> Cf;
    static kCFTypeDictionaryKeyCallBacks: u8;
    static kCFTypeDictionaryValueCallBacks: u8;
}
#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    static kSecGuestAttributePid: Cf;
    static kSecCodeInfoUnique: Cf;
    static kSecCodeInfoIdentifier: Cf;
    static kSecCodeInfoTeamIdentifier: Cf;
    static kSecCodeInfoCertificates: Cf;
    fn SecCodeCopyGuestWithAttributes(host: Cf, attributes: Cf, flags: u32, out: *mut Cf) -> i32;
    fn SecCodeCheckValidity(code: Cf, flags: u32, requirement: Cf) -> i32;
    fn SecCodeCopySigningInformation(code: Cf, flags: u32, out: *mut Cf) -> i32;
    fn SecRequirementCreateWithString(text: Cf, flags: u32, out: *mut Cf) -> i32;
    fn SecCertificateCopySubjectSummary(certificate: Cf) -> Cf;
    fn SecTaskCreateFromSelf(allocator: Cf) -> Cf;
    fn SecTaskCopyValueForEntitlement(task: Cf, entitlement: Cf, error: *mut Cf) -> Cf;
}
struct Owned(Cf);
impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CFRelease(self.0) }
        }
    }
}
fn denied() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "Untrusted browser companion peer",
    )
}
fn text(value: Cf) -> Option<String> {
    if value.is_null() || unsafe { CFGetTypeID(value) != CFStringGetTypeID() } {
        return None;
    }
    let len = usize::try_from(unsafe { CFStringGetLength(value) }).ok()?;
    if len == 0 || len > 512 {
        return None;
    }
    let mut units = vec![0; len];
    unsafe {
        CFStringGetCharacters(
            value,
            Range {
                location: 0,
                length: len as isize,
            },
            units.as_mut_ptr(),
        )
    };
    String::from_utf16(&units)
        .ok()
        .filter(|s| !s.chars().any(char::is_control))
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Process {
    pid: i32,
    parent: i32,
    path: PathBuf,
    start: [u64; 2],
}
fn process(pid: i32) -> io::Result<Process> {
    let mut info = BsdInfo::default();
    // Public libproc PROC_PIDTBSDINFO layout, checked against the SDK's exact structure size.
    let size = std::mem::size_of::<BsdInfo>();
    if size != 136
        || pid <= 0
        || unsafe { proc_pidinfo(pid, 3, 0, (&mut info as *mut BsdInfo).cast(), size as i32) }
            != size as i32
        || info.fields[3] != pid as u32
        || info.fields[5] != unsafe { geteuid() }
    {
        return Err(denied());
    }
    let mut buffer = [0u8; 4096];
    if unsafe { proc_pidpath(pid, buffer.as_mut_ptr().cast(), buffer.len() as u32) } <= 0 {
        return Err(denied());
    }
    let end = buffer.iter().position(|b| *b == 0).ok_or_else(denied)?;
    let path = PathBuf::from(std::ffi::OsStr::from_bytes(&buffer[..end])).canonicalize()?;
    Ok(Process {
        pid,
        parent: info.fields[4] as i32,
        path,
        start: [info.seconds, info.micros],
    })
}
struct Signature {
    code_hash: Option<String>,
    identifier: String,
    team: Option<String>,
    signer: Option<String>,
}
fn signature(pid: i32, apple_anchor: bool) -> io::Result<Signature> {
    signature_rule(pid, apple_anchor.then_some("anchor apple generic"))
}
fn signature_rule(pid: i32, rule: Option<&str>) -> io::Result<Signature> {
    unsafe {
        let number = Owned(CFNumberCreate(
            std::ptr::null(),
            3,
            (&pid as *const i32).cast(),
        ));
        let attributes = Owned(CFDictionaryCreateMutable(
            std::ptr::null(),
            0,
            (&raw const kCFTypeDictionaryKeyCallBacks).cast(),
            (&raw const kCFTypeDictionaryValueCallBacks).cast(),
        ));
        if number.0.is_null() || attributes.0.is_null() {
            return Err(denied());
        }
        CFDictionarySetValue(attributes.0, kSecGuestAttributePid, number.0);
        let mut code = std::ptr::null();
        if SecCodeCopyGuestWithAttributes(std::ptr::null(), attributes.0, 0, &mut code) != 0 {
            return Err(denied());
        }
        let code = Owned(code);
        let rule_text_value = rule.unwrap_or("");
        let rule_text = Owned(CFStringCreateWithBytes(
            std::ptr::null(),
            rule_text_value.as_ptr(),
            rule_text_value.len() as isize,
            0x08000100,
            0,
        ));
        let mut requirement = std::ptr::null();
        if rule.is_some() && SecRequirementCreateWithString(rule_text.0, 0, &mut requirement) != 0 {
            return Err(denied());
        }
        let requirement = Owned(requirement);
        if SecCodeCheckValidity(code.0, 1 << 4, requirement.0) != 0 {
            return Err(denied());
        }
        let mut information = std::ptr::null();
        if SecCodeCopySigningInformation(code.0, 1 << 1, &mut information) != 0 {
            return Err(denied());
        }
        let information = Owned(information);
        let identifier =
            text(CFDictionaryGetValue(information.0, kSecCodeInfoIdentifier)).ok_or_else(denied)?;
        let team = text(CFDictionaryGetValue(
            information.0,
            kSecCodeInfoTeamIdentifier,
        ));
        let certificates = CFDictionaryGetValue(information.0, kSecCodeInfoCertificates);
        let signer = if !certificates.is_null() && CFArrayGetCount(certificates) > 0 {
            let summary = Owned(SecCertificateCopySubjectSummary(CFArrayGetValueAtIndex(
                certificates,
                0,
            )));
            text(summary.0)
        } else {
            None
        };
        let hash = CFDictionaryGetValue(information.0, kSecCodeInfoUnique);
        let code_hash = if !hash.is_null() && CFGetTypeID(hash) == CFDataGetTypeID() {
            let len = CFDataGetLength(hash);
            let bytes = CFDataGetBytePtr(hash);
            if (20..=64).contains(&len) && !bytes.is_null() {
                Some(
                    std::slice::from_raw_parts(bytes, len as usize)
                        .iter()
                        .map(|byte| format!("{byte:02x}"))
                        .collect(),
                )
            } else {
                None
            }
        } else {
            None
        };
        Ok(Signature {
            code_hash,
            identifier,
            team,
            signer,
        })
    }
}
fn socket_peer(socket: &UnixStream) -> io::Result<i32> {
    let (mut uid, mut gid, mut pid, mut len) = (0, 0, 0i32, 4u32);
    if unsafe { getpeereid(socket.as_raw_fd(), &mut uid, &mut gid) } != 0
        || uid != unsafe { geteuid() }
        || unsafe {
            getsockopt(
                socket.as_raw_fd(),
                0,
                2,
                (&mut pid as *mut i32).cast(),
                &mut len,
            )
        } != 0
        || len != 4
        || pid <= 0
    {
        return Err(denied());
    }
    Ok(pid)
}
/// A configured media socket attests the loaded executable, never a self-reported player PID.
/// Unlike browser/source grants, an explicit media code pin may name an ad-hoc-signed CLI.
/// It grants only the fixed playback protocol; no capture, input or browser authority.
#[allow(dead_code)] // This shared source is also compiled into the browser relay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaPeer {
    process: Process,
    identifier: String,
    code_hash: String,
}
#[allow(dead_code)]
impl MediaPeer {
    pub fn pid(&self) -> i32 {
        self.process.pid
    }
    pub fn executable(&self) -> &std::path::Path {
        &self.process.path
    }
    pub fn launch(&self) -> String {
        format!("{}.{:06}", self.process.start[0], self.process.start[1])
    }
}
fn media_pin_valid(identifier: &str, code_hash: &str, executable: &std::path::Path) -> bool {
    !identifier.is_empty()
        && identifier.len() <= 512
        && !identifier.chars().any(char::is_control)
        && (40..=128).contains(&code_hash.len())
        && code_hash.len().is_multiple_of(2)
        && code_hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && executable.is_absolute()
}
#[allow(dead_code)]
pub fn authenticate_media(
    socket: &UnixStream,
    expected_identifier: &str,
    expected_code_hash: &str,
    expected_executable: &std::path::Path,
) -> io::Result<MediaPeer> {
    if !media_pin_valid(expected_identifier, expected_code_hash, expected_executable)
        || expected_executable.canonicalize()? != expected_executable
    {
        return Err(denied());
    }
    let peer = process(socket_peer(socket)?)?;
    let signed = signature(peer.pid, false)?;
    if peer.path != expected_executable
        || signed.identifier != expected_identifier
        || signed.code_hash.as_deref() != Some(expected_code_hash)
        || process(peer.pid)? != peer
    {
        return Err(denied());
    }
    Ok(MediaPeer {
        process: peer,
        identifier: signed.identifier,
        code_hash: signed.code_hash.ok_or_else(denied)?,
    })
}
#[allow(dead_code)]
pub fn media_alive(peer: &MediaPeer) -> bool {
    process(peer.process.pid).is_ok_and(|current| current == peer.process)
        && signature(peer.process.pid, false).is_ok_and(|current| {
            current.identifier == peer.identifier
                && current.code_hash.as_deref() == Some(peer.code_hash.as_str())
        })
}
/// Attest an established IPv4 loopback connection's actual server descriptor before credentials.
/// A port, protocol banner or a process merely listening on the port is insufficient.
#[allow(dead_code)]
pub fn authenticate_loopback_media(
    socket: &std::net::TcpStream,
    identifier: &str,
    code_hash: &str,
    executable: &std::path::Path,
) -> io::Result<MediaPeer> {
    if !media_pin_valid(identifier, code_hash, executable)
        || executable.canonicalize()? != executable
    {
        return Err(denied());
    }
    let count = unsafe { proc_listallpids(std::ptr::null_mut(), 0) };
    if !(1..=16384).contains(&count) {
        return Err(denied());
    }
    let mut pids = vec![0i32; count as usize + 128];
    let found = unsafe { proc_listallpids(pids.as_mut_ptr().cast(), (pids.len() * 4) as i32) };
    if found <= 0 || found as usize >= pids.len() {
        return Err(denied());
    }
    let mut matches = pids[..found as usize]
        .iter()
        .filter_map(|pid| process(*pid).ok())
        .filter(|p| p.path == executable);
    let peer = matches.next().ok_or_else(denied)?;
    if matches.next().is_some() || unsafe { neb_media_tcp_peer(socket.as_raw_fd(), peer.pid) } != 1
    {
        return Err(denied());
    }
    let signed = signature(peer.pid, false)?;
    if signed.identifier != identifier
        || signed.code_hash.as_deref() != Some(code_hash)
        || process(peer.pid)? != peer
    {
        return Err(denied());
    }
    Ok(MediaPeer {
        process: peer,
        identifier: signed.identifier,
        code_hash: signed.code_hash.ok_or_else(denied)?,
    })
}
fn same_publisher(a: Option<&str>, b: Option<&str>, development: bool) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => !a.is_empty() && a == b,
        (None, None) => development,
        _ => false,
    }
}
fn own_peer(socket: &UnixStream, expected_name: &str, identifiers: &[&str]) -> io::Result<Process> {
    let own = process(unsafe { getpid() })?;
    let peer = process(socket_peer(socket)?)?;
    let expected = own
        .path
        .parent()
        .ok_or_else(denied)?
        .join(expected_name)
        .canonicalize()?;
    if peer.path != expected {
        return Err(denied());
    }
    let ours = signature(own.pid, !cfg!(debug_assertions))?;
    let theirs = signature(peer.pid, !cfg!(debug_assertions))?;
    if !identifiers.contains(&theirs.identifier.as_str())
        || !same_publisher(
            ours.team.as_deref(),
            theirs.team.as_deref(),
            cfg!(debug_assertions),
        )
        || process(peer.pid)? != peer
    {
        return Err(denied());
    }
    Ok(peer)
}
/// The relay only forwards requests from its actual sibling app process, never a socket impostor.
#[allow(dead_code)] // Shared source: each executable uses the opposite peer-verification entrypoint.
pub fn authenticate_server(socket: &UnixStream) -> io::Result<()> {
    own_peer(socket, "mew-desktop", &["app.mew.desktop", "mew-desktop"])?;
    Ok(())
}
#[derive(Debug, Clone)]
#[allow(dead_code)] // Constructed by the desktop side of the shared authentication source.
pub struct BrowserPeer {
    pub pid: i32,
    pub identifier: String,
    pub team: String,
    pub signer: String,
    start: [u64; 2],
    path: PathBuf,
    relay: Process,
}
impl BrowserPeer {
    #[allow(dead_code)] // Only the desktop Safari listener emits optional wake hints.
    pub fn safari_wake_target(&self) -> Option<(i32, u64)> {
        if !safari_browser_identifier(&self.identifier) || self.start[1] >= 1_000_000 {
            return None;
        }
        let launch = self.start[0]
            .checked_mul(1000)?
            .checked_add(self.start[1] / 1000)?;
        (launch > 0).then_some((self.pid, launch))
    }
}
#[allow(dead_code)] // The classic helper uses only its narrower parent-browser role.
pub fn browser_identifier(id: &str) -> bool {
    relay_browser_identifier(id) || safari_browser_identifier(id)
}
fn safari_browser_identifier(id: &str) -> bool {
    matches!(id, "com.apple.Safari" | "com.apple.SafariTechnologyPreview")
}
fn safari_launch_matches(start: [u64; 2], reported_ms: u64) -> bool {
    if start[0] == 0 || start[1] >= 1_000_000 || reported_ms == 0 {
        return false;
    }
    let actual_ms = u128::from(start[0]) * 1000 + u128::from(start[1]) / 1000;
    // NSRunningApplication's floating Date may round across the adjacent millisecond.
    actual_ms.abs_diff(u128::from(reported_ms)) <= 1
}
fn relay_browser_identifier(id: &str) -> bool {
    matches!(
        id,
        "com.google.Chrome"
            | "com.google.Chrome.beta"
            | "com.google.Chrome.dev"
            | "com.google.Chrome.canary"
            | "org.chromium.Chromium"
            | "com.brave.Browser"
            | "com.brave.Browser.beta"
            | "com.brave.Browser.nightly"
            | "com.microsoft.edgemac"
            | "com.microsoft.edgemac.Beta"
            | "com.microsoft.edgemac.Dev"
            | "com.microsoft.edgemac.Canary"
            | "org.mozilla.firefox"
            | "org.mozilla.firefoxdeveloperedition"
            | "org.mozilla.nightly"
            | "net.librewolf.librewolf"
            | "app.zen-browser.zen"
            | "net.waterfox.waterfox"
            | "com.vivaldi.Vivaldi"
            | "com.operasoftware.Opera"
            | "company.thebrowser.Browser"
    )
}
/// Browser origin strings alone are forgeable. Also require the real signed relay and its
/// live, Apple-signed browser parent; the user then explicitly pairs this publisher/profile.
#[allow(dead_code)] // Shared source: each executable uses the opposite peer-verification entrypoint.
pub fn authenticate_host(socket: &UnixStream) -> io::Result<BrowserPeer> {
    let helper = own_peer(
        socket,
        "neb-browser-host",
        &["neb-browser-host", "app.mew.desktop.browser-host"],
    )?;
    let browser = process(helper.parent)?;
    let signed = signature(browser.pid, true)?;
    if !relay_browser_identifier(&signed.identifier) || process(browser.pid)? != browser {
        return Err(denied());
    }
    Ok(BrowserPeer {
        pid: browser.pid,
        identifier: signed.identifier,
        team: signed.team.ok_or_else(denied)?,
        signer: signed.signer.ok_or_else(denied)?,
        start: browser.start,
        path: browser.path,
        relay: helper,
    })
}
/// Safari's app extension is not a browser-spawned native-messaging helper. Only this exact
/// embedded executable, signature and publisher may use the separate App Group endpoint.
#[allow(dead_code)] // This authentication source is also compiled into the classic helper.
pub fn authenticate_safari_extension(socket: &UnixStream) -> io::Result<()> {
    own_peer(
        socket,
        "../PlugIns/NebSafariExtension.appex/Contents/MacOS/NebSafariExtension",
        &["app.mew.desktop.safari"],
    )?;
    Ok(())
}
#[allow(dead_code)] // The classic helper never authenticates a Safari host.
pub fn authenticate_safari_browser(
    socket: &UnixStream,
    pid: i32,
    launch_unix_ms: u64,
) -> io::Result<BrowserPeer> {
    let relay = own_peer(
        socket,
        "../PlugIns/NebSafariExtension.appex/Contents/MacOS/NebSafariExtension",
        &["app.mew.desktop.safari"],
    )?;
    let browser = process(pid)?;
    if !safari_launch_matches(browser.start, launch_unix_ms) {
        return Err(denied());
    }
    // `anchor apple generic` also permits third-party Developer ID code. Safari must be
    // Apple platform code with an exact identifier, independently of extension claims.
    let signed = signature_rule(pid, Some("anchor apple and (identifier \"com.apple.Safari\" or identifier \"com.apple.SafariTechnologyPreview\")"))?;
    if !safari_browser_identifier(&signed.identifier)
        || process(pid)? != browser
        || process(relay.pid)? != relay
    {
        return Err(denied());
    }
    Ok(BrowserPeer {
        pid,
        identifier: signed.identifier,
        team: signed.team.unwrap_or_else(|| "APPLE_PLATFORM".into()),
        signer: signed.signer.unwrap_or_else(|| "Apple platform".into()),
        start: browser.start,
        path: browser.path,
        relay,
    })
}
#[allow(dead_code)] // Only the main app creates a Safari App Group listener.
pub fn require_app_group(group: &str) -> io::Result<()> {
    let own = process(unsafe { getpid() })?;
    let signed = signature(own.pid, !cfg!(debug_assertions))?;
    if !matches!(
        signed.identifier.as_str(),
        "app.mew.desktop" | "mew-desktop"
    ) || !group_name_allowed(group, signed.team.as_deref(), cfg!(debug_assertions))
    {
        return Err(denied());
    }
    let task = Owned(unsafe { SecTaskCreateFromSelf(std::ptr::null()) });
    let key = b"com.apple.security.application-groups";
    let key = Owned(unsafe {
        CFStringCreateWithBytes(
            std::ptr::null(),
            key.as_ptr(),
            key.len() as isize,
            0x08000100,
            0,
        )
    });
    if task.0.is_null() || key.0.is_null() {
        return Err(denied());
    }
    let groups =
        Owned(unsafe { SecTaskCopyValueForEntitlement(task.0, key.0, std::ptr::null_mut()) });
    if groups.0.is_null() || unsafe { CFGetTypeID(groups.0) != CFArrayGetTypeID() } {
        return Err(denied());
    }
    let count = unsafe { CFArrayGetCount(groups.0) };
    if !(1..=16).contains(&count)
        || !(0..count)
            .any(|i| text(unsafe { CFArrayGetValueAtIndex(groups.0, i) }).as_deref() == Some(group))
        || process(own.pid)? != own
    {
        return Err(denied());
    }
    Ok(())
}
fn group_name_allowed(group: &str, team: Option<&str>, development: bool) -> bool {
    if group.is_empty()
        || group.len() > 96
        || group
            .bytes()
            .any(|b| !b.is_ascii_alphanumeric() && !matches!(b, b'.' | b'-'))
    {
        return false;
    }
    match team {
        Some(team) if !team.is_empty() => {
            group.starts_with(&format!("{team}.")) && group.len() > team.len() + 1
        }
        None => development && group.starts_with("group.app.mew.desktop."),
        _ => false,
    }
}
#[allow(dead_code)] // Shared source: each executable uses the opposite peer-verification entrypoint.
pub fn browser_alive(peer: &BrowserPeer) -> bool {
    process(peer.pid).is_ok_and(|p| p.start == peer.start && p.path == peer.path)
        && process(peer.relay.pid).is_ok_and(|relay| relay == peer.relay)
}
/// Editor identities are deliberately separate from browser grants and pairings.
#[allow(dead_code)]
pub fn editor_identifier(id: &str) -> bool {
    matches!(
        id,
        "com.apple.dt.Xcode"
            | "com.jetbrains.intellij"
            | "com.jetbrains.intellij.ce"
            | "com.jetbrains.pycharm"
            | "com.jetbrains.pycharm.ce"
            | "com.jetbrains.WebStorm"
            | "com.jetbrains.CLion"
            | "com.jetbrains.goland"
            | "com.jetbrains.rider"
            | "com.jetbrains.rustrover"
            | "com.jetbrains.PhpStorm"
            | "com.jetbrains.RubyMine"
            | "com.jetbrains.AppCode"
            | "com.jetbrains.datagrip"
    )
}
/// Source transport capabilities do not change capture or generic native input policy.
#[allow(dead_code)]
pub fn source_editor_identifier(id: &str) -> bool {
    editor_identifier(id) || matches!(id, "com.panic.Nova" | "org.vim.MacVim")
}
fn nova_host_path(sender: &Process, id: &str) -> io::Result<PathBuf> {
    let expected = match id {
        "com.panic.Nova" if sender.path.file_name().is_some_and(|n| n == "Nova") => {
            sender.path.clone()
        }
        "com.panic.NovaExtensionService" => {
            let app = sender.path.ancestors().nth(6).ok_or_else(denied)?;
            let service = app.join(
                "Contents/XPCServices/NovaExtensionService.xpc/Contents/MacOS/NovaExtensionService",
            );
            if service != sender.path || app.extension().is_none_or(|n| n != "app") {
                return Err(denied());
            }
            app.join("Contents/MacOS/Nova")
        }
        _ => return Err(denied()),
    };
    if expected.canonicalize()? != expected {
        return Err(denied());
    }
    Ok(expected)
}
fn nova_host(relay: &Process) -> io::Result<Process> {
    let sender = process(relay.parent)?;
    let signed = signature(sender.pid, true)?;
    if signed.team.as_deref() != Some("VE8FC488U5") {
        return Err(denied());
    }
    let expected = nova_host_path(&sender, &signed.identifier)?;
    let count = unsafe { proc_listallpids(std::ptr::null_mut(), 0) };
    if !(1..=16384).contains(&count) {
        return Err(denied());
    }
    let mut pids = vec![0i32; count as usize + 128];
    let found = unsafe { proc_listallpids(pids.as_mut_ptr().cast(), (pids.len() * 4) as i32) };
    if found <= 0 || found as usize >= pids.len() {
        return Err(denied());
    }
    let mut hosts = pids[..found as usize]
        .iter()
        .filter_map(|pid| process(*pid).ok())
        .filter(|p| p.path == expected);
    let host = hosts.next().ok_or_else(denied)?;
    if hosts.next().is_some() {
        return Err(denied());
    }
    let host_signature = signature(host.pid, true)?;
    if host_signature.identifier != "com.panic.Nova"
        || host_signature.team.as_deref() != Some("VE8FC488U5")
        || process(host.pid)? != host
        || process(sender.pid)? != sender
        || process(relay.pid)? != *relay
        || sender.start < host.start
    {
        return Err(denied());
    }
    Ok(host)
}
/// Called only by the exact bundled relay; this host PID is native metadata, not plugin input.
#[allow(dead_code)]
pub fn own_nova_host_pid() -> io::Result<i32> {
    let relay = process(unsafe { getpid() })?;
    nova_host(&relay).map(|host| host.pid)
}
fn macvim_host(relay: &Process) -> io::Result<Process> {
    let sender = process(relay.parent)?;
    let signed = signature(sender.pid, true)?;
    if signed.team.as_deref() != Some("WG3S88DD2E") {
        return Err(denied());
    }
    let host = if signed.identifier == "Vim" {
        let app = sender.path.ancestors().nth(3).ok_or_else(denied)?;
        if sender.path != app.join("Contents/MacOS/Vim")
            || app.extension().is_none_or(|v| v != "app")
        {
            return Err(denied());
        }
        let host = process(sender.parent)?;
        if host.path != app.join("Contents/MacOS/MacVim") {
            return Err(denied());
        }
        host
    } else if signed.identifier == "org.vim.MacVim" {
        sender.clone()
    } else {
        return Err(denied());
    };
    let signed = signature(host.pid, true)?;
    if signed.identifier != "org.vim.MacVim"
        || signed.team.as_deref() != Some("WG3S88DD2E")
        || process(host.pid)? != host
        || process(sender.pid)? != sender
        || process(relay.pid)? != *relay
    {
        return Err(denied());
    }
    Ok(host)
}
#[allow(dead_code)]
pub fn own_macvim_host_pid() -> io::Result<i32> {
    macvim_host(&process(unsafe { getpid() })?).map(|host| host.pid)
}
#[allow(dead_code)]
pub struct EditorPeer {
    process: Process,
    relay: Process,
    identifier: String,
}
#[allow(dead_code)]
impl EditorPeer {
    pub fn source_kind(&self) -> &'static str {
        match self.identifier.as_str() {
            "com.panic.Nova" => "nova",
            "org.vim.MacVim" => "macvim",
            "com.apple.dt.Xcode" => "xcode",
            _ => "jetbrains",
        }
    }
    pub fn matches(&self, pid: i32, bundle: &str, launch_bits: u64) -> bool {
        // AppKit stores NSDate reference-epoch seconds as floating-point bits. libproc
        // stores Unix seconds/microseconds: convert explicitly before comparing.
        let reference = f64::from_bits(launch_bits);
        let unix_ms = (reference + 978_307_200.0) * 1000.0;
        pid == self.process.pid
            && bundle == self.identifier
            && reference.is_finite()
            && unix_ms > 0.0
            && unix_ms < u64::MAX as f64
            && safari_launch_matches(self.process.start, unix_ms.round() as u64)
            && process(pid).is_ok_and(|p| p == self.process)
            && process(self.relay.pid).is_ok_and(|p| p == self.relay)
    }
}
#[allow(dead_code)]
pub fn authenticate_editor(
    socket: &UnixStream,
    xcode: bool,
    reported_pid: i32,
) -> io::Result<EditorPeer> {
    let relay = authenticate_editor_sender(socket, xcode)?;
    let dedicated = if !xcode
        && signature(relay.parent, true).is_ok_and(|s| {
            matches!(
                s.identifier.as_str(),
                "com.panic.Nova" | "com.panic.NovaExtensionService"
            )
        }) {
        Some(nova_host(&relay)?)
    } else if !xcode
        && signature(relay.parent, true)
            .is_ok_and(|s| matches!(s.identifier.as_str(), "Vim" | "org.vim.MacVim"))
    {
        Some(macvim_host(&relay)?)
    } else {
        None
    };
    if !xcode && dedicated.is_none() && reported_pid != relay.parent {
        return Err(denied());
    }
    let editor = if let Some(host) = dedicated {
        if reported_pid != host.pid {
            return Err(denied());
        }
        host
    } else {
        process(reported_pid)?
    };
    let signed = if xcode {
        signature_rule(
            reported_pid,
            Some("anchor apple and identifier \"com.apple.dt.Xcode\""),
        )?
    } else {
        signature(reported_pid, true)?
    };
    if !source_editor_identifier(&signed.identifier)
        || (signed.identifier == "com.apple.dt.Xcode") != xcode
        || (!xcode
            && signed.team.as_deref()
                != Some(match signed.identifier.as_str() {
                    "com.panic.Nova" => "VE8FC488U5",
                    "org.vim.MacVim" => "WG3S88DD2E",
                    _ => "2ZEFAR8TH3",
                }))
        || process(reported_pid)? != editor
        || process(relay.pid)? != relay
    {
        return Err(denied());
    }
    Ok(EditorPeer {
        process: editor,
        relay,
        identifier: signed.identifier,
    })
}

/// Validate the exact signed transport before reading a context frame.
#[allow(dead_code)]
fn authenticate_editor_sender(socket: &UnixStream, xcode: bool) -> io::Result<Process> {
    if xcode {
        own_peer(
            socket,
            "../PlugIns/NebXcodeExtension.appex/Contents/MacOS/NebXcodeExtension",
            &["app.mew.desktop.xcode"],
        )
    } else {
        own_peer(
            socket,
            "neb-browser-host",
            &["neb-browser-host", "app.mew.desktop.browser-host"],
        )
    }
}

#[allow(dead_code)]
pub fn require_editor_sender(socket: &UnixStream, xcode: bool) -> io::Result<()> {
    authenticate_editor_sender(socket, xcode).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn media_pin_requires_an_explicit_absolute_code_identity() {
        let path = std::path::Path::new("/private/synthetic/mpv");
        assert!(media_pin_valid("mpv", &"a".repeat(40), path));
        for hash in [
            "a".repeat(39),
            "a".repeat(41),
            "A".repeat(40),
            "z".repeat(40),
            "a".repeat(130),
        ] {
            assert!(!media_pin_valid("mpv", &hash, path));
        }
        assert!(!media_pin_valid("", &"a".repeat(40), path));
        assert!(!media_pin_valid("mpv\n", &"a".repeat(40), path));
        assert!(!media_pin_valid(
            "mpv",
            &"a".repeat(40),
            std::path::Path::new("mpv")
        ));
    }
    #[test]
    fn native_application_grants_never_use_the_debug_adhoc_peer_exception() {
        let pid = unsafe { getpid() };
        let own = process(pid).unwrap();
        // The ARM linker ad-hoc signs test executables; Intel may leave them unsigned.
        // Neither is Apple-anchored. Missing metadata must not skip the actual refusal check.
        let identifier = match signature(pid, false) {
            Ok(info) => {
                assert!(info.code_hash.as_ref().is_some_and(|hash| hash.len() >= 40));
                info.identifier
            }
            Err(_) => "neb.synthetic.unsigned-test-process".into(),
        };
        assert!(signature(pid, true).is_err());
        let launched = (own.start[0] as f64 + own.start[1] as f64 / 1_000_000.) - 978_307_200.;
        assert!(native_peer(pid, &identifier, launched.to_bits()).is_err());
    }
    #[test]
    fn safari_identity_does_not_relax_classic_browser_parent_authentication() {
        for id in ["com.apple.Safari", "com.apple.SafariTechnologyPreview"] {
            assert!(browser_identifier(id));
            assert!(!relay_browser_identifier(id));
        }
        assert!(!safari_browser_identifier("com.apple.Safari.fake"));
        assert!(relay_browser_identifier("com.google.Chrome"));
    }
    #[test]
    fn safari_host_launch_is_integer_bounded_and_cannot_inherit_a_reused_pid() {
        assert!(safari_launch_matches(
            [1_800_000_000, 123_456],
            1_800_000_000_123
        ));
        assert!(safari_launch_matches(
            [1_800_000_000, 123_456],
            1_800_000_000_122
        ));
        assert!(!safari_launch_matches(
            [1_800_000_000, 123_456],
            1_800_000_000_125
        ));
        assert!(!safari_launch_matches(
            [1_800_000_001, 123_456],
            1_800_000_000_123
        ));
        assert!(!safari_launch_matches([0, 0], 0));
        assert!(!safari_launch_matches([1, 1_000_000], 1000));
    }
    #[test]
    fn app_group_policy_requires_owner_team_and_never_infers_development_from_missing_team() {
        assert!(group_name_allowed(
            "TEAM123456.app.mew.desktop.shared",
            Some("TEAM123456"),
            false
        ));
        assert!(!group_name_allowed(
            "OTHER12345.app.mew.desktop.shared",
            Some("TEAM123456"),
            true
        ));
        assert!(!group_name_allowed(
            "TEAM123456.evil/../shared",
            Some("TEAM123456"),
            false
        ));
        assert!(!group_name_allowed(
            "group.app.mew.desktop.safari.development",
            None,
            false
        ));
        assert!(group_name_allowed(
            "group.app.mew.desktop.safari.development",
            None,
            true
        ));
        assert!(!group_name_allowed("group.some.other.app", None, true));
        assert!(!group_name_allowed(&"x".repeat(97), None, true));
    }
    #[test]
    fn matching_publisher_is_required_and_adhoc_is_development_only() {
        assert!(same_publisher(Some("TEAM"), Some("TEAM"), false));
        assert!(!same_publisher(Some("TEAM"), Some("OTHER"), true));
        assert!(!same_publisher(None, None, false));
        assert!(same_publisher(None, None, true));
        assert!(!same_publisher(Some("TEAM"), None, true));
    }
    #[test]
    fn companion_channels_require_exact_browser_identity() {
        for id in [
            "net.librewolf.librewolf",
            "app.zen-browser.zen",
            "net.waterfox.waterfox",
            "com.google.Chrome.dev",
            "com.brave.Browser.beta",
            "com.brave.Browser.nightly",
            "com.vivaldi.Vivaldi",
            "com.operasoftware.Opera",
            "company.thebrowser.Browser",
        ] {
            assert!(relay_browser_identifier(id));
            assert!(!relay_browser_identifier(&format!("{id}.fake")));
        }
        assert!(!relay_browser_identifier("com.google.chrome.for.testing"));
    }
    #[test]
    fn only_exact_browser_code_identifiers_are_eligible() {
        assert!(browser_identifier("org.mozilla.firefox"));
        for id in [
            "org.mozilla.firefox.evil",
            "com.apple.Terminal",
            "mew-desktop",
            "",
        ] {
            assert!(!browser_identifier(id));
        }
    }
}

/// Native application approvals have no development/unsigned exception and no relay authority.
/// Paths and launch identities stay in native code, never the settings IPC view.
#[derive(Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub struct NativePeer {
    process: Process,
    identifier: String,
    publisher: String,
    code_hash: String,
}
#[allow(dead_code)]
impl NativePeer {
    pub fn identifier(&self) -> &str {
        &self.identifier
    }
    pub fn publisher(&self) -> &str {
        &self.publisher
    }
    pub fn code_hash(&self) -> &str {
        &self.code_hash
    }
    pub fn executable(&self) -> &std::path::Path {
        &self.process.path
    }
}
/// AppKit bundle identity and launch date are independent inputs, not derived from the signature.
#[allow(dead_code)]
pub fn native_peer(pid: i32, bundle: &str, launch_bits: u64) -> io::Result<NativePeer> {
    let observed = process(pid)?;
    let reference = f64::from_bits(launch_bits);
    let unix_ms = (reference + 978_307_200.0) * 1000.0;
    if !reference.is_finite()
        || unix_ms <= 0.0
        || unix_ms >= u64::MAX as f64
        || !safari_launch_matches(observed.start, unix_ms.round() as u64)
    {
        return Err(denied());
    }
    let signed = signature(pid, true)?;
    if signed.identifier != bundle || process(pid)? != observed {
        return Err(denied());
    }
    Ok(NativePeer {
        process: observed,
        identifier: signed.identifier,
        publisher: signed.signer.ok_or_else(denied)?,
        code_hash: signed.code_hash.ok_or_else(denied)?,
    })
}
