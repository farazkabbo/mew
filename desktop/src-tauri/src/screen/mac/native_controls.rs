//! Per-event ordinary native control proof. No values, document paths, input or logging.
use super::{
    actions::{Action, BoundTarget, Button, PlainKey, Shortcut},
    hand_policy_ax as ax, privacy, target, window_privacy,
};
use std::time::Instant;
const MAX_PATH: usize = 32;
#[derive(Debug, Clone, PartialEq, Eq)]
struct Metadata {
    role: String,
    subrole: Option<String>,
    title: Option<String>,
    description: Option<String>,
    identifier: Option<String>,
    editable: bool,
}
fn forbidden_name(name: &str) -> bool {
    // Split camel-case control identifiers as well as ordinary human-readable labels.
    let mut words = String::with_capacity(name.len());
    let mut previous_lower = false;
    for c in name.chars() {
        if c.is_uppercase() && previous_lower {
            words.push(' ');
        }
        words.push(c);
        previous_lower = c.is_lowercase() || c.is_ascii_digit();
    }
    let lower = name.to_ascii_lowercase();
    ["terminal", "console", "shell", "command", "worksheet"]
        .iter()
        .any(|part| lower.contains(part))
        || crate::screen::hand_protocol::risky_label(&words)
        || words.split(|c: char| !c.is_alphanumeric()).any(|word| {
            matches!(
                word.to_ascii_lowercase().as_str(),
                "terminal"
                    | "console"
                    | "shell"
                    | "command"
                    | "execute"
                    | "run"
                    | "save"
                    | "refresh"
                    | "address"
                    | "url"
                    | "location"
            )
        })
}
impl Metadata {
    fn ordinary(&self) -> bool {
        window_privacy::native_node(&self.role, self.subrole.as_deref())
            && !matches!(
                self.subrole.as_deref(),
                Some("AXCloseButton" | "AXMinimizeButton" | "AXZoomButton" | "AXFullScreenButton")
            )
            && [&self.title, &self.description, &self.identifier]
                .into_iter()
                .flatten()
                .all(|v| !forbidden_name(v))
    }
    fn name(&self) -> Option<&str> {
        self.title
            .as_deref()
            .filter(|v| !v.trim().is_empty())
            .or_else(|| self.description.as_deref().filter(|v| !v.trim().is_empty()))
    }
    fn allows(&self, action: &Action, label: Option<&str>) -> bool {
        if !self.ordinary()
            || label.is_some_and(|label| {
                self.name()
                    .is_none_or(|name| !name.trim().eq_ignore_ascii_case(label.trim()))
            })
        {
            return false;
        }
        let text = self.editable
            && matches!(self.role.as_str(), "AXTextField" | "AXTextArea")
            && self.subrole.is_none();
        let collection = self.name().is_some()
            && self.subrole.is_none()
            // AXList is the SDK's standard list role, including document sidebars. Like
            // tables/outlines it receives selection navigation only, never activation.
            && matches!(self.role.as_str(), "AXTable" | "AXOutline" | "AXList");
        match action {
            Action::Move(_) | Action::Scroll { .. } => true,
            Action::Text(value) => {
                text && !value.is_empty()
                    && !value
                        .chars()
                        .any(|c| c.is_control() && !(c == '\n' && self.role == "AXTextArea"))
            }
            Action::Key(PlainKey::Enter) => text && self.role == "AXTextArea",
            Action::Key(
                PlainKey::Up
                | PlainKey::Down
                | PlainKey::PageUp
                | PlainKey::PageDown
                | PlainKey::Home
                | PlainKey::End,
            ) => text || collection,
            Action::Key(PlainKey::Backspace | PlainKey::Left | PlainKey::Right) => text,
            // Traversal can activate arbitrary custom handlers; only ordinary editable focus.
            Action::Key(PlainKey::Tab)
            | Action::Shortcut(
                Shortcut::ShiftTab | Shortcut::DocumentStart | Shortcut::DocumentEnd,
            ) => text,
            Action::Click {
                button: Button::Primary,
                click_count: 1,
                ..
            } => {
                self.name().is_some()
                    && matches!(
                        self.role.as_str(),
                        "AXButton"
                            | "AXCheckBox"
                            | "AXRadioButton"
                            | "AXTextField"
                            | "AXTextArea"
                            | "AXRow"
                            | "AXCell"
                            | "AXDisclosureTriangle"
                    )
            }
            // In a verified document text control a double click selects a word. Rows,
            // links, buttons and readonly text do not inherit this activation gesture.
            Action::Click {
                button: Button::Primary,
                click_count: 2,
                ..
            } => text && self.name().is_some(),
            _ => false,
        }
    }
}
fn click_focus_matches(action: &Action, target_focused: bool) -> bool {
    !matches!(action, Action::Click { click_count: 2, .. }) || target_focused
}
/// Bounded real ancestor traversal. Cycles, changed windows, opaque metadata and gaps fail closed.
fn walk<N>(
    start: N,
    window: &N,
    equal: impl Fn(&N, &N) -> bool,
    mut read: impl FnMut(&N, bool) -> Option<(Metadata, Option<N>)>,
) -> Option<Vec<(N, Metadata)>> {
    let mut path = Vec::new();
    let mut current = start;
    for _ in 0..MAX_PATH {
        if path.iter().any(|(old, _)| equal(old, &current)) {
            return None;
        }
        let at_window = equal(&current, window);
        let (metadata, parent) = read(&current, at_window)?;
        if at_window {
            if metadata.role != "AXWindow"
                || metadata.subrole.as_deref() != Some("AXStandardWindow")
                || parent.is_some()
                || metadata.name().is_none()
                || [&metadata.title, &metadata.description, &metadata.identifier]
                    .into_iter()
                    .flatten()
                    .any(|v| forbidden_name(v))
            {
                return None;
            }
            path.push((current, metadata));
            return Some(path);
        }
        if !metadata.ordinary() {
            return None;
        }
        path.push((current, metadata));
        current = parent?;
    }
    None
}
fn same_path<N>(a: &[(N, Metadata)], b: &[(N, Metadata)], equal: impl Fn(&N, &N) -> bool) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|((a, am), (b, bm))| equal(a, b) && am == bm)
}
fn optional_string(node: &ax::Owned, key: &str, deadline: Instant) -> Option<Option<String>> {
    match ax::optional_attr(node.0, key, deadline)? {
        None => Some(None),
        Some(value) => Some(Some(ax::string(value.0)?)),
    }
}

