//! Positive source-editor input contract, independent of the app's capture permission.
//! Metadata only: never read editor values, file paths, source text or terminal contents.
//!
//! Producer contracts inspected 2026-12-10:
//! https://github.com/microsoft/vscode/blob/main/src/vs/editor/browser/controller/editContext/textArea/textAreaEditContext.ts
//! https://github.com/microsoft/vscode/blob/main/src/vs/workbench/browser/workbench.ts
//! https://github.com/microsoft/vscode/blob/main/src/vs/editor/browser/controller/editContext/native/screenReaderSupport.ts
//! https://github.com/microsoft/vscode/blob/main/src/vs/editor/browser/controller/editContext/native/nativeEditContext.ts
//! https://github.com/microsoft/vscode/blob/main/src/vs/editor/browser/view.ts
//! https://github.com/chromium/chromium/blob/main/ui/accessibility/platform/ax_platform_node_cocoa.mm
//! Additional producer identifiers inspected 2026-12-11:
//! https://github.com/microsoft/vscode/blob/main/copilot_shim/REQUIREMENTS.md
//! https://github.com/VSCodium/vscodium/blob/master/prepare_vscode.sh
//! https://github.com/microsoft/vscode/blob/main/src/vs/editor/contrib/find/browser/findWidget.ts
//! https://github.com/microsoft/vscode/blob/main/src/vs/base/browser/ui/findinput/findInput.ts
//! https://github.com/microsoft/vscode/blob/main/src/vs/base/browser/ui/inputbox/inputBox.ts
//! Chromium maps the widget's ARIA dialog to AXGroup/AXApplicationDialog.
//! Missing/changed AX metadata denies input; these fixtures do not prove installed-app behavior.

pub(super) fn supports_bundle(bundle: &str) -> bool {
    matches!(
        bundle.to_ascii_lowercase().as_str(),
        "com.microsoft.vscode"
            | "com.microsoft.vscodeinsiders"
            | "com.vscodium"
            | "com.vscodium.vscodiuminsiders"
            | "com.todesktop.230313mzl4w4u92"
    )
}

#[derive(Clone, Debug)]
pub(super) struct Node {
    pub role: String,
    pub subrole: Option<String>,
    pub classes: Vec<String>,
    pub identifier: String,
}

pub(super) fn allows_path(bundle: &str, path: &[Node], input: bool, writable: bool) -> bool {
    if !supports_bundle(bundle) || path.is_empty() || path.len() > 24 {
        return false;
    }
    let first = &path[0];
    let legacy = first.classes.iter().any(|c| c == "inputarea")
        && first
            .classes
            .iter()
            .any(|c| c == "monaco-mouse-cursor-text");
    let native = first.classes.iter().any(|c| c == "native-edit-context");
    if input && (!writable || first.role != "AXTextArea" || !(legacy || native)) {
        return false;
    }
    let mut editor = None;
    let mut part = None;
    let mut web = None;
    for (index, node) in path.iter().enumerate() {
        let ordinary_subrole = match node.subrole.as_deref() {
            None => true,
            Some("AXApplicationGroup" | "AXWebApplication" | "AXCodeStyleGroup") => {
                node.role == "AXGroup"
            }
            Some("AXStandardWindow") => node.role == "AXWindow" && index == path.len() - 1,
            Some("AXLandmarkMain") => {
                node.role == "AXGroup" && node.identifier == "workbench.parts.editor"
            }
            _ => false,
        };
        if !ordinary_subrole
            || !matches!(
                node.role.as_str(),
                "AXTextArea"
                    | "AXStaticText"
                    | "AXGroup"
                    | "AXScrollArea"
                    | "AXWebArea"
                    | "AXWindow"
            )
            || node.classes.iter().any(|c| {
                let c = c.to_ascii_lowercase();
                [
                    "ime-text-area",
                    "xterm",
                    "terminal",
                    "repl",
                    "debug",
                    "chat",
                    "interactive",
                    "suggest",
                    "widget",
                    "webview",
                ]
                .iter()
                .any(|denied| c.contains(denied))
            })
        {
            return false;
        }
        if node.classes.iter().any(|c| c == "monaco-editor") && editor.replace(index).is_some() {
            return false;
        }
        if node.identifier == "workbench.parts.editor" && part.replace(index).is_some() {
            return false;
        }
        if node.role == "AXWebArea" && web.replace(index).is_some() {
            return false;
        }
        if node.role == "AXWindow" && index != path.len() - 1 {
            return false;
        }
    }
    matches!((editor, part, web), (Some(editor), Some(part), Some(web)) if editor < part && part < web && web < path.len() - 1)
        && path.last().is_some_and(|n| {
            n.role == "AXWindow" && n.subrole.as_deref() == Some("AXStandardWindow")
        })
}

