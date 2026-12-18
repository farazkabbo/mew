//! Bounded exact AX window + optional pointer hit-test. No field values or document tree.
use super::actions::{Action, BoundTarget};
use super::target;
use std::ffi::c_void;
use std::time::Instant;
type Cf = *const c_void;
#[repr(C)]
#[derive(Default)]
pub(crate) struct Pair {
    pub(crate) a: f64,
    pub(crate) b: f64,
}
#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXUIElementCreateApplication(pid: i32) -> Cf;
    fn AXUIElementGetTypeID() -> usize;
    fn AXUIElementGetPid(element: Cf, pid: *mut i32) -> i32;
    fn AXUIElementSetMessagingTimeout(element: Cf, seconds: f32) -> i32;
    fn AXUIElementCopyAttributeValue(element: Cf, name: Cf, out: *mut Cf) -> i32;
    fn AXUIElementIsAttributeSettable(element: Cf, name: Cf, settable: *mut u8) -> i32;
    fn AXUIElementCopyElementAtPosition(element: Cf, x: f32, y: f32, out: *mut Cf) -> i32;
    fn AXValueGetTypeID() -> usize;
    fn AXValueGetType(value: Cf) -> u32;
    fn AXValueGetValue(value: Cf, kind: u32, out: *mut c_void) -> u8;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(value: Cf);
    fn CFURLGetTypeID() -> usize;
    fn CFURLGetString(url: Cf) -> Cf;
    fn CFRetain(value: Cf) -> Cf;
    fn CFArrayGetTypeID() -> usize;
    fn CFArrayGetCount(value: Cf) -> isize;
    fn CFArrayGetValueAtIndex(value: Cf, index: isize) -> Cf;
    fn CFGetTypeID(value: Cf) -> usize;
    fn CFEqual(a: Cf, b: Cf) -> u8;
    fn CFStringCreateWithBytes(
        allocator: Cf,
        bytes: *const u8,
        length: isize,
        encoding: u32,
        external: u8,
    ) -> Cf;
    fn CFStringGetTypeID() -> usize;
    fn CFBooleanGetTypeID() -> usize;
    fn CFBooleanGetValue(value: Cf) -> u8;
    fn CFStringGetLength(value: Cf) -> isize;
    fn CFStringGetCString(value: Cf, buffer: *mut u8, size: isize, encoding: u32) -> u8;
}
pub(crate) struct Owned(pub(crate) Cf);
impl Owned {
    pub(crate) fn new(value: Cf) -> Option<Self> {
        (!value.is_null()).then_some(Self(value))
    }
}
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) }
    }
}
pub(crate) fn element(value: Cf, pid: i32) -> bool {
    let mut actual = 0;
    unsafe {
        CFGetTypeID(value) == AXUIElementGetTypeID()
            && AXUIElementGetPid(value, &mut actual) == 0
            && actual == pid
            && AXUIElementSetMessagingTimeout(value, 0.010) == 0
    }
}
pub(crate) fn attr(value: Cf, name: &str, deadline: Instant) -> Option<Owned> {
    if Instant::now() >= deadline {
        return None;
    }
    let key = Owned::new(unsafe {
        CFStringCreateWithBytes(
            std::ptr::null(),
            name.as_ptr(),
            name.len() as isize,
            0x08000100,
            0,
        )
    })?;
    let mut out = std::ptr::null();
    let status = unsafe { AXUIElementCopyAttributeValue(value, key.0, &mut out) };
    let owned = Owned::new(out);
    if status != 0 || Instant::now() >= deadline {
        None
    } else {
        owned
    }
}
/// Explicit optional-subrole absence is distinct from a failed or late AX read.
fn optional_subrole(value: Cf, deadline: Instant) -> Option<Option<String>> {
    match optional_attr(value, "AXSubrole", deadline)? {
        Some(value) => Some(Some(string(value.0)?)),
        None => Some(None),
    }
}
#[derive(Debug, PartialEq, Eq)]
enum AttributeRead {
    Value,
    Absent,
    Unavailable,
}
fn attribute_read(status: i32, has_value: bool) -> AttributeRead {
    match (status, has_value) {
        (0, true) => AttributeRead::Value,
        (-25205, false) => AttributeRead::Absent,
        _ => AttributeRead::Unavailable,
    }
}
// Keep explicit unsupported distinct from malformed, missing and timed-out metadata.
pub(crate) fn optional_attr(value: Cf, name: &str, deadline: Instant) -> Option<Option<Owned>> {
    if Instant::now() >= deadline {
        return None;
    }
    let key = Owned::new(unsafe {
        CFStringCreateWithBytes(
            std::ptr::null(),
            name.as_ptr(),
            name.len() as isize,
            0x08000100,
            0,
        )
    })?;
    let mut out = std::ptr::null();
    let status = unsafe { AXUIElementCopyAttributeValue(value, key.0, &mut out) };
    let owned = Owned::new(out);
    if Instant::now() >= deadline {
        return None;
    }
    match attribute_read(status, owned.is_some()) {
        AttributeRead::Value => owned.map(Some),
        AttributeRead::Absent => Some(None),
        AttributeRead::Unavailable => None,
    }
}
pub(crate) fn array(value: Cf, max: usize) -> Option<Vec<Owned>> {
    if value.is_null() || unsafe { CFGetTypeID(value) != CFArrayGetTypeID() } {
        return None;
    }
    let n = usize::try_from(unsafe { CFArrayGetCount(value) }).ok()?;
    if n > max {
        return None;
    }
    (0..n)
        .map(|i| retain_slot(unsafe { CFArrayGetValueAtIndex(value, i as isize) }))
        .collect()
}
pub(crate) fn retain_slot(value: Cf) -> Option<Owned> {
    if value.is_null() {
        return None;
    }
    Owned::new(unsafe { CFRetain(value) })
}
pub(crate) fn string(value: Cf) -> Option<String> {
    string_bounded(value, 256)
}
pub(crate) fn string_bounded(value: Cf, max: usize) -> Option<String> {
    if max > 16000
        || unsafe {
            CFGetTypeID(value) != CFStringGetTypeID() || CFStringGetLength(value) > max as isize
        }
    {
        return None;
    }
    let mut buf = vec![0u8; max * 4 + 1];
    if unsafe { CFStringGetCString(value, buf.as_mut_ptr(), buf.len() as isize, 0x08000100) } == 0 {
        return None;
    }
    let n = buf.iter().position(|v| *v == 0)?;
    let result = std::str::from_utf8(&buf[..n]).ok().map(str::to_owned);
    crate::screen::secret::wipe(&mut buf);
    result
}
/// AXURL is accepted only as a local file URL, never a web/custom execution URI.
pub(crate) fn local_file_url(value: Cf) -> Option<std::path::PathBuf> {
    if value.is_null() || unsafe { CFGetTypeID(value) != CFURLGetTypeID() } {
        return None;
    }
    let encoded = string_bounded(unsafe { CFURLGetString(value) }, 4000)?;
    let url = tauri::Url::parse(&encoded).ok()?;
    if url.scheme() != "file"
        || url.host_str().is_some_and(|h| h != "localhost")
        || url.query().is_some()
        || url.fragment().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    url.to_file_path().ok()
}
pub(crate) fn hit(app: &Owned, pid: i32, point: target::Point, deadline: Instant) -> Option<Owned> {
    if Instant::now() >= deadline {
        return None;
    }
    let mut value = std::ptr::null();
    if unsafe {
        AXUIElementCopyElementAtPosition(app.0, point.x as f32, point.y as f32, &mut value)
    } != 0
    {
        return None;
    }
    let value = Owned::new(value)?;
    (element(value.0, pid) && Instant::now() < deadline).then_some(value)
}
pub(crate) fn boolean(value: Cf) -> Option<bool> {
    (unsafe { CFGetTypeID(value) == CFBooleanGetTypeID() })
        .then(|| unsafe { CFBooleanGetValue(value) != 0 })
}

