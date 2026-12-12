//! Metadata-only privacy proof for one AX window, independent of the app's focused window.
//! No text, titles, labels, values, URLs, capture APIs or native input are read here.
use std::{collections::HashSet, time::Instant};
const MAX_NODES: usize = 2048;
const MAX_DEPTH: usize = 32;
struct Node {
    role: String,
    subrole: Option<String>,
    children: Vec<usize>,
    belongs: bool,
    modal: Option<bool>,
}
#[derive(Clone, Copy)]
enum Mode {
    Existing,
    StrictNative,
}
#[cfg(test)]
fn scan(deadline: Instant, read: impl FnMut(usize) -> Option<Node>) -> bool {
    scan_mode(deadline, Mode::Existing, read)
}
fn scan_mode(deadline: Instant, mode: Mode, mut read: impl FnMut(usize) -> Option<Node>) -> bool {
    let mut pending = vec![(0, 0)];
    let mut seen = HashSet::new();
    let mut content = false;
    while let Some((id, depth)) = pending.pop() {
        if Instant::now() >= deadline
            || depth > MAX_DEPTH
            || seen.len() >= MAX_NODES
            || !seen.insert(id)
        {
            return false;
        }
        let Some(node) = read(id) else {
            return false;
        };
        if !node.belongs
            || node.role == "AXSecureTextField"
            || node.subrole.as_deref() == Some("AXSecureTextField")
        {
            return false;
        }
        let ordinary = if depth == 0 {
            node.role == "AXWindow"
                && node.subrole.as_deref() == Some("AXStandardWindow")
                && node.modal == Some(false)
                && !node.children.is_empty()
        } else {
            match mode {
                Mode::Existing => {
                    ordinary_role(&node.role)
                        && ordinary_subrole(&node.role, node.subrole.as_deref())
                }
                Mode::StrictNative => native_node(&node.role, node.subrole.as_deref()),
            }
        };
        if matches!(node.role.as_str(), "AXWebArea" | "AXScrollArea") && node.children.is_empty() {
            return false;
        }
        content |= matches!(
            node.role.as_str(),
            "AXTextArea" | "AXTextField" | "AXStaticText" | "AXImage" | "AXCell"
        );
        if !ordinary || pending.len() + seen.len() + node.children.len() > MAX_NODES {
            return false;
        }
        pending.extend(node.children.into_iter().map(|child| (child, depth + 1)));
    }
    content && Instant::now() < deadline
}
fn ordinary_subrole(role: &str, subrole: Option<&str>) -> bool {
    crate::screen::mac::accessibility_roles::document_group(role, subrole)
        || matches!(
            (role, subrole),
            (_, None)
                | ("AXTextField", Some("AXSearchField"))
                | ("AXRow", Some("AXTableRow" | "AXOutlineRow"))
                | (
                    "AXButton",
                    Some(
                        "AXCloseButton"
                            | "AXMinimizeButton"
                            | "AXZoomButton"
                            | "AXToolbarButton"
                            | "AXFullScreenButton"
                    )
                )
        )
}
/// Strict native proof never inherits the browser/document semantic-group exceptions.
pub(super) fn native_node(role: &str, subrole: Option<&str>) -> bool {
    role != "AXWebArea"
        && ordinary_role(role)
        && !crate::screen::mac::accessibility_roles::document_group(role, subrole)
        && ordinary_subrole(role, subrole)
}
fn ordinary_role(role: &str) -> bool {
    matches!(
        role,
        "AXGroup"
            | "AXSplitGroup"
            | "AXScrollArea"
            | "AXWebArea"
            // Public AXRoleConstants.h / NSAccessibilityConstants.h roles. AXBrowser,
            // AXList and AXScrollBar also form the SDK's documented Finder column view.
            | "AXLink"
            | "AXHeading"
            | "AXList"
            | "AXBrowser"
            | "AXScrollBar"
            | "AXRadioGroup"
            | "AXTextArea"
            | "AXTextField"
            | "AXStaticText"
            | "AXButton"
            | "AXCheckBox"
            | "AXRadioButton"
            | "AXPopUpButton"
            | "AXComboBox"
            | "AXSlider"
            | "AXTable"
            | "AXOutline"
            | "AXRow"
            | "AXColumn"
            | "AXCell"
            | "AXImage"
            | "AXToolbar"
            | "AXTabGroup"
            | "AXSplitter"
            | "AXMenuButton"
            | "AXDisclosureTriangle"
            | "AXProgressIndicator"
            | "AXValueIndicator"
    )
}
/// Explicit atomic roles may omit children only with AttributeUnsupported. Structural and
/// composite controls (including web areas and combo boxes) require a real child array.
fn leaf_role(role: &str) -> bool {
    matches!(
        role,
        "AXTextArea"
            | "AXTextField"
            | "AXStaticText"
            | "AXButton"
            | "AXCheckBox"
            | "AXRadioButton"
            | "AXSlider"
            | "AXImage"
            | "AXProgressIndicator"
            | "AXValueIndicator"
    )
}
use crate::screen::mac::{hand_policy_ax as ax, pipeline::Target, privacy, target::Rect};
fn bounds(window: &ax::Owned, deadline: Instant) -> Option<Rect> {
    let pos = ax::pair(ax::attr(window.0, "AXPosition", deadline)?.0, 1)?;
    let size = ax::pair(ax::attr(window.0, "AXSize", deadline)?.0, 2)?;
    Rect::new(pos.a, pos.b, size.a, size.b)
}
fn select_window(app: &ax::Owned, target: &Target, deadline: Instant) -> Option<ax::Owned> {
    let windows = ax::array(ax::attr(app.0, "AXWindows", deadline)?.0, 128)?;
    let mut matched = None;
    for window in windows {
        if !ax::element(window.0, target.process.pid) {
            return None;
        }
        // Only positively minimized siblings may be skipped; missing or malformed state
        // cannot hide a possible match to the visible CG target.
        if ax::boolean(ax::attr(window.0, "AXMinimized", deadline)?.0)? {
            continue;
        }
        if bounds(&window, deadline)? == target.quartz_points {
            if matched.is_some() {
                return None;
            }
            matched = Some(window);
        }
    }
    matched
}
fn strict_metadata(role: &str, subrole: Option<&str>, dom: bool) -> bool {
    !dom && native_node(role, subrole)
}
/// Only called on the native main queue, with a separately verified producer/browser mode.
pub(super) fn current(target: &Target, deadline: Instant) -> bool {
    checked(target, deadline, Mode::Existing).unwrap_or(false)
}
pub(crate) fn native_current(target: &Target, deadline: Instant) -> bool {
    checked(target, deadline, Mode::StrictNative).unwrap_or(false)
}
fn checked(target: &Target, deadline: Instant, mode: Mode) -> Option<bool> {
    if objc2::MainThreadMarker::new().is_none()
        || Instant::now() >= deadline
        || !privacy::accessibility_trusted()
        || privacy::process_identity(target.process.pid).as_ref() != Some(&target.process)
    {
        return None;
    }
    let app = ax::application(target.process.pid)?;
    if !ax::element(app.0, target.process.pid) {
        return None;
    }
    let root = select_window(&app, target, deadline)?;
    let mut nodes = vec![root];
    let ordinary = scan_mode(deadline, mode, |id| {
        let element = nodes.get(id)?;
        if !ax::element(element.0, target.process.pid) {
            return None;
        }
        let role = ax::string(ax::attr(element.0, "AXRole", deadline)?.0)?;
        let subrole = match ax::optional_attr(element.0, "AXSubrole", deadline)? {
            Some(v) => Some(ax::string(v.0)?),
            None => None,
        };
        if matches!(mode, Mode::StrictNative) && id != 0 {
            let dom = ax::optional_attr(element.0, "AXDOMIdentifier", deadline)?.is_some()
                || ax::optional_attr(element.0, "AXDOMClassList", deadline)?.is_some();
            if !strict_metadata(&role, subrole.as_deref(), dom) {
                return None;
            }
        }
        if role == "AXSecureTextField" || subrole.as_deref() == Some("AXSecureTextField") {
            return Some(Node {
                role,
                subrole,
                children: vec![],
                belongs: true,
                modal: None,
            });
        }
        let belongs = if id == 0 {
            true
        } else {
            ax::equal(&ax::attr(element.0, "AXWindow", deadline)?, &nodes[0])
        };
        if !belongs {
            return None;
        }
        let modal = if id == 0 {
            Some(ax::boolean(ax::attr(element.0, "AXModal", deadline)?.0)?)
        } else {
            None
        };
        let children = match ax::optional_attr(element.0, "AXChildren", deadline)? {
            Some(v) => ax::array(v.0, MAX_NODES)?,
            None if leaf_role(&role) => vec![],
            None => return None,
        };
        let mut ids = Vec::new();
        for child in children {
            if Instant::now() >= deadline || !ax::element(child.0, target.process.pid) {
                return None;
            }
            if let Some(old) = nodes.iter().position(|old| ax::equal(old, &child)) {
                ids.push(old);
            } else {
                if nodes.len() >= MAX_NODES {
                    return None;
                }
                ids.push(nodes.len());
                nodes.push(child);
            }
        }
        Some(Node {
            role,
            subrole,
            children: ids,
            belongs,
            modal,
        })
    });
    if !ordinary {
        return Some(false);
    }
    let fresh = select_window(&app, target, deadline)?;
    Some(
        ax::equal(&fresh, &nodes[0])
            && bounds(&fresh, deadline)? == target.quartz_points
            && !ax::boolean(ax::attr(fresh.0, "AXModal", deadline)?.0)?
            && !ax::boolean(ax::attr(fresh.0, "AXMinimized", deadline)?.0)?
            && ax::string(ax::attr(fresh.0, "AXRole", deadline)?.0)? == "AXWindow"
            && ax::string(ax::attr(fresh.0, "AXSubrole", deadline)?.0)? == "AXStandardWindow"
            && privacy::process_identity(target.process.pid).as_ref() == Some(&target.process)
            && privacy::accessibility_trusted()
            && Instant::now() < deadline,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    fn node(role: &str, children: &[usize]) -> Node {
        Node {
            role: role.into(),
            subrole: None,
            children: children.to_vec(),
            belongs: true,
            modal: Some(false),
        }
    }
    fn standard_window(children: &[usize]) -> Node {
        Node {
            subrole: Some("AXStandardWindow".into()),
            ..node("AXWindow", children)
        }
    }
    fn browser_tree(id: usize, secure_role: Option<&str>) -> Node {
        match id {
            0 => standard_window(&[1]),
            1 => node("AXWebArea", &[2, 6]),
            2 => Node {
                subrole: Some("AXLandmarkMain".into()),
                ..node("AXGroup", &[3, 4])
            },
            3 => node("AXHeading", &[5]),
            4 => node("AXLink", &[7]),
            5 => node("AXStaticText", &[]),
            6 => node("AXScrollBar", &[8]),
            7 => node(secure_role.unwrap_or("AXStaticText"), &[]),
            _ => node("AXValueIndicator", &[]),
        }
    }
    #[test]
    fn dom_markers_cannot_hide_behind_an_ordinary_native_role() {
        assert!(strict_metadata("AXTextArea", None, false));
        assert!(!strict_metadata("AXTextArea", None, true));
        assert!(!strict_metadata("AXWebArea", None, false));
    }
    #[test]
    fn strict_native_does_not_inherit_web_or_document_group_allowances() {
        let future = || Instant::now() + Duration::from_secs(1);
        assert!(scan(future(), |id| Some(browser_tree(id, None))));
        assert!(!scan_mode(future(), Mode::StrictNative, |id| Some(
            browser_tree(id, None)
        )));
        for subrole in [
            "AXDocument",
            "AXDocumentArticle",
            "AXLandmarkMain",
            "AXWebApplication",
            "AXCodeStyleGroup",
            "AXApplicationGroup",
        ] {
            let fixture = |id| {
                Some(match id {
                    0 => standard_window(&[1]),
                    1 => Node {
                        subrole: Some(subrole.into()),
                        ..node("AXGroup", &[2])
                    },
                    _ => node("AXTextArea", &[]),
                })
            };
            assert!(scan(future(), fixture), "{subrole}");
            assert!(
                !scan_mode(future(), Mode::StrictNative, fixture),
                "{subrole}"
            );
        }
        assert!(scan_mode(future(), Mode::StrictNative, |id| Some(
            match id {
                0 => standard_window(&[1]),
                1 => node("AXGroup", &[2]),
                _ => node("AXTextArea", &[]),
            }
        )));
    }
    #[test]
    fn strict_native_refuses_unknown_secure_missing_and_cyclic_metadata() {
        let future = || Instant::now() + Duration::from_secs(1);
        for bad in ["AXSecureTextField", "AXUnknown", "AXSheet", "AXWebArea"] {
            assert!(!scan_mode(future(), Mode::StrictNative, |id| Some(
                if id == 0 {
                    standard_window(&[1, 2])
                } else if id == 1 {
                    node("AXTextArea", &[])
                } else {
                    node(bad, &[3])
                }
            )));
        }
        assert!(!scan_mode(future(), Mode::StrictNative, |id| if id == 0 {
            Some(standard_window(&[1]))
        } else {
            None
        }));
        assert!(!scan_mode(future(), Mode::StrictNative, |id| Some(
            if id == 0 {
                standard_window(&[1])
            } else {
                node("AXGroup", &[1])
            }
        )));
    }
    #[test]
    fn browser_landmarks_headings_links_and_scrollbars_are_fully_scanned() {
        let future = || Instant::now() + Duration::from_secs(1);
        assert!(scan(future(), |id| Some(browser_tree(id, None))));
        assert!(!scan(future(), |id| Some(browser_tree(
            id,
            Some("AXSecureTextField")
        ))));
        assert!(!scan(future(), |id| {
            if id == 7 {
                None
            } else {
                Some(browser_tree(id, None))
            }
        }));
        for role in [
            "AXLink",
            "AXHeading",
            "AXGroup",
            "AXList",
            "AXBrowser",
            "AXScrollBar",
        ] {
            assert!(
                !leaf_role(role),
                "{role} must never omit a potentially secure subtree"
            );
        }
    }
    #[test]
    fn standard_finder_column_and_list_hierarchy_includes_scrollbars() {
        assert!(scan(Instant::now() + Duration::from_secs(1), |id| Some(
            match id {
                0 => standard_window(&[1]),
                1 => node("AXBrowser", &[2]),
                2 => node("AXScrollArea", &[3, 4]),
                3 => node("AXScrollBar", &[7]),
                4 => node("AXList", &[5]),
                5 => node("AXCell", &[6]),
                6 => node("AXStaticText", &[]),
                _ => node("AXValueIndicator", &[]),
            }
        )));
    }
    #[test]
    fn semantic_group_subroles_never_authorize_other_roles_or_unknown_subroles() {
        for subrole in [
            "AXApplicationGroup",
            "AXLandmarkMain",
            "AXLandmarkNavigation",
            "AXLandmarkBanner",
            "AXLandmarkComplementary",
            "AXLandmarkContentInfo",
            "AXLandmarkRegion",
            "AXLandmarkSearch",
            "AXLandmarkForm",
            "AXDocumentArticle",
            "AXDocument",
        ] {
            assert!(ordinary_subrole("AXGroup", Some(subrole)), "{subrole}");
            for wrong in [
                "AXTextField",
                "AXLink",
                "AXHeading",
                "AXImage",
                "AXScrollBar",
            ] {
                assert!(!ordinary_subrole(wrong, Some(subrole)), "{wrong}/{subrole}");
            }
        }
        for subrole in [
            "AXSecureTextField",
            "AXApplicationAlert",
            "AXApplicationDialog",
            "AXUnknown",
            "AXLandmarkMain.fake",
        ] {
            assert!(!ordinary_subrole("AXGroup", Some(subrole)));
        }
    }
    #[test]
    fn independently_checks_each_window_and_every_descendant() {
        assert!(scan(Instant::now() + Duration::from_secs(1), |id| Some(
            match id {
                0 => Node {
                    subrole: Some("AXStandardWindow".into()),
                    ..node("AXWindow", &[1, 2])
                },
                1 => node("AXTextArea", &[]),
                _ => node("AXButton", &[]),
            }
        )));
        for bad in ["AXSecureTextField", "AXUnknown", "custom"] {
            assert!(!scan(Instant::now() + Duration::from_secs(1), |id| Some(
                match id {
                    0 => Node {
                        subrole: Some("AXStandardWindow".into()),
                        ..node("AXWindow", &[1, 2])
                    },
                    1 => node("AXTextArea", &[]),
                    _ => node(bad, &[]),
                }
            )));
        }
    }
    #[test]
    fn rejects_incompatible_subroles_even_when_each_constant_is_known() {
        for (role, subrole) in [
            ("AXTextField", "AXCloseButton"),
            ("AXTextArea", "AXTableRow"),
            ("AXRow", "AXSearchField"),
        ] {
            assert!(!scan(Instant::now() + Duration::from_secs(1), |id| Some(
                if id == 0 {
                    Node {
                        subrole: Some("AXStandardWindow".into()),
                        ..node("AXWindow", &[1, 2])
                    }
                } else if id == 1 {
                    node("AXTextArea", &[])
                } else {
                    Node {
                        subrole: Some(subrole.into()),
                        ..node(role, &[])
                    }
                }
            )));
        }
    }

    #[test]
    fn modal_missing_or_opaque_content_never_establishes_window_privacy() {
        for modal in [None, Some(true)] {
            assert!(!scan(Instant::now() + Duration::from_secs(1), |id| Some(
                if id == 0 {
                    Node {
                        modal,
                        subrole: Some("AXStandardWindow".into()),
                        ..node("AXWindow", &[1])
                    }
                } else {
                    node("AXTextArea", &[])
                }
            )));
        }
        assert!(!scan(Instant::now() + Duration::from_secs(1), |_| Some(
            Node {
                subrole: Some("AXStandardWindow".into()),
                ..node("AXWindow", &[])
            }
        )));
        for empty in ["AXWebArea", "AXScrollArea"] {
            assert!(!scan(Instant::now() + Duration::from_secs(1), |id| Some(
                if id == 0 {
                    Node {
                        subrole: Some("AXStandardWindow".into()),
                        ..node("AXWindow", &[1, 2])
                    }
                } else if id == 1 {
                    node("AXTextArea", &[])
                } else {
                    node(empty, &[])
                }
            )));
        }
    }
    #[test]
    fn secure_subrole_and_changed_window_refuse_even_with_ordinary_siblings() {
        for variant in 0..2 {
            assert!(!scan(Instant::now() + Duration::from_secs(1), |id| Some(
                match id {
                    0 => Node {
                        subrole: Some("AXStandardWindow".into()),
                        ..node("AXWindow", &[1, 2])
                    },
                    1 => node("AXTextArea", &[]),
                    _ => Node {
                        belongs: variant == 0,
                        subrole: (variant == 0).then(|| "AXSecureTextField".into()),
                        ..node("AXTextField", &[])
                    },
                }
            )));
        }
    }
    #[test]
    fn deadline_expiring_during_a_read_stops_remaining_metadata() {
        let deadline = Instant::now() + Duration::from_millis(10);
        let mut reads = 0;
        assert!(!scan(deadline, |_| {
            reads += 1;
            std::thread::sleep(Duration::from_millis(20));
            Some(Node {
                subrole: Some("AXStandardWindow".into()),
                ..node("AXWindow", &[1])
            })
        }));
        assert!(reads <= 1);
    }

    #[test]
    fn refuses_unreadable_wrong_window_cycles_depth_and_timeout() {
        let future = || Instant::now() + Duration::from_secs(1);
        assert!(!scan(future(), |_| None));
        assert!(!scan(future(), |_| Node {
            belongs: false,
            ..node("AXWindow", &[])
        }
        .into()));
        assert!(!scan(future(), |_| Node {
            subrole: Some("AXStandardWindow".into()),
            ..node("AXWindow", &[0])
        }
        .into()));
        assert!(!scan(future(), |id| Some(if id == 0 {
            Node {
                subrole: Some("AXStandardWindow".into()),
                ..node("AXWindow", &[1])
            }
        } else {
            node("AXGroup", &[id + 1])
        })));
        assert!(!scan(
            Instant::now() - Duration::from_millis(1),
            |_| panic!("expired scan read metadata")
        ));
    }
    #[test]
    fn refuses_secure_subroles_dialogs_and_oversized_trees() {
        for subrole in ["AXDialog", "AXSecureTextField", "custom"] {
            assert!(!scan(Instant::now() + Duration::from_secs(1), |_| Some(
                Node {
                    subrole: Some(subrole.into()),
                    ..node("AXWindow", &[])
                }
            )));
        }
        assert!(!scan(Instant::now() + Duration::from_secs(1), |id| Some(
            if id == 0 {
                Node {
                    subrole: Some("AXStandardWindow".into()),
                    ..node("AXWindow", &(1..=MAX_NODES).collect::<Vec<_>>())
                }
            } else {
                node("AXStaticText", &[])
            }
        )));
    }
}