pub(super) const FIND_DIALOG_SUBROLE: &str = "AXApplicationDialog";

fn has_class(node: &Node, class: &str) -> bool {
    node.classes.iter().any(|value| value == class)
}

fn find_ancestor(node: &Node) -> bool {
    let ordinary_role = matches!(node.role.as_str(), "AXGroup" | "AXScrollArea");
    let ordinary_subrole = node.subrole.is_none()
        || node.role == "AXGroup" && node.subrole.as_deref() == Some("AXApplicationGroup");
    ordinary_role && ordinary_subrole && !find_unsafe_classes(node)
}

fn find_unsafe_classes(node: &Node) -> bool {
    node.classes.iter().any(|class| {
        let class = class.to_ascii_lowercase();
        [
            "replace",
            "xterm",
            "terminal",
            "repl",
            "debug",
            "chat",
            "interactive",
            "suggest",
            "webview",
            "quick-input",
            "command",
            "ime-text-area",
        ]
        .iter()
        .any(|name| class.contains(name))
    })
}

/// This is the DOM dialog exposed by Chromium, inside Monaco's main editor. The only
/// dialog exception requires its visible, query-only state and the ordinary source ancestry.
fn allows_find_widget_path(bundle: &str, path: &[Node]) -> bool {
    let Some(widget) = path.first() else {
        return false;
    };
    if !supports_bundle(bundle)
        || path.len() > 24
        || widget.role != "AXGroup"
        || widget.subrole.as_deref() != Some(FIND_DIALOG_SUBROLE)
        || !["editor-widget", "find-widget", "visible"]
            .iter()
            .all(|class| has_class(widget, class))
        || path.iter().any(find_unsafe_classes)
    {
        return false;
    }
    let Some(editor) = path
        .iter()
        .position(|node| has_class(node, "monaco-editor"))
    else {
        return false;
    };
    editor > 0
        && path[editor].role == "AXGroup"
        && path[1..editor].iter().all(find_ancestor)
        && allows_path(bundle, &path[editor..], false, false)
}

/// Verify the real find input, not the replacement input, a command palette, or an unrelated
/// text field posing as part of the dialog. Electron versions expose the input or textarea role.
pub(super) fn allows_find_path(bundle: &str, path: &[Node], writable: bool) -> bool {
    let Some(input) = path.first() else {
        return false;
    };
    if !writable
        || path.len() > 24
        || !matches!(input.role.as_str(), "AXTextField" | "AXTextArea")
        || input.subrole.is_some()
        || !has_class(input, "input")
        || find_unsafe_classes(input)
    {
        return false;
    }
    let Some(widget) = path.iter().position(|node| has_class(node, "find-widget")) else {
        return false;
    };
    if widget == 0 {
        return false;
    }
    let ancestors = &path[1..widget];
    ancestors.iter().all(find_ancestor)
        && ancestors
            .iter()
            .filter(|node| node.role == "AXGroup" && has_class(node, "monaco-findInput"))
            .count()
            == 1
        && allows_find_widget_path(bundle, &path[widget..])
}

pub(super) struct EditorPath<T> {
    pub nodes: Vec<Node>,
    elements: Vec<T>,
    editor_index: usize,
}

impl<T> EditorPath<T> {
    pub fn editor(&self) -> &T {
        &self.elements[self.editor_index]
    }