pub(crate) fn pair(value: Cf, kind: u32) -> Option<Pair> {
    if unsafe { CFGetTypeID(value) != AXValueGetTypeID() || AXValueGetType(value) != kind } {
        return None;
    }
    let mut out = Pair::default();
    (unsafe { AXValueGetValue(value, kind, (&mut out as *mut Pair).cast()) } != 0).then_some(out)
}
pub(super) fn matches(
    expected: &BoundTarget,
    point: Option<target::Point>,
    label: Option<&str>,
    action: &Action,
    deadline: Instant,
) -> bool {
    checked(expected, point, label, action, deadline, false).unwrap_or(false)
}
pub(super) fn matches_approved(
    expected: &BoundTarget,
    point: Option<target::Point>,
    label: Option<&str>,
    action: &Action,
    deadline: Instant,
) -> bool {
    checked(expected, point, label, action, deadline, true).unwrap_or(false)
}
fn checked(
    expected: &BoundTarget,
    point: Option<target::Point>,
    label: Option<&str>,
    action: &Action,
    deadline: Instant,
    approved_native: bool,
) -> Option<bool> {
    let pid = expected.process.pid;
    let app = Owned::new(unsafe { AXUIElementCreateApplication(pid) })?;
    if !element(app.0, pid) {
        return None;
    }
    let focused = attr(app.0, "AXFocusedWindow", deadline)?;
    if !element(focused.0, pid) {
        return None;
    }
    let pos = attr(focused.0, "AXPosition", deadline)?;
    let pos = pair(pos.0, 1)?;
    let size = attr(focused.0, "AXSize", deadline)?;
    let size = pair(size.0, 2)?;
    if target::Rect::new(pos.a, pos.b, size.a, size.b) != Some(expected.bounds) {
        return None;
    }
    let target = if let Some(point) = point {
        if !expected.bounds.contains(point) {
            return None;
        }
        let mut hit = std::ptr::null();
        if unsafe {
            AXUIElementCopyElementAtPosition(app.0, point.x as f32, point.y as f32, &mut hit)
        } != 0
        {
            return None;
        }
        Owned::new(hit)?
    } else {
        attr(app.0, "AXFocusedUIElement", deadline)?
    };
    if !element(target.0, pid) {
        return None;
    }
    let window = attr(target.0, "AXWindow", deadline)?;
    if unsafe { CFEqual(window.0, focused.0) } == 0 {
        return None;
    }
    if approved_native {
        return super::native_controls::matches(
            expected, &app, &focused, &target, action, label, deadline,
        );
    }
    // Moving cannot activate a control or enter text. Exact process/window/hit binding
    // above still applies; document containers and whitespace are valid cursor path points.
    if matches!(action, Action::Move(_)) {
        let again = attr(app.0, "AXFocusedWindow", deadline)?;
        return Some(equal(&again, &focused) && Instant::now() < deadline);
    }
    if super::finder_input::supports_bundle(&expected.process.bundle_id) {
        return super::finder_input::matches(expected, &app, &focused, &target, action, deadline);
    }
    if super::editor_input::supports_bundle(&expected.process.bundle_id) {
        return editor_matches(expected, &app, &focused, &target, action, deadline);
    }
    let role = string(attr(target.0, "AXRole", deadline)?.0)?;
    if !matches!(
        role.as_str(),
        "AXTextArea"
            | "AXTextField"
            | "AXButton"
            | "AXCheckBox"
            | "AXRadioButton"
            | "AXPopUpButton"
            | "AXComboBox"
            | "AXMenuItem"
            | "AXTabGroup"
            | "AXLink"
            | "AXStaticText"
            | "AXScrollArea"
    ) {
        return None;
    }
    let subrole = optional_subrole(target.0, deadline)?;
    let native = attr(target.0, "AXTitle", deadline)
        .or_else(|| attr(target.0, "AXDescription", deadline))
        .and_then(|v| string(v.0));
    let editable = if matches!(role.as_str(), "AXTextArea" | "AXTextField") {
        let key = Owned::new(unsafe {
            CFStringCreateWithBytes(std::ptr::null(), b"AXValue".as_ptr(), 7, 0x08000100, 0)
        })?;
        let mut value = 0u8;
        unsafe { AXUIElementIsAttributeSettable(target.0, key.0, &mut value) == 0 && value != 0 }
    } else {
        false
    };
    if role == "AXTextField"
        && matches!(
            action,
            Action::Key(crate::screen::mac::actions::PlainKey::Enter)
        )
    {
        // Validate the actual assembled value, not chunks: a model must not split an
        // executable URI across otherwise harmless Type actions and then press Enter.
        let mut value = string_bounded(attr(target.0, "AXValue", deadline)?.0, 2000)?;
        let safe = safe_submitted_field(&value);
        crate::screen::secret::wipe(unsafe { value.as_bytes_mut() });
        if !safe {
            return None;
        }
    }
    if !control_allows_input(
        &role,
        subrole.as_deref(),
        native.as_deref(),
        editable,
        action,
    ) {
        return None;
    }
    if let Some(label) = label {
        if native.as_deref()?.trim().to_lowercase() != label.trim().to_lowercase() {
            return None;
        }
    }
    let again = attr(app.0, "AXFocusedWindow", deadline)?;
    Some(unsafe { CFEqual(again.0, focused.0) } != 0 && Instant::now() < deadline)
}

