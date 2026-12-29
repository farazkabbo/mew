//! Fixed, separately confirmed native menu operations. Never send configurable key chords.
use super::{
    actions::{Action, BoundTarget, Button, Error, PlainKey, Shortcut},
    app_command_policy::{self as menu, Command, Item},
    editor_input, hand_policy_ax as ax,
};
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    collections::HashMap,
    ffi::c_void,
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::{Duration, Instant},
};
use tauri::AppHandle;
type Cf = *const c_void;
#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXUIElementCreateApplication(pid: i32) -> Cf;
    fn AXUIElementCopyActionNames(value: Cf, out: *mut Cf) -> i32;
    fn AXUIElementPerformAction(value: Cf, name: Cf) -> i32;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithBytes(
        allocator: Cf,
        bytes: *const u8,
        len: isize,
        encoding: u32,
        external: u8,
    ) -> Cf;
}
pub(crate) fn requested(bundle: &str, action: &Action) -> Option<Command> {
    let command = match action {
        Action::Shortcut(Shortcut::Find) => Some(Command::Find),
        Action::Shortcut(Shortcut::Save) => Some(Command::Save),
        Action::Shortcut(Shortcut::NewDocument) => Some(Command::NewDocument),
        Action::Shortcut(Shortcut::NewTab) => Some(Command::NewTab),
        Action::Click {
            button: Button::Secondary,
            click_count: 1,
            ..
        } => Some(Command::ContextMenu),
        _ => None,
    }?;
    menu::supports(bundle, command).then_some(command)
}
struct Source {
    window: ax::Owned,
    focus: ax::Owned,
    editor: ax::Owned,
    document: Option<[u8; 32]>,
}
impl Source {
    fn same(&self, other: &Self) -> bool {
        ax::equal(&self.window, &other.window)
            && ax::equal(&self.focus, &other.focus)
            && ax::equal(&self.editor, &other.editor)
            && self.document == other.document
    }
}
thread_local! { static SOURCES:RefCell<HashMap<u64,(Source,Instant)>>=RefCell::new(HashMap::new()); }
static NEXT_SOURCE: AtomicU64 = AtomicU64::new(1);
pub(super) struct SourceLease {
    id: u64,
    app: AppHandle,
}
impl Drop for SourceLease {
    fn drop(&mut self) {
        let id = self.id;
        if objc2::MainThreadMarker::new().is_some() {
            SOURCES.with(|items| {
                items.borrow_mut().remove(&id);
            });
        } else {
            let _ = self.app.run_on_main_thread(move || {
                SOURCES.with(|items| {
                    items.borrow_mut().remove(&id);
                });
            });
        }
    }
}
fn source(app: &ax::Owned, expected: &BoundTarget, deadline: Instant) -> Option<Source> {
    let pid = expected.process.pid;
    let window = ax::attr(app.0, "AXFocusedWindow", deadline)?;
    let focus = ax::attr(app.0, "AXFocusedUIElement", deadline)?;
    if !ax::element(window.0, pid) || !ax::element(focus.0, pid) {
        return None;
    }
    let owner = ax::attr(focus.0, "AXWindow", deadline)?;
    if !ax::equal(&owner, &window) {
        return None;
    }
    let editor = if editor_input::supports_bundle(&expected.process.bundle_id) {
        ax::editor_source_identity(expected, &window, &focus, deadline)?
    } else {
        let role = ax::string(ax::attr(focus.0, "AXRole", deadline)?.0)?;
        if !matches!(role.as_str(), "AXTextArea" | "AXTextField")
            || ax::optional_attr(focus.0, "AXSubrole", deadline)?.is_some()
            || !ax::writable_value(&focus, deadline)?
        {
            return None;
        }
        ax::retain_slot(focus.0)?
    };
    let document = match ax::optional_attr(window.0, "AXDocument", deadline)? {
        None => None,
        Some(value) => {
            let value = ax::string(value.0)?;
            if value.is_empty() {
                None
            } else {
                let url = reqwest::Url::parse(&value).ok()?;
                if url.scheme() != "file"
                    || url
                        .host_str()
                        .is_some_and(|v| !v.is_empty() && v != "localhost")
                {
                    return None;
                }
                let file = url.to_file_path().ok()?.canonicalize().ok()?;
                let path = file.to_str()?;
                if !file.is_file()
                    || !(path.starts_with("/Users/") || path.starts_with("/Volumes/"))
                    || path.len() > 2048
                    || path.chars().any(char::is_control)
                {
                    return None;
                }
                Some(Sha256::digest(path.as_bytes()).into())
            }
        }
    };
    Some(Source {
        window,
        focus,
        editor,
        document,
    })
}
/// Freeze the actual source before consent; no source object crosses the main thread.
pub(super) fn arm(
    handle: &AppHandle,
    expected: &BoundTarget,
    action: &Action,
    current: impl Fn() -> bool,
) -> Result<SourceLease, Error> {
    let command = requested(&expected.process.bundle_id, action).ok_or(Error::Denied)?;
    if objc2::MainThreadMarker::new().is_none() || !current() {
        return Err(Error::Cancelled);
    }
    let deadline = Instant::now() + Duration::from_millis(180);
    let app = ax::Owned::new(unsafe { AXUIElementCreateApplication(expected.process.pid) })
        .ok_or(Error::Unknown)?;
    if !ax::element(app.0, expected.process.pid) {
        return Err(Error::Unknown);
    }
    let original = source(&app, expected, deadline).ok_or(Error::Unknown)?;
    if command == Command::Save && original.document.is_none() {
        return Err(Error::Denied);
    }
    if !menu::before_dispatch(deadline, current) {
        return Err(Error::Cancelled);
    }
    let id = NEXT_SOURCE.fetch_add(1, Ordering::AcqRel);
    SOURCES.with(|items| {
        let mut items = items.borrow_mut();
        items.retain(|_, (_, expires)| Instant::now() < *expires);
        if items.len() >= 16 {
            return Err(Error::Busy);
        }
        items.insert(id, (original, Instant::now() + Duration::from_secs(140)));
        Ok(())
    })?;
    Ok(SourceLease {
        id,
        app: handle.clone(),
    })
}
/// A one-use confirmation for the exact action AND the original live source, never IPC data.
pub(super) struct Permit {
    target: BoundTarget,
    action: Action,
    source: SourceLease,
    expires: Instant,
    used: AtomicBool,
}
impl Permit {
    pub(super) fn confirmed(target: BoundTarget, action: Action, source: SourceLease) -> Self {
        Self {
            target,
            action,
            source,
            expires: Instant::now() + Duration::from_secs(15),
            used: AtomicBool::new(false),
        }
    }
    pub(super) fn expires(&self) -> Instant {
        self.expires
    }
    pub(super) fn claim(&self, target: &BoundTarget, action: &Action) -> Option<u64> {
        (self.target == *target
            && self.action == *action
            && Instant::now() < self.expires
            && self
                .used
                .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                .is_ok())
        .then_some(self.source.id)
    }
}
/// This read-only policy probe proves a writable source and (for a menu) the exact hit.
/// It does not send the probe event; menu dispatch has independent fixed-path/consent checks.
pub(crate) fn context_probe(action: &Action) -> Action {
    match action {
        Action::Click { point, .. } => Action::Click {
            point: *point,
            button: Button::Primary,
            click_count: 1,
        },
        _ => Action::Key(PlainKey::Right),
    }
}
fn children(value: &ax::Owned, pid: i32, deadline: Instant) -> Option<Vec<ax::Owned>> {
    let values = ax::array(ax::attr(value.0, "AXChildren", deadline)?.0, 128)?;
    values
        .iter()
        .all(|v| ax::element(v.0, pid))
        .then_some(values)
}
fn items(values: &[ax::Owned], title: &str, deadline: Instant) -> Option<Vec<Item>> {
    values
        .iter()
        .map(|v| {
            let found = ax::optional_attr(v.0, "AXTitle", deadline)?
                .and_then(|value| ax::string(value.0))
                .unwrap_or_default();
            if found != title {
                return Some(Item {
                    role: String::new(),
                    title: found,
                    enabled: false,
                });
            }
            Some(Item {
                role: ax::string(ax::attr(v.0, "AXRole", deadline)?.0)?,
                title: found,
                enabled: ax::boolean(ax::attr(v.0, "AXEnabled", deadline)?.0)?,
            })
        })
        .collect()
}
fn submenu(value: &ax::Owned, pid: i32, deadline: Instant) -> Option<ax::Owned> {
    let mut nodes = children(value, pid, deadline)?;
    if nodes.len() != 1 || ax::string(ax::attr(nodes[0].0, "AXRole", deadline)?.0)? != "AXMenu" {
        return None;
    }
    Some(nodes.remove(0))
}
fn resolve(app: &ax::Owned, pid: i32, path: &[&str], deadline: Instant) -> Option<ax::Owned> {
    let mut parent = ax::attr(app.0, "AXMenuBar", deadline)?;
    if !ax::element(parent.0, pid)
        || ax::string(ax::attr(parent.0, "AXRole", deadline)?.0)? != "AXMenuBar"
    {
        return None;
    }
    let mut selected = None;
    for (index, title) in path.iter().enumerate() {
        let mut nodes = children(&parent, pid, deadline)?;
        let at = menu::choose(&items(&nodes, title, deadline)?, title, index == 0)?;
        let item = nodes.remove(at);
        if index + 1 == path.len() {
            if let Some(descendants) = ax::optional_attr(item.0, "AXChildren", deadline)? {
                if !ax::array(descendants.0, 128)?.is_empty() {
                    return None;
                }
            }
            selected = Some(item);
        } else {
            parent = submenu(&item, pid, deadline)?;
        }
    }
    selected
}
fn supports_action(value: &ax::Owned, name: &str) -> bool {
    let mut raw = std::ptr::null();
    if unsafe { AXUIElementCopyActionNames(value.0, &mut raw) } != 0 {
        return false;
    }
    let Some(values) = ax::Owned::new(raw) else {
        return false;
    };
    ax::array(values.0, 32).is_some_and(|values| {
        values
            .iter()
            .any(|v| ax::string(v.0).as_deref() == Some(name))
    })
}
/// Main queue only. `current` repeats the full original source/grant/runtime proof.
pub(crate) fn dispatch(
    expected: &BoundTarget,
    action: &Action,
    source_id: u64,
    current: impl Fn() -> bool,
    alive: impl Fn() -> bool,
) -> Result<(), Error> {
    let command = requested(&expected.process.bundle_id, action).ok_or(Error::Denied)?;
    if objc2::MainThreadMarker::new().is_none() || !current() {
        return Err(Error::Cancelled);
    }
    let (original, source_expires) = SOURCES
        .with(|items| items.borrow_mut().remove(&source_id))
        .filter(|(_, expires)| Instant::now() < *expires)
        .ok_or(Error::Denied)?;
    let deadline = (Instant::now() + Duration::from_millis(180)).min(source_expires);
    let pid = expected.process.pid;
    let app = ax::Owned::new(unsafe { AXUIElementCreateApplication(pid) }).ok_or(Error::Unknown)?;
    if !ax::element(app.0, pid) {
        return Err(Error::Unknown);
    }
    if !source(&app, expected, deadline).is_some_and(|fresh| original.same(&fresh)) {
        return Err(Error::TargetChanged);
    }
    let focused = ax::attr(app.0, "AXFocusedUIElement", deadline).ok_or(Error::Unknown)?;
    if !ax::element(focused.0, pid) {
        return Err(Error::Unknown);
    }
    let operation;
    let item = if command == Command::ContextMenu {
        // A contextual menu may only belong to the already proved focused writable source.
        // Never use the arbitrary point to open a toolbar, row, link or terminal menu.
        let Action::Click { point, .. } = action else {
            return Err(Error::Denied);
        };
        let window = ax::attr(app.0, "AXFocusedWindow", deadline).ok_or(Error::Unknown)?;
        if !ax::element(window.0, pid) {
            return Err(Error::Unknown);
        }
        let mut hit = std::ptr::null();
        unsafe extern "C" {
            fn AXUIElementCopyElementAtPosition(value: Cf, x: f32, y: f32, out: *mut Cf) -> i32;
        }
        if unsafe {
            AXUIElementCopyElementAtPosition(app.0, point.x as f32, point.y as f32, &mut hit)
        } != 0
        {
            return Err(Error::Unknown);
        }
        let hit = ax::Owned::new(hit).ok_or(Error::Unknown)?;
        if editor_input::supports_bundle(&expected.process.bundle_id) {
            // The native source hit proof permits a child of the same editor, not a sibling editor.
            if !ax::editor_context_hit(expected, &app, &window, &hit, &focused, deadline) {
                return Err(Error::Denied);
            }
        } else if !ax::equal(&hit, &focused) {
            return Err(Error::Denied);
        }
        operation = "AXShowMenu";
        focused
    } else {
        operation = "AXPress";
        let mut found = None;
        for path in command.paths(&expected.process.bundle_id) {
            if let Some(candidate) = resolve(&app, pid, path, deadline) {
                if found
                    .as_ref()
                    .is_some_and(|old| !ax::equal(old, &candidate))
                {
                    return Err(Error::Denied);
                }
                found = Some(candidate);
            }
        }
        found.ok_or(Error::Unknown)?
    };
    let key = ax::Owned::new(unsafe {
        CFStringCreateWithBytes(
            std::ptr::null(),
            operation.as_ptr(),
            operation.len() as isize,
            0x08000100,
            0,
        )
    })
    .ok_or(Error::Unknown)?;
    let still_source =
        || source(&app, expected, deadline).is_some_and(|fresh| original.same(&fresh));
    let same_command = || {
        if command == Command::ContextMenu {
            return true;
        }
        let mut selected = None;
        for path in command.paths(&expected.process.bundle_id) {
            if let Some(fresh) = resolve(&app, pid, path, deadline) {
                if selected.as_ref().is_some_and(|old| !ax::equal(old, &fresh)) {
                    return false;
                }
                selected = Some(fresh);
            }
        }
        selected
            .as_ref()
            .is_some_and(|fresh| ax::equal(fresh, &item))
    };
    if !supports_action(&item, operation)
        || !menu::before_dispatch(deadline, || {
            current() && still_source() && same_command() && still_source() && alive()
        })
    {
        return Err(Error::Denied);
    }
    // One dispatch. OS failure is uncertain; caller must not retry this operation.
    (unsafe { AXUIElementPerformAction(item.0, key.0) } == 0)
        .then_some(())
        .ok_or(Error::Uncertain)
}