fn standard(
    expected: &BoundTarget,
    app: &ax::Owned,
    window: &ax::Owned,
    deadline: Instant,
) -> Option<bool> {
    let pid = expected.process.pid;
    if !ax::element(app.0, pid)
        || !ax::element(window.0, pid)
        || privacy::process_identity(pid).as_ref() != Some(&expected.process)
    {
        return None;
    }
    let focused = ax::attr(app.0, "AXFocusedWindow", deadline)?;
    let pos = ax::pair(ax::attr(window.0, "AXPosition", deadline)?.0, 1)?;
    let size = ax::pair(ax::attr(window.0, "AXSize", deadline)?.0, 2)?;
    Some(
        ax::equal(&focused, window)
            && target::Rect::new(pos.a, pos.b, size.a, size.b) == Some(expected.bounds)
            && ax::string(ax::attr(window.0, "AXRole", deadline)?.0)? == "AXWindow"
            && optional_string(window, "AXSubrole", deadline)?.as_deref()
                == Some("AXStandardWindow")
            && !ax::boolean(ax::attr(window.0, "AXModal", deadline)?.0)?
            && !ax::boolean(ax::attr(window.0, "AXMinimized", deadline)?.0)?
            && Instant::now() < deadline,
    )
}
fn path(
    start: &ax::Owned,
    window: &ax::Owned,
    pid: i32,
    deadline: Instant,
) -> Option<Vec<(ax::Owned, Metadata)>> {
    walk(
        ax::retain_slot(start.0)?,
        window,
        ax::equal,
        |node, at_window| {
            if Instant::now() >= deadline || !ax::element(node.0, pid) {
                return None;
            }
            if !at_window && !ax::equal(&ax::attr(node.0, "AXWindow", deadline)?, window) {
                return None;
            }
            let role = ax::string(ax::attr(node.0, "AXRole", deadline)?.0)?;
            let subrole = optional_string(node, "AXSubrole", deadline)?;
            // DOM metadata is not an ordinary native surface, even with a native-looking role.
            if !at_window
                && (ax::optional_attr(node.0, "AXDOMIdentifier", deadline)?.is_some()
                    || ax::optional_attr(node.0, "AXDOMClassList", deadline)?.is_some())
            {
                return None;
            }
            let metadata = Metadata {
                editable: if matches!(role.as_str(), "AXTextArea" | "AXTextField") {
                    ax::writable_value(node, deadline)?
                } else {
                    false
                },
                title: optional_string(node, "AXTitle", deadline)?,
                description: optional_string(node, "AXDescription", deadline)?,
                identifier: optional_string(node, "AXIdentifier", deadline)?,
                role,
                subrole,
            };
            let parent = if at_window {
                None
            } else {
                Some(ax::attr(node.0, "AXParent", deadline)?)
            };
            Some((metadata, parent))
        },
    )
}
/// Caller supplies a current approval lease and full strict-native window proof first.
pub(super) fn matches(
    expected: &BoundTarget,
    app: &ax::Owned,
    window: &ax::Owned,
    target: &ax::Owned,
    action: &Action,
    label: Option<&str>,
    deadline: Instant,
) -> Option<bool> {
    if !standard(expected, app, window, deadline)? {
        return Some(false);
    }
    let pid = expected.process.pid;
    let focus = ax::attr(app.0, "AXFocusedUIElement", deadline)?;
    let focus_path = path(&focus, window, pid, deadline)?;
    let target_path = path(target, window, pid, deadline)?;
    let point = match action {
        Action::Move(p) | Action::Click { point: p, .. } | Action::Scroll { point: p, .. } => {
            Some(*p)
        }
        _ => None,
    };
    if !click_focus_matches(action, ax::equal(&focus, target))
        || point.is_none() && !ax::equal(&focus, target)
    {
        return Some(false);
    }
    if !target_path.first()?.1.allows(action, label) {
        return Some(false);
    }
    // Read metadata before repeating hit-test. Hit identity alone cannot catch node reuse.
    if let Some(point) = point {
        if !expected.bounds.contains(point)
            || !ax::equal(&ax::hit(app, pid, point, deadline)?, target)
        {
            return Some(false);
        }
    }
    let again_focus = ax::attr(app.0, "AXFocusedUIElement", deadline)?;
    if !ax::equal(&again_focus, &focus) || !standard(expected, app, window, deadline)? {
        return Some(false);
    }
    let again_target = path(target, window, pid, deadline)?;
    let again_focus_path = path(&again_focus, window, pid, deadline)?;
    if !same_path(&target_path, &again_target, ax::equal)
        || !same_path(&focus_path, &again_focus_path, ax::equal)
        || !again_target.first()?.1.allows(action, label)
    {
        return Some(false);
    }
    if let Some(point) = point {
        if !ax::equal(&ax::hit(app, pid, point, deadline)?, target) {
            return Some(false);
        }
    }
    Some(
        ax::equal(&ax::attr(app.0, "AXFocusedUIElement", deadline)?, &focus)
            && standard(expected, app, window, deadline)?
            && Instant::now() < deadline,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn named_native_document_collections_allow_only_vertical_selection_navigation() {
        for role in ["AXTable", "AXOutline", "AXList"] {
            let mut node = metadata(role);
            for key in [
                PlainKey::Up,
                PlainKey::Down,
                PlainKey::Home,
                PlainKey::End,
                PlainKey::PageUp,
                PlainKey::PageDown,
            ] {
                assert!(!node.allows(&Action::Key(key), None), "unnamed {role}");
                node.title = Some("Document sections".into());
                assert!(node.allows(&Action::Key(key), None), "{role} {key:?}");
                node.title = None;
            }
            node.title = Some("Document sections".into());
            for key in [
                PlainKey::Enter,
                PlainKey::Backspace,
                PlainKey::Tab,
                PlainKey::Left,
                PlainKey::Right,
                PlainKey::Escape,
                PlainKey::Refresh,
            ] {
                assert!(!node.allows(&Action::Key(key), None), "{role} {key:?}");
            }
            assert!(!node.allows(&Action::Text("replacement".into()), None));
            for shortcut in [
                Shortcut::ShiftTab,
                Shortcut::DocumentStart,
                Shortcut::DocumentEnd,
                Shortcut::Save,
                Shortcut::Find,
                Shortcut::AddressBar,
                Shortcut::NewTab,
                Shortcut::NewDocument,
                Shortcut::Back,
            ] {
                assert!(!node.allows(&Action::Shortcut(shortcut), None));
            }
            assert!(!node.allows(&Action::Key(PlainKey::Down), Some("Other sections")));
            node.identifier = Some("RunCommand".into());
            assert!(!node.allows(&Action::Key(PlainKey::Down), None));
        }
        for role in ["AXRow", "AXCell", "AXBrowser", "AXTabGroup", "AXButton"] {
            let mut node = metadata(role);
            node.title = Some("Document sections".into());
            assert!(!node.allows(&Action::Key(PlainKey::Down), None), "{role}");
        }
    }
    fn metadata(role: &str) -> Metadata {
        Metadata {
            role: role.into(),
            subrole: None,
            title: None,
            description: None,
            identifier: None,
            editable: role == "AXTextArea" || role == "AXTextField",
        }
    }
    fn window() -> Metadata {
        Metadata {
            subrole: Some("AXStandardWindow".into()),
            title: Some("Synthetic document".into()),
            ..metadata("AXWindow")
        }
    }
    fn tree(id: &usize, at_window: bool) -> Option<(Metadata, Option<usize>)> {
        Some(if at_window {
            (window(), None)
        } else if *id == 0 {
            (metadata("AXTextArea"), Some(1))
        } else {
            (metadata("AXGroup"), Some(2))
        })
    }
    #[test]
    fn command_or_unlabeled_windows_cannot_supply_document_controls() {
        for title in [None, Some("Shell worksheet"), Some("Console")] {
            let mut root = window();
            root.title = title.map(str::to_owned);
            let path = walk(
                0usize,
                &1,
                |a, b| a == b,
                |id, at_window| {
                    if at_window {
                        Some((root.clone(), None))
                    } else {
                        Some((metadata("AXTextArea"), Some(id + 1)))
                    }
                },
            );
            assert!(path.is_none());
        }
    }
    #[test]
    fn actual_walk_requires_complete_ordinary_path_to_exact_window() {
        let path = walk(0, &2, |a, b| a == b, tree).unwrap();
        assert_eq!(path.iter().map(|v| v.0).collect::<Vec<_>>(), vec![0, 1, 2]);
        for role in [
            "AXWebArea",
            "AXSecureTextField",
            "AXUnknown",
            "AXSheet",
            "AXMenuItem",
        ] {
            assert!(
                walk(
                    0,
                    &2,
                    |a, b| a == b,
                    |id, end| {
                        let (mut m, p) = tree(id, end)?;
                        if *id == 1 {
                            m.role = role.into();
                        }
                        Some((m, p))
                    }
                )
                .is_none(),
                "{role}"
            );
        }
        for subrole in [
            "AXSecureTextField",
            "AXDocument",
            "AXLandmarkMain",
            "AXCodeStyleGroup",
            "AXWebApplication",
            "AXUnknown",
        ] {
            assert!(
                walk(
                    0,
                    &2,
                    |a, b| a == b,
                    |id, end| {
                        let (mut m, p) = tree(id, end)?;
                        if *id == 1 {
                            m.subrole = Some(subrole.into());
                        }
                        Some((m, p))
                    }
                )
                .is_none(),
                "{subrole}"
            );
        }
    }
    #[test]
    fn cycles_gaps_wrong_window_depth_and_expired_reads_refuse() {
        assert!(walk(
            0,
            &2,
            |a, b| a == b,
            |_, _| Some((metadata("AXGroup"), Some(0)))
        )
        .is_none());
        assert!(walk(0, &2, |a, b| a == b, |_, _| None).is_none());
        assert!(walk(
            0,
            &2,
            |a, b| a == b,
            |_, _| Some((metadata("AXGroup"), None))
        )
        .is_none());
        assert!(walk(
            0,
            &100,
            |a, b| a == b,
            |id, _| Some((metadata("AXGroup"), Some(id + 1)))
        )
        .is_none());
        assert!(walk(
            0,
            &2,
            |a, b| a == b,
            |id, end| {
                let (mut m, p) = tree(id, end)?;
                if end {
                    m.subrole = Some("AXDialog".into());
                }
                Some((m, p))
            }
        )
        .is_none());
    }
    #[test]
    fn ordinary_controls_never_inherit_terminal_or_execution_ancestor() {
        for name in [
            "Terminal",
            "console editor",
            "Shell",
            "Run",
            "Save",
            "Address",
            "Delete",
            "AXTerminal",
            "RunProgram",
            "SaveAs",
            "executeTask",
            "refreshDocument",
        ] {
            let mut group = metadata("AXGroup");
            group.identifier = Some(name.into());
            assert!(
                walk(
                    0,
                    &2,
                    |a, b| a == b,
                    |id, end| {
                        if *id == 1 {
                            Some((group.clone(), Some(2)))
                        } else {
                            tree(id, end)
                        }
                    }
                )
                .is_none(),
                "{name}"
            );
        }
    }
    #[test]
    fn typing_enter_and_navigation_require_ordinary_writable_focus() {
        let mut area = metadata("AXTextArea");
        assert!(area.allows(&Action::Text("Hello\nworld".into()), None));
        assert!(area.allows(&Action::Key(PlainKey::Enter), None));
        for shortcut in [
            Shortcut::DocumentStart,
            Shortcut::DocumentEnd,
            Shortcut::ShiftTab,
        ] {
            assert!(area.allows(&Action::Shortcut(shortcut), None));
        }
        for key in [
            PlainKey::Backspace,
            PlainKey::Up,
            PlainKey::Down,
            PlainKey::Left,
            PlainKey::Right,
            PlainKey::PageUp,
            PlainKey::PageDown,
            PlainKey::Home,
            PlainKey::End,
            PlainKey::Tab,
        ] {
            assert!(area.allows(&Action::Key(key), None));
        }
        for text in ["hello\t", "hello\r", "hello\0"] {
            assert!(!area.allows(&Action::Text(text.into()), None));
        }
        area.editable = false;
        assert!(!area.allows(&Action::Text("Hello".into()), None));
        assert!(!area.allows(&Action::Shortcut(Shortcut::DocumentEnd), None));
        let field = metadata("AXTextField");
        assert!(field.allows(&Action::Text("hello".into()), None));
        assert!(!field.allows(&Action::Key(PlainKey::Enter), None));
        assert!(!field.allows(&Action::Text("hello\n".into()), None));
        let search = Metadata {
            subrole: Some("AXSearchField".into()),
            ..field
        };
        assert!(!search.allows(&Action::Text("hello".into()), None));
    }
    #[test]
    fn positive_named_single_primary_controls_deny_risky_names_and_shortcuts() {
        let point = target::Point { x: 10., y: 10. };
        let click = Action::Click {
            point,
            button: Button::Primary,
            click_count: 1,
        };
        let mut button = metadata("AXButton");
        assert!(!button.allows(&click, None));
        button.title = Some("Bold".into());
        assert!(button.allows(&click, Some(" bold ")));
        assert!(!button.allows(&click, Some("Italic")));
        for action in [
            Action::Click {
                point,
                button: Button::Secondary,
                click_count: 1,
            },
            Action::Click {
                point,
                button: Button::Primary,
                click_count: 2,
            },
            Action::Shortcut(Shortcut::Save),
            Action::Shortcut(Shortcut::NewDocument),
            Action::Shortcut(Shortcut::AddressBar),
            Action::Shortcut(Shortcut::Find),
            Action::Key(PlainKey::Refresh),
            Action::Key(PlainKey::Enter),
            Action::Text(" ".into()),
        ] {
            assert!(!button.allows(&action, None));
        }
        for name in ["Delete", "Run", "Save", "Refresh", "Address", "Sign In"] {
            button.title = Some(name.into());
            assert!(!button.allows(&click, None), "{name}");
        }
        button.title = Some("Bold".into());
        button.description = Some("Run command".into());
        assert!(!button.allows(&click, None));
    }
    #[test]
    fn document_selection_is_named_single_click_or_writable_text_word_selection() {
        let click = |count, button| Action::Click {
            point: target::Point { x: 10., y: 10. },
            button,
            click_count: count,
        };
        for role in ["AXRow", "AXCell", "AXDisclosureTriangle"] {
            let mut node = metadata(role);
            assert!(!node.allows(&click(1, Button::Primary), None));
            node.title = Some("Chapter one".into());
            assert!(
                node.allows(&click(1, Button::Primary), Some("Chapter one")),
                "{role}"
            );
            assert!(!node.allows(&click(2, Button::Primary), None));
            assert!(!node.allows(&click(1, Button::Secondary), None));
            assert!(!node.allows(&Action::Key(PlainKey::Enter), None));
            node.title = Some("Run command".into());
            assert!(!node.allows(&click(1, Button::Primary), None));
        }
        for role in ["AXTextArea", "AXTextField"] {
            let mut node = metadata(role);
            node.description = Some("Document text".into());
            assert!(node.allows(&click(2, Button::Primary), None));
            assert!(!node.allows(&click(3, Button::Primary), None));
            assert!(!node.allows(&click(2, Button::Secondary), None));
            node.editable = false;
            assert!(!node.allows(&click(2, Button::Primary), None));
        }
        let mut link = metadata("AXLink");
        link.title = Some("Chapter one".into());
        assert!(!link.allows(&click(1, Button::Primary), None));
        assert!(!link.allows(&click(2, Button::Primary), None));
    }
    #[test]
    fn word_selection_requires_the_exact_text_target_to_already_hold_focus() {
        let click = |count| Action::Click {
            point: target::Point { x: 10., y: 10. },
            button: Button::Primary,
            click_count: count,
        };
        assert!(click_focus_matches(&click(1), false));
        assert!(!click_focus_matches(&click(2), false));
        assert!(click_focus_matches(&click(2), true));
    }
    #[test]
    fn repeated_real_paths_detect_reused_identity_and_ancestor_or_writability_races() {
        let first = walk(0, &2, |a, b| a == b, tree).unwrap();
        let unchanged = walk(0, &2, |a, b| a == b, tree).unwrap();
        assert!(same_path(&first, &unchanged, |a, b| a == b));
        for changed in 0..4 {
            let mut again = walk(0, &2, |a, b| a == b, tree).unwrap();
            match changed {
                0 => again[0].1.editable = false,
                1 => again[0].1.title = Some("Save".into()),
                2 => again[1].0 = 3,
                _ => again[1].1.identifier = Some("terminal".into()),
            }
            assert!(!same_path(&first, &again, |a, b| a == b));
        }
    }
}