fn editor_action_allowed(action: &Action) -> bool {
    use super::actions::{Button, PlainKey, Shortcut};
    match action {
        Action::Text(_) | Action::Scroll { .. } => true,
        Action::Click {
            button: Button::Primary,
            click_count: 1 | 2,
            ..
        } => true,
        Action::Key(
            PlainKey::Enter
            | PlainKey::Escape
            | PlainKey::Tab
            | PlainKey::Backspace
            | PlainKey::Up
            | PlainKey::Down
            | PlainKey::Left
            | PlainKey::Right
            | PlainKey::PageUp
            | PlainKey::PageDown
            | PlainKey::Home
            | PlainKey::End,
        ) => true,
        Action::Shortcut(Shortcut::DocumentStart | Shortcut::DocumentEnd) => true,
        // Saving can run user-configured save tasks. Browser/window/find shortcuts leave
        // this source surface, and secondary clicks expose executable context menus.
        _ => false,
    }
}

fn find_action_allowed(action: &Action) -> bool {
    use super::actions::{Button, PlainKey};
    match action {
        Action::Text(text) => !text.is_empty() && !text.chars().any(char::is_control),
        Action::Key(
            PlainKey::Enter
            | PlainKey::Escape
            | PlainKey::Backspace
            | PlainKey::Left
            | PlainKey::Right
            | PlainKey::Home
            | PlainKey::End,
        ) => true,
        Action::Click {
            button: Button::Primary,
            click_count: 1,
            ..
        } => true,
        _ => false,
    }
}

