//! Finder selection/navigation is separate from arbitrary app or file execution authority.
//! Folder opening additionally validates a native file URL locally; no paths leave this policy.
#[path = "finder_folders.rs"]
mod folders;

pub(super) fn supports_bundle(bundle: &str) -> bool {
    bundle.eq_ignore_ascii_case("com.apple.finder")
}
#[derive(Clone, Copy)]
enum Operation {
    Select,
    OpenFolder,
    Scroll,
    Navigate,
}
fn allows_path(roles: &[String], operation: Operation) -> bool {
    if roles.len() < 2 || roles.len() > 24 || roles.last().map(String::as_str) != Some("AXWindow") {
        return false;
    }
    let collection = |role: &str| matches!(role, "AXOutline" | "AXTable" | "AXList" | "AXBrowser");
    let first = roles[0].as_str();
    let target = match operation {
        Operation::Select | Operation::OpenFolder => {
            matches!(first, "AXRow" | "AXCell" | "AXStaticText" | "AXImage")
        }
        Operation::Navigate => collection(first),
        Operation::Scroll => {
            collection(first)
                || matches!(
                    first,
                    "AXRow" | "AXCell" | "AXStaticText" | "AXImage" | "AXScrollArea"
                )
        }
    };
    target
        && roles[..roles.len() - 1].iter().all(|role| {
            matches!(
                role.as_str(),
                "AXRow"
                    | "AXCell"
                    | "AXStaticText"
                    | "AXImage"
                    | "AXOutline"
                    | "AXTable"
                    | "AXList"
                    | "AXBrowser"
                    | "AXGroup"
                    | "AXScrollArea"
                    | "AXSplitGroup"
            )
        })
        && roles.iter().any(|role| collection(role))
}

use super::{
    actions::{Action, BoundTarget, Button, PlainKey},
    hand_policy_ax as ax,
};
use std::time::Instant;

fn operation(action: &Action) -> Option<Operation> {
    match action {
        Action::Click {
            button: Button::Primary,
            click_count: 1,
            ..
        } => Some(Operation::Select),
        Action::Click {
            button: Button::Primary,
            click_count: 2,
            ..
        } => Some(Operation::OpenFolder),
        Action::Shortcut(super::actions::Shortcut::Back) => Some(Operation::Navigate),
        Action::Scroll { .. } => Some(Operation::Scroll),
        Action::Key(
            PlainKey::Up
            | PlainKey::Down
            | PlainKey::Left
            | PlainKey::Right
            | PlainKey::PageUp
            | PlainKey::PageDown
            | PlainKey::Home
            | PlainKey::End,
        ) => Some(Operation::Navigate),
        // File execution/opening, menus, renaming and destructive shortcuts are not list navigation.
        _ => None,
    }
}
fn ordinary_window(window: &ax::Owned, deadline: Instant) -> Option<bool> {
    Some(
        ax::string(ax::attr(window.0, "AXRole", deadline)?.0)? == "AXWindow"
            && ax::string(ax::attr(window.0, "AXSubrole", deadline)?.0)? == "AXStandardWindow"
            && !ax::boolean(ax::attr(window.0, "AXModal", deadline)?.0)?,
    )
}
/// Called only after normal Hand consent, current process/window, occlusion and privacy checks.
pub(super) fn matches(
    expected: &BoundTarget,
    app: &ax::Owned,
    window: &ax::Owned,
    target: &ax::Owned,
    action: &Action,
    deadline: Instant,
) -> Option<bool> {
    let operation = operation(action)?;
    if !supports_bundle(&expected.process.bundle_id) || !ordinary_window(window, deadline)? {
        return None;
    }
    let focus = ax::attr(app.0, "AXFocusedUIElement", deadline)?;
    if matches!(operation, Operation::Navigate) && !ax::equal(&focus, target) {
        return None;
    }
    let before = path(target, window, expected.process.pid, deadline)?;
    if !allows_path(&before.roles, operation) {
        return Some(false);
    }
    let folder = if matches!(operation, Operation::OpenFolder) {
        Some(folder(&before, deadline)?)
    } else {
        None
    };
    if let Some(original) = &folder {
        if *original != self::folder(&before, deadline)? {
            return Some(false);
        }
    }
    revalidate(
        &before,
        &focus,
        window,
        ax::equal,
        || path(target, window, expected.process.pid, deadline),
        || {
            if !ordinary_window(window, deadline)? {
                return None;
            }
            // All potentially blocking filesystem reads have completed. Re-read URL and
            // hit coordinates now: a retained row can move or be reused during those reads.
            let hit = if let Some(original) = &folder {
                if !original.names(&folder_url(&before, deadline)?) {
                    return None;
                }
                let Action::Click { point, .. } = action else {
                    return None;
                };
                Some(ax::hit(app, expected.process.pid, *point, deadline)?)
            } else {
                None
            };
            let after_window = ax::attr(app.0, "AXFocusedWindow", deadline)?;
            let after_focus = ax::attr(app.0, "AXFocusedUIElement", deadline)?;
            Some((after_focus, after_window, hit))
        },
        || Instant::now() < deadline,
    )
}