    pub fn into_editor(mut self) -> T {
        self.elements.swap_remove(self.editor_index)
    }

    /// The returned element comes from the same walk as the verified input ancestry.
    pub fn find_dialog(&self, bundle: &str, writable: bool) -> Option<&T> {
        if !allows_find_path(bundle, &self.nodes, writable) {
            return None;
        }
        let index = self
            .nodes
            .iter()
            .position(|node| has_class(node, "find-widget"))?;
        self.elements.get(index)
    }
}

/// Bounded parent traversal shared by native AX and synthetic metadata fixtures.
pub(super) fn walk_path<T>(
    start: T,
    window: &T,
    same: impl Fn(&T, &T) -> bool,
    valid: impl Fn() -> bool,
    mut read: impl FnMut(&T, bool) -> Option<(Node, Option<T>)>,
) -> Option<EditorPath<T>> {
    let mut current = start;
    let mut seen = Vec::new();
    let mut nodes = Vec::new();
    let mut editor = None;
    for _ in 0..24 {
        if !valid() || seen.iter().any(|old| same(old, &current)) {
            return None;
        }
        let at_window = same(&current, window);
        let (node, parent) = read(&current, at_window)?;
        if !valid() {
            return None;
        }
        if node.classes.iter().any(|c| c == "monaco-editor")
            && editor.replace(nodes.len()).is_some()
        {
            return None;
        }
        nodes.push(node);
        seen.push(current);
        if at_window {
            return Some(EditorPath {
                nodes,
                elements: seen,
                editor_index: editor?,
            });
        }
        current = parent?;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    fn node(role: &str, classes: &[&str], identifier: &str) -> Node {
        Node {
            role: role.into(),
            subrole: (role == "AXWindow").then(|| "AXStandardWindow".into()),
            classes: classes.iter().map(|s| (*s).into()).collect(),
            identifier: identifier.into(),
        }
    }
    fn path() -> Vec<Node> {
        vec![
            node("AXTextArea", &["inputarea", "monaco-mouse-cursor-text"], ""),
            node("AXGroup", &["monaco-editor"], ""),
            node("AXGroup", &["part", "editor"], "workbench.parts.editor"),
            node("AXWebArea", &[], ""),
            node("AXWindow", &[], ""),
        ]
    }
    fn find_path() -> Vec<Node> {
        let mut dialog = node("AXGroup", &["editor-widget", "find-widget", "visible"], "");
        dialog.subrole = Some("AXApplicationDialog".into());
        vec![
            node("AXTextField", &["input"], ""),
            node("AXGroup", &["monaco-findInput"], ""),
            dialog,
            node("AXGroup", &["monaco-editor"], ""),
            node("AXGroup", &["part", "editor"], "workbench.parts.editor"),
            node("AXWebArea", &[], ""),
            node("AXWindow", &[], ""),
        ]
    }
    #[test]
    fn find_query_requires_actual_widget_in_the_same_source_editor() {
        assert!(allows_find_path("com.microsoft.VSCode", &find_path(), true));
        let mut multiline = find_path();
        multiline[0].role = "AXTextArea".into();
        assert!(allows_find_path("com.microsoft.VSCode", &multiline, true));
        assert!(!allows_find_path(
            "com.microsoft.VSCode",
            &find_path(),
            false
        ));
        assert!(!allows_find_path("com.google.Chrome", &find_path(), true));
        for bad in [
            "replace-widget",
            "quick-input-widget",
            "xterm",
            "suggest-widget",
            "webview",
            "command-palette",
        ] {
            let mut nodes = find_path();
            nodes[2].classes = vec![bad.into()];
            assert!(
                !allows_find_path("com.microsoft.VSCode", &nodes, true),
                "{bad}"
            );
        }
        let mut nodes = find_path();
        nodes[0].role = "AXSecureTextField".into();
        assert!(!allows_find_path("com.microsoft.VSCode", &nodes, true));
        let mut nodes = find_path();
        nodes[2].classes.push("replaceToggled".into());
        assert!(!allows_find_path("com.microsoft.VSCode", &nodes, true));
    }
    #[test]
    fn find_refuses_foreign_surfaces_inside_and_outside_the_editor() {
        let bundle = "com.microsoft.VSCode";
        for class in [
            "quick-input",
            "command-palette",
            "xterm",
            "chat",
            "webview",
            "replace-input",
        ] {
            for index in [1, 3, 4] {
                let mut nodes = find_path();
                nodes.insert(index, node("AXGroup", &[class], ""));
                assert!(
                    !allows_find_path(bundle, &nodes, true),
                    "{class} at {index}"
                );
            }
        }
        let mut nodes = find_path();
        nodes[1].classes = vec!["monaco-replaceInput".into()];
        assert!(!allows_find_path(bundle, &nodes, true));
        let mut nodes = find_path();
        nodes[2].classes.retain(|c| c != "visible");
        assert!(!allows_find_path(bundle, &nodes, true));
        let mut nodes = find_path();
        nodes[2].subrole = None;
        assert!(!allows_find_path(bundle, &nodes, true));
        let mut nodes = find_path();
        nodes.insert(3, node("AXWebArea", &[], ""));
        assert!(!allows_find_path(bundle, &nodes, true));
        let mut nodes = find_path();
        nodes.insert(3, nodes[2].clone());
        assert!(!allows_find_path(bundle, &nodes, true));
    }
    #[test]
    fn find_capture_binds_the_dialog_identity_from_the_writable_query_walk() {
        let nodes = find_path();
        let path = walk_path(
            0,
            &6,
            |a, b| a == b,
            || true,
            |index, at_window| {
                Some((
                    nodes.get(*index)?.clone(),
                    (!at_window).then_some(index + 1),
                ))
            },
        )
        .unwrap();
        assert_eq!(path.find_dialog("com.microsoft.VSCode", true), Some(&2));
        assert_eq!(path.find_dialog("com.microsoft.VSCode", false), None);
        assert_eq!(path.find_dialog("com.google.Chrome", true), None);
        assert_eq!(path.editor(), &3);
        assert_eq!(path.into_editor(), 3);
    }
    #[test]
    fn traversal_reaches_exact_window_but_rejects_peer_cycle_failure_and_expiry() {
        let nodes = path();
        let walk = |window: usize, cycle: bool, fail: bool| {
            walk_path(
                0usize,
                &window,
                |a, b| a == b,
                || true,
                |i, at_window| {
                    if fail && *i == 1 {
                        return None;
                    }
                    Some((
                        nodes.get(*i)?.clone(),
                        if at_window {
                            None
                        } else if cycle && *i == 2 {
                            Some(1)
                        } else {
                            Some(i + 1)
                        },
                    ))
                },
            )
        };
        assert!(walk(4, false, false).is_some());
        assert!(walk(5, false, false).is_none());
        assert!(walk(4, true, false).is_none());
        assert!(walk(4, false, true).is_none());
        let live = std::cell::Cell::new(true);
        assert!(walk_path(
            0usize,
            &4,
            |a, b| a == b,
            || live.get(),
            |i, at_window| {
                if *i == 4 {
                    live.set(false);
                }
                Some((nodes.get(*i)?.clone(), (!at_window).then_some(i + 1)))
            }
        )
        .is_none());
    }
    #[test]
    fn writable_main_source_editor_has_positive_input_contract() {
        for bundle in ["com.microsoft.VSCode", "com.todesktop.230313mzl4w4u92"] {
            assert!(allows_path(bundle, &path(), true, true));
        }
    }
    #[test]
    fn additional_editor_channels_keep_the_complete_source_input_contract() {
        for bundle in [
            "com.microsoft.VSCodeInsiders",
            "com.vscodium",
            "com.vscodium.VSCodiumInsiders",
        ] {
            assert!(allows_path(bundle, &path(), true, true), "{bundle}");
            let mut native = path();
            native[0].classes = vec!["native-edit-context".into()];
            assert!(allows_path(bundle, &native, true, true));
            assert!(!allows_path(bundle, &path(), true, false));
            assert!(!allows_path(&format!("{bundle}.fake"), &path(), true, true));
            for class in ["terminal", "repl", "webview", "debug", "chat"] {
                let mut unsafe_path = path();
                unsafe_path.insert(1, node("AXGroup", &[class], ""));
                assert!(!allows_path(bundle, &unsafe_path, true, true));
            }
            for role in ["AXTextField", "AXButton", "AXLink", "AXWebArea"] {
                let mut wrong_role = path();
                wrong_role[0].role = role.into();
                assert!(!allows_path(bundle, &wrong_role, true, true));
            }
            for ancestor in [1, 2, 3, 4] {
                let mut incomplete = path();
                incomplete.remove(ancestor);
                assert!(!allows_path(bundle, &incomplete, true, true));
            }
            let mut secure = path();
            secure[0].subrole = Some("AXSecureTextField".into());
            assert!(!allows_path(bundle, &secure, true, true));
        }
        for guessed in [
            "org.vscodium",
            "com.vscodium.insiders",
            "com.microsoft.VSCode.Exploration",
        ] {
            assert!(!supports_bundle(guessed));
        }
    }
    #[test]
    fn chromium_documented_group_and_main_landmark_subroles_are_supported() {
        let mut p = path();
        p[1].subrole = Some("AXApplicationGroup".into());
        p[2].subrole = Some("AXLandmarkMain".into());
        assert!(allows_path("com.microsoft.VSCode", &p, true, true));
        p[0].subrole = Some("AXApplicationGroup".into());
        assert!(!allows_path("com.microsoft.VSCode", &p, true, true));
    }
    #[test]
    fn native_edit_context_is_supported_but_hidden_ime_and_readonly_are_not() {
        let mut p = path();
        p[0].classes = vec!["native-edit-context".into()];
        assert!(allows_path("com.microsoft.VSCode", &p, true, true));
        assert!(!allows_path("com.microsoft.VSCode", &p, true, false));
        p[0].classes.push("ime-text-area".into());
        assert!(!allows_path("com.microsoft.VSCode", &p, true, true));
    }
    #[test]
    fn capture_permission_never_grants_terminal_or_unknown_editor_input() {
        assert!(!allows_path("com.apple.dt.Xcode", &path(), true, true));
        assert!(!allows_path(
            "com.microsoft.VSCode.evil",
            &path(),
            true,
            true
        ));
        assert!(!allows_path("com.microsoft.VSCode", &path(), true, false));
        let mut terminal = path();
        terminal[0].classes = vec!["xterm-helper-textarea".into()];
        assert!(!allows_path("com.microsoft.VSCode", &terminal, true, true));
        terminal = path();
        terminal.insert(1, node("AXGroup", &["terminal"], ""));
        assert!(!allows_path("com.microsoft.VSCode", &terminal, true, true));
    }
    #[test]
    fn webviews_repl_chat_secure_fields_and_interactive_controls_are_excluded() {
        for middle in [
            node("AXWebArea", &[], ""),
            node("AXGroup", &["debug-console"], ""),
            node("AXGroup", &["interactive-editor"], ""),
            node("AXButton", &[], ""),
            node("AXLink", &[], ""),
        ] {
            let mut p = path();
            p.insert(1, middle);
            assert!(!allows_path("com.microsoft.VSCode", &p, true, true));
        }
        let mut secure = path();
        secure[0].subrole = Some("AXSecureTextField".into());
        assert!(!allows_path("com.microsoft.VSCode", &secure, true, true));
    }
    #[test]
    fn code_surface_pointer_targets_need_complete_main_editor_ancestry() {
        let mut p = path();
        p[0] = node("AXStaticText", &["view-line"], "");
        assert!(allows_path("com.microsoft.VSCode", &p, false, false));
        assert!(!allows_path("com.microsoft.VSCode", &p, true, true));
        for index in [1, 2, 3, 4] {
            let mut incomplete = p.clone();
            incomplete.remove(index);
            assert!(!allows_path(
                "com.microsoft.VSCode",
                &incomplete,
                false,
                false
            ));
        }
        assert!(!allows_path("com.microsoft.VSCode", &[], false, false));
    }
}