/// Editor permission is a per-event source-surface proof, never an app-wide grant.
fn editor_matches(
    expected: &BoundTarget,
    app: &Owned,
    window: &Owned,
    target: &Owned,
    action: &Action,
    deadline: Instant,
) -> Option<bool> {
    if !editor_action_allowed(action) {
        return Some(false);
    }
    let focused = attr(app.0, "AXFocusedUIElement", deadline)?;
    if !element(focused.0, expected.process.pid) {
        return None;
    }
    let focused_window = attr(focused.0, "AXWindow", deadline)?;
    if !equal(&focused_window, window) {
        return None;
    }
    if !standard_editor_window(window, deadline)? {
        return None;
    }
    let writable = writable_value(&focused, deadline)?;
    let focus_path = editor_path(&focused, window, expected.process.pid, deadline)?;
    let bundle = &expected.process.bundle_id;
    if focus_path.find_dialog(bundle, writable).is_some() {
        // Even a pointer action may operate only on the exact focused query.
        if !find_action_allowed(action) || !equal(target, &focused) {
            return Some(false);
        }
    } else {
        if !super::editor_input::allows_path(bundle, &focus_path.nodes, true, writable) {
            return None;
        }
        if matches!(action, Action::Click { .. } | Action::Scroll { .. }) {
            let hit = editor_path(target, window, expected.process.pid, deadline)?;
            if !super::editor_input::allows_path(bundle, &hit.nodes, false, false)
                || !equal(focus_path.editor(), hit.editor())
            {
                return None;
            }
        } else if !equal(target, &focused) {
            return None;
        }
    }
    // A focus switch into the integrated terminal while AX reads were pending invalidates
    // this event, even though the frontmost app and window have not changed.
    let again_focus = attr(app.0, "AXFocusedUIElement", deadline)?;
    let again_window = attr(app.0, "AXFocusedWindow", deadline)?;
    Some(
        equal(&again_focus, &focused)
            && equal(&again_window, window)
            && standard_editor_window(&again_window, deadline)?
            && Instant::now() < deadline,
    )
}