fn folder(path: &Path<ax::Owned>, deadline: Instant) -> Option<folders::Proof> {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::NSString;
    use std::os::unix::fs::MetadataExt;
    let home = std::path::PathBuf::from(std::env::var_os("HOME")?);
    unsafe extern "C" {
        fn geteuid() -> u32;
    }
    let uid = unsafe { geteuid() };
    if std::fs::metadata(&home).ok()?.uid() != uid {
        return None;
    }
    let file = folder_url(path, deadline)?;
    folders::Proof::read(&file, &home, uid, |p| {
        p.to_str().is_none_or(|p| {
            NSWorkspace::sharedWorkspace().isFilePackageAtPath(&NSString::from_str(p))
        })
    })
}
fn folder_url(path: &Path<ax::Owned>, deadline: Instant) -> Option<std::path::PathBuf> {
    for (role, node) in path.roles.iter().zip(&path.nodes) {
        if !matches!(
            role.as_str(),
            "AXImage" | "AXStaticText" | "AXCell" | "AXRow"
        ) {
            break;
        }
        if Instant::now() >= deadline {
            return None;
        }
        if let Some(url) = ax::optional_attr(node.0, "AXURL", deadline)? {
            return ax::local_file_url(url.0);
        }
    }
    None
}

struct Node<T> {
    role: String,
    subrole: Option<String>,
    belongs: bool,
    modal: Option<bool>,
    parent: Option<T>,
}
struct Path<T> {
    roles: Vec<String>,
    nodes: Vec<T>,
}
/// The same bounded metadata traversal is exercised by native reads and synthetic fixtures.
fn walk_path<T>(
    start: T,
    window: &T,
    same: impl Fn(&T, &T) -> bool,
    valid: impl Fn() -> bool,
    mut read: impl FnMut(&T, bool) -> Option<Node<T>>,
) -> Option<Path<T>> {
    let mut current = start;
    let mut nodes = Vec::new();
    let mut roles = Vec::new();
    for _ in 0..24 {
        if !valid() || nodes.iter().any(|old| same(old, &current)) {
            return None;
        }
        let at_window = same(&current, window);
        let node = read(&current, at_window)?;
        if !valid() || !node.belongs {
            return None;
        }
        if at_window {
            if node.role != "AXWindow"
                || node.subrole.as_deref() != Some("AXStandardWindow")
                || node.modal != Some(false)
            {
                return None;
            }
            roles.push(node.role);
            nodes.push(current);
            return Some(Path { roles, nodes });
        }
        if let Some(subrole) = node.subrole.as_deref() {
            if !matches!(
                (node.role.as_str(), subrole),
                ("AXRow", "AXOutlineRow" | "AXTableRow")
            ) {
                return None;
            }
        }
        roles.push(node.role);
        nodes.push(current);
        current = node.parent?;
    }
    None
}
fn revalidate<T>(
    before: &Path<T>,
    focus: &T,
    window: &T,
    same: impl Fn(&T, &T) -> bool,
    sample_path: impl FnOnce() -> Option<Path<T>>,
    sample_current: impl FnOnce() -> Option<(T, T, Option<T>)>,
    valid: impl Fn() -> bool,
) -> Option<bool> {
    let after = sample_path()?;
    let (after_focus, after_window, hit) = sample_current()?;
    Some(
        valid()
            && hit.as_ref().is_none_or(|hit| {
                before
                    .nodes
                    .first()
                    .is_some_and(|original| same(original, hit))
            })
            && same_snapshot(
                before,
                &after,
                (focus, &after_focus),
                (window, &after_window),
                same,
            ),
    )
}
fn same_snapshot<T>(
    before: &Path<T>,
    after: &Path<T>,
    focus: (&T, &T),
    window: (&T, &T),
    same: impl Fn(&T, &T) -> bool,
) -> bool {
    same(focus.0, focus.1)
        && same(window.0, window.1)
        && before.roles == after.roles
        && before.nodes.len() == after.nodes.len()
        && before
            .nodes
            .iter()
            .zip(&after.nodes)
            .all(|(a, b)| same(a, b))
}
fn path(
    start: &ax::Owned,
    window: &ax::Owned,
    pid: i32,
    deadline: Instant,
) -> Option<Path<ax::Owned>> {
    walk_path(
        ax::retain_slot(start.0)?,
        window,
        ax::equal,
        || Instant::now() < deadline,
        |current, at_window| {
            if !ax::element(current.0, pid)
                || (!at_window && !ax::equal(&ax::attr(current.0, "AXWindow", deadline)?, window))
            {
                return None;
            }
            let belongs = true;
            let role = ax::string(ax::attr(current.0, "AXRole", deadline)?.0)?;
            let subrole = match ax::optional_attr(current.0, "AXSubrole", deadline)? {
                Some(value) => Some(ax::string(value.0)?),
                None => None,
            };
            Some(Node {
                role,
                subrole,
                belongs,
                modal: if at_window {
                    Some(ax::boolean(ax::attr(current.0, "AXModal", deadline)?.0)?)
                } else {
                    None
                },
                parent: if at_window {
                    None
                } else {
                    Some(ax::attr(current.0, "AXParent", deadline)?)
                },
            })
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn roles(values: &[&str]) -> Vec<String> {
        values.iter().map(|v| (*v).into()).collect()
    }
    #[test]
    fn a_reordered_item_under_the_click_cannot_reuse_a_retained_folder_proof() {
        let first = Path {
            roles: roles(&["AXRow", "AXOutline", "AXWindow"]),
            nodes: vec![1, 2, 3],
        };
        for hit in [1, 9] {
            assert_eq!(
                revalidate(
                    &first,
                    &1,
                    &3,
                    |a, b| a == b,
                    || Some(Path {
                        roles: first.roles.clone(),
                        nodes: first.nodes.clone()
                    }),
                    || Some((1, 3, Some(hit))),
                    || true
                ),
                Some(hit == 1)
            );
        }
    }
    #[test]
    fn primary_double_click_is_a_folder_candidate_not_generic_file_execution() {
        let action = Action::Click {
            point: super::super::target::Point { x: 1., y: 1. },
            button: Button::Primary,
            click_count: 2,
        };
        assert!(operation(&action).is_some());
    }
    #[test]
    fn focus_changed_during_second_ancestry_scan_refuses_navigation() {
        use std::cell::Cell;
        let focus = Cell::new(1);
        let first = Path {
            roles: roles(&["AXRow", "AXOutline", "AXWindow"]),
            nodes: vec![1, 2, 3],
        };
        assert_eq!(
            revalidate(
                &first,
                &1,
                &3,
                |a, b| a == b,
                || {
                    focus.set(9);
                    Some(Path {
                        roles: first.roles.clone(),
                        nodes: first.nodes.clone(),
                    })
                },
                || Some((focus.get(), 3, None)),
                || true
            ),
            Some(false)
        );
    }
    #[test]
    fn changed_ancestor_identity_cannot_reuse_the_same_role_path() {
        let first = Path {
            roles: roles(&["AXRow", "AXOutline", "AXWindow"]),
            nodes: vec![1, 2, 3],
        };
        let mut after = Path {
            roles: first.roles.clone(),
            nodes: first.nodes.clone(),
        };
        assert!(same_snapshot(&first, &after, (&1, &1), (&3, &3), |a, b| a == b));
        after.nodes[1] = 8;
        assert!(!same_snapshot(
            &first,
            &after,
            (&1, &1),
            (&3, &3),
            |a, b| a == b
        ));
        after.nodes[1] = 2;
        assert!(!same_snapshot(
            &first,
            &after,
            (&1, &9),
            (&3, &3),
            |a, b| a == b
        ));
        assert!(!same_snapshot(
            &first,
            &after,
            (&1, &1),
            (&3, &9),
            |a, b| a == b
        ));
    }
    #[test]
    fn actual_traversal_refuses_bad_identity_cycles_depth_expiry_and_window_metadata() {
        use std::cell::Cell;
        let fixture =
            |len: usize, cycle, belongs, modal, subrole: &str, valid: &dyn Fn() -> bool| {
                walk_path(
                    0usize,
                    &(len - 1),
                    |a, b| a == b,
                    valid,
                    |id, at_window| {
                        Some(Node {
                            role: if at_window {
                                "AXWindow".into()
                            } else {
                                "AXGroup".into()
                            },
                            subrole: at_window.then(|| subrole.into()),
                            belongs,
                            modal: at_window.then_some(modal),
                            parent: if at_window {
                                None
                            } else if cycle && *id == 1 {
                                Some(0)
                            } else {
                                Some(id + 1)
                            },
                        })
                    },
                )
            };
        assert!(fixture(24, false, true, false, "AXStandardWindow", &|| true).is_some());
        assert!(fixture(25, false, true, false, "AXStandardWindow", &|| true).is_none());
        assert!(fixture(4, true, true, false, "AXStandardWindow", &|| true).is_none());
        assert!(fixture(4, false, false, false, "AXStandardWindow", &|| true).is_none());
        assert!(fixture(4, false, true, true, "AXStandardWindow", &|| true).is_none());
        assert!(fixture(4, false, true, false, "AXDialog", &|| true).is_none());
        let checks = Cell::new(0);
        assert!(fixture(4, false, true, false, "AXStandardWindow", &|| {
            checks.set(checks.get() + 1);
            checks.get() < 4
        })
        .is_none());
        assert!(walk_path(0usize, &2, |a, b| a == b, || true, |_, _| None).is_none());
    }
    #[test]
    fn file_execution_editing_and_destructive_commands_are_never_navigation() {
        use super::super::{actions::Shortcut, target::Point};
        let point = Point { x: 1., y: 1. };
        for action in [
            Action::Text("test".into()),
            Action::Key(PlainKey::Enter),
            Action::Key(PlainKey::Backspace),
            Action::Key(PlainKey::Tab),
            Action::Shortcut(Shortcut::Save),
            Action::Shortcut(Shortcut::NewDocument),
            Action::Click {
                point,
                button: Button::Primary,
                click_count: 3,
            },
            Action::Click {
                point,
                button: Button::Secondary,
                click_count: 1,
            },
        ] {
            assert!(operation(&action).is_none());
        }
        assert!(operation(&Action::Key(PlainKey::Down)).is_some());
    }
    #[test]
    fn finder_selection_and_navigation_need_a_complete_collection_path() {
        assert!(allows_path(
            &roles(&[
                "AXStaticText",
                "AXRow",
                "AXOutline",
                "AXScrollArea",
                "AXWindow"
            ]),
            Operation::Select
        ));
        assert!(allows_path(
            &roles(&["AXOutline", "AXScrollArea", "AXWindow"]),
            Operation::Navigate
        ));
        assert!(allows_path(
            &roles(&["AXCell", "AXTable", "AXWindow"]),
            Operation::Scroll
        ));
    }
    #[test]
    fn fields_buttons_dialogs_and_missing_or_unknown_ancestry_never_qualify() {
        for role in [
            "AXTextField",
            "AXSecureTextField",
            "AXButton",
            "AXMenuItem",
            "AXWebArea",
            "AXUnknown",
        ] {
            assert!(!allows_path(
                &roles(&[role, "AXRow", "AXOutline", "AXWindow"]),
                Operation::Select
            ));
        }
        assert!(!allows_path(
            &roles(&["AXStaticText", "AXGroup", "AXWindow"]),
            Operation::Select
        ));
        assert!(!allows_path(
            &roles(&["AXRow", "AXOutline"]),
            Operation::Select
        ));
        assert!(!allows_path(
            &roles(&["AXRow", "AXWindow", "AXOutline", "AXWindow"]),
            Operation::Select
        ));
        assert!(!allows_path(
            &roles(&["AXStaticText", "AXRow", "AXOutline", "AXWindow"]),
            Operation::Navigate
        ));
        assert!(!supports_bundle("com.apple.finder.evil"));
    }
}
