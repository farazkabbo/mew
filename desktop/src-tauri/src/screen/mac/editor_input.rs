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

/// Bounded parent traversal shared by native AX and synthetic metadata fixtures.
pub(super) fn walk_path<T>(
    start: T,
    window: &T,
    same: impl Fn(&T, &T) -> bool,
    valid: impl Fn() -> bool,
    mut read: impl FnMut(&T, bool) -> Option<(Node, Option<T>)>,
) -> Option<(Vec<Node>, T)> {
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
            return Some((nodes, seen.swap_remove(editor?)));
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