/// Verify this exact scanned dialog is the live focused query's ancestor in this window.
pub(super) fn focused_find_query(
    app: &Owned,
    window: &Owned,
    dialog: &Owned,
    process: &super::privacy::ProcessIdentity,
    deadline: Instant,
) -> Option<Owned> {
    let bundle = &process.bundle_id;
    if !super::editor_input::supports_bundle(bundle) {
        return None;
    }
    let focus = attr(app.0, "AXFocusedUIElement", deadline)?;
    if !element(focus.0, process.pid) || !equal(window, &attr(focus.0, "AXWindow", deadline)?) {
        return None;
    }
    let path = editor_path(&focus, window, process.pid, deadline)?;
    let actual_dialog = path.find_dialog(bundle, writable_value(&focus, deadline)?)?;
    (equal(actual_dialog, dialog)
        && equal(window, &attr(app.0, "AXFocusedWindow", deadline)?)
        && equal(&focus, &attr(app.0, "AXFocusedUIElement", deadline)?))
    .then_some(focus)
}

/// A retained actual editor element, not a label or mutable window title.
pub(crate) fn editor_source_identity(
    expected: &BoundTarget,
    window: &Owned,
    focused: &Owned,
    deadline: Instant,
) -> Option<Owned> {
    let writable = writable_value(focused, deadline)?;
    let path = editor_path(focused, window, expected.process.pid, deadline)?;
    super::editor_input::allows_path(&expected.process.bundle_id, &path.nodes, true, writable)
        .then(|| path.into_editor())
}

/// The focused source and requested context-menu hit must belong to the same real editor.
pub(crate) fn editor_context_hit(
    expected: &BoundTarget,
    app: &Owned,
    window: &Owned,
    hit: &Owned,
    focused: &Owned,
    deadline: Instant,
) -> bool {
    let Some(focused_path) = editor_path(focused, window, expected.process.pid, deadline) else {
        return false;
    };
    let Some(hit_path) = editor_path(hit, window, expected.process.pid, deadline) else {
        return false;
    };
    let Some(writable) = writable_value(focused, deadline) else {
        return false;
    };
    let fresh = attr(app.0, "AXFocusedUIElement", deadline);
    super::editor_input::allows_path(
        &expected.process.bundle_id,
        &focused_path.nodes,
        true,
        writable,
    ) && super::editor_input::allows_path(
        &expected.process.bundle_id,
        &hit_path.nodes,
        false,
        false,
    ) && equal(focused_path.editor(), hit_path.editor())
        && fresh.as_ref().is_some_and(|value| equal(value, focused))
}

fn standard_editor_window(window: &Owned, deadline: Instant) -> Option<bool> {
    let role = string(attr(window.0, "AXRole", deadline)?.0)?;
    let subrole = optional_subrole(window.0, deadline)?;
    let modal = boolean(attr(window.0, "AXModal", deadline)?.0)?;
    Some(role == "AXWindow" && subrole.as_deref() == Some("AXStandardWindow") && !modal)
}

pub(crate) fn writable_value(value: &Owned, deadline: Instant) -> Option<bool> {
    if Instant::now() >= deadline {
        return None;
    }
    let key = Owned::new(unsafe {
        CFStringCreateWithBytes(std::ptr::null(), b"AXValue".as_ptr(), 7, 0x08000100, 0)
    })?;
    let mut settable = 0;
    let status = unsafe { AXUIElementIsAttributeSettable(value.0, key.0, &mut settable) };
    (status == 0 && Instant::now() < deadline).then_some(settable != 0)
}

/// Walk metadata-only ancestors, stopping at the independently bound focused window.
/// Every parent must belong to the expected process. No tree search, text or AX values.
fn editor_path(
    start: &Owned,
    window: &Owned,
    pid: i32,
    deadline: Instant,
) -> Option<super::editor_input::EditorPath<Owned>> {
    super::editor_input::walk_path(
        retain_slot(start.0)?,
        window,
        equal,
        || Instant::now() < deadline,
        |current, at_window| {
            if !element(current.0, pid) {
                return None;
            }
            let role = string(attr(current.0, "AXRole", deadline)?.0)?;
            let subrole = optional_subrole(current.0, deadline)?;
            let (classes, identifier) = if at_window {
                (vec![], String::new())
            } else {
                let classes = match optional_attr(current.0, "AXDOMClassList", deadline)? {
                    Some(value) => array(value.0, 32)?
                        .into_iter()
                        .map(|v| string(v.0))
                        .collect::<Option<Vec<_>>>()?,
                    None => vec![],
                };
                let identifier = match optional_attr(current.0, "AXDOMIdentifier", deadline)? {
                    Some(value) => string(value.0)?,
                    None => String::new(),
                };
                (classes, identifier)
            };
            let parent = if at_window {
                None
            } else {
                Some(attr(current.0, "AXParent", deadline)?)
            };
            Some((
                super::editor_input::Node {
                    role,
                    subrole,
                    classes,
                    identifier,
                },
                parent,
            ))
        },
    )
}

pub(crate) fn application(pid: i32) -> Option<Owned> {
    Owned::new(unsafe { AXUIElementCreateApplication(pid) })
}
pub(crate) fn children(value: &Owned, max: usize, deadline: Instant) -> Vec<Owned> {
    let Some(array) = attr(value.0, "AXChildren", deadline) else {
        return vec![];
    };
    if unsafe { CFGetTypeID(array.0) != CFArrayGetTypeID() } {
        return vec![];
    }
    let n = unsafe { CFArrayGetCount(array.0) };
    if n < 0 {
        return vec![];
    }
    (0..(n as usize).min(max))
        .filter_map(|i| {
            Owned::new(unsafe { CFRetain(CFArrayGetValueAtIndex(array.0, i as isize)) })
        })
        .collect()
}

pub(crate) fn equal(a: &Owned, b: &Owned) -> bool {
    unsafe { CFEqual(a.0, b.0) != 0 }
}

fn safe_submitted_field(value: &str) -> bool {
    let value = value.trim();
    let Some((scheme, _)) = value.split_once(':') else {
        return true;
    };
    let scheme = scheme
        .chars()
        .filter(|c| !c.is_ascii_whitespace() && !c.is_ascii_control())
        .collect::<String>()
        .to_ascii_lowercase();
    if scheme != "https" {
        return false;
    }
    crate::screen::hand_protocol::safe_url(value)
        && tauri::Url::parse(value).is_ok_and(|url| {
            url.scheme() == "https" && url.username().is_empty() && url.password().is_none()
        })
}

/// A native control's role and writable status authorize input independently of model labels.
fn control_allows_input(
    role: &str,
    subrole: Option<&str>,
    name: Option<&str>,
    editable: bool,
    action: &Action,
) -> bool {
    use crate::screen::mac::actions::PlainKey;
    if role == "AXSecureTextField" || subrole == Some("AXSecureTextField") {
        return false;
    }
    if matches!(action, Action::Move(_) | Action::Scroll { .. }) {
        return true;
    }
    if matches!(
        subrole,
        Some("AXCloseButton" | "AXMinimizeButton" | "AXZoomButton" | "AXFullScreenButton")
    ) {
        return false;
    }
    if name.is_some_and(crate::screen::hand_protocol::risky_label) {
        return false;
    }
    if role == "AXTextField" && subrole == Some("AXSearchField") {
        if let Action::Text(value) = action {
            let lower = value.trim_start().to_ascii_lowercase();
            if [
                "javascript:",
                "data:",
                "vbscript:",
                "file:",
                "about:",
                "chrome:",
                "brave:",
                "edge:",
            ]
            .iter()
            .any(|scheme| lower.starts_with(scheme))
            {
                return false;
            }
        }
    }
    let text = editable && (role == "AXTextArea" || role == "AXTextField");
    match action {
        Action::Text(value) => {
            text && (role == "AXTextArea" || !value.contains(['\n', '\r', '\t']))
        }
        Action::Key(PlainKey::Enter | PlainKey::Backspace) => text,
        Action::Click { .. } => name.is_some_and(|name| !name.trim().is_empty()),
        _ => true,
    }
}
#[cfg(test)]
mod input_policy_tests {
    use super::*;
    use crate::screen::mac::actions::PlainKey;
    #[test]
    fn source_editor_actions_cannot_save_execute_or_open_new_surfaces() {
        use crate::screen::mac::actions::{Button, Shortcut};
        for shortcut in [
            Shortcut::Save,
            Shortcut::Find,
            Shortcut::AddressBar,
            Shortcut::NewTab,
            Shortcut::NewDocument,
            Shortcut::Back,
            Shortcut::ShiftTab,
        ] {
            assert!(!editor_action_allowed(&Action::Shortcut(shortcut)));
        }
        assert!(!editor_action_allowed(&Action::Key(PlainKey::Refresh)));
        assert!(editor_action_allowed(&Action::Text("print(1)\n".into())));
        assert!(editor_action_allowed(&Action::Key(PlainKey::Enter)));
        assert!(editor_action_allowed(&Action::Shortcut(
            Shortcut::DocumentStart
        )));
        let point = target::Point { x: 10., y: 20. };
        assert!(editor_action_allowed(&Action::Click {
            point,
            button: Button::Primary,
            click_count: 1
        }));
        assert!(!editor_action_allowed(&Action::Click {
            point,
            button: Button::Secondary,
            click_count: 1
        }));
        assert!(!editor_action_allowed(&Action::Click {
            point,
            button: Button::Primary,
            click_count: 3
        }));
    }
    #[test]
    fn enter_validates_assembled_uri_even_when_typing_was_split_into_chunks() {
        assert!(!safe_submitted_field(" java\tscript:alert(1)"));
        assert!(!safe_submitted_field("data:text/html,secret"));
        assert!(!safe_submitted_field("shortcuts://run-shortcut?name=test"));
        assert!(!safe_submitted_field("x-apple.systempreferences:privacy"));
        assert!(!safe_submitted_field("mailto:someone@example.com"));
        assert!(!safe_submitted_field("custom-app://run"));
        assert!(safe_submitted_field("https://example.com/path"));
        assert!(safe_submitted_field("ordinary search"));
    }
    #[test]
    fn search_fields_cannot_receive_executable_or_local_url_schemes() {
        for value in [
            "javascript:alert(1)",
            " DATA:text/html,secret",
            "file:///private/file",
            "chrome://settings",
        ] {
            assert!(!control_allows_input(
                "AXTextField",
                Some("AXSearchField"),
                None,
                true,
                &Action::Text(value.into())
            ));
        }
        assert!(control_allows_input(
            "AXTextField",
            Some("AXSearchField"),
            None,
            true,
            &Action::Text("https://example.com".into())
        ));
    }
    #[test]
    fn unlabeled_model_keys_never_activate_risky_toolbar_or_window_controls() {
        for name in ["Share", "Delete", "Sign In"] {
            assert!(!control_allows_input(
                "AXButton",
                Some("AXToolbarButton"),
                Some(name),
                false,
                &Action::Key(PlainKey::Enter)
            ));
        }
        assert!(!control_allows_input(
            "AXButton",
            Some("AXCloseButton"),
            Some("Close"),
            false,
            &Action::Text(" ".into())
        ));
        assert!(!control_allows_input(
            "AXButton",
            Some("AXToolbarButton"),
            Some("Insert"),
            false,
            &Action::Text("hello".into())
        ));
    }
    #[test]
    fn document_typing_requires_native_writable_status_and_ordinary_text_role() {
        assert!(control_allows_input(
            "AXTextArea",
            None,
            None,
            true,
            &Action::Text("Hello\nworld".into())
        ));
        assert!(!control_allows_input(
            "AXTextArea",
            None,
            None,
            false,
            &Action::Text("Hello".into())
        ));
        assert!(!control_allows_input(
            "AXTextField",
            Some("AXSecureTextField"),
            None,
            true,
            &Action::Text("Hello".into())
        ));
        assert!(!control_allows_input(
            "AXTextField",
            Some("AXSearchField"),
            None,
            true,
            &Action::Text("Hello\n".into())
        ));
    }
}

#[cfg(test)]
mod attribute_boundary_tests {
    use super::*;
    #[test]
    fn missing_failed_or_malformed_metadata_is_never_optional_absence() {
        assert_eq!(attribute_read(0, true), AttributeRead::Value);
        assert_eq!(attribute_read(-25205, false), AttributeRead::Absent);
        for (status, present) in [
            (0, false),
            (-25205, true),
            (-25204, false),
            (-25212, false),
            (-25202, false),
            (-1, true),
        ] {
            assert_eq!(attribute_read(status, present), AttributeRead::Unavailable);
        }
        assert!(retain_slot(std::ptr::null()).is_none());
        assert!(array(std::ptr::null(), 128).is_none());
    }
}
