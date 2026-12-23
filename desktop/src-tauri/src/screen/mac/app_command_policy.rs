//! Fixed producer menu contracts; no model-supplied paths, keys or generic app fallback.
//!
//! Public producer contracts inspected 2026-12-17:
//! - VS Code: src/vs/editor/contrib/find/browser/findController.ts and
//!   src/vs/workbench/contrib/files/browser/fileActions.contribution.ts in microsoft/vscode.
//! - VSCodium: VSCodium/vscodium README.md and prepare_vscode.sh build the VS Code source.
//! - TextEdit: support.apple.com/guide/textedit/txtee6663a0e/mac and txtef6cfde1a/mac.
//! - CotEditor: CotEditor/Storyboards/Base.lproj/Main.storyboard in coteditor/CotEditor.
//! - TextMate: Applications/TextMate/src/AppController.mm in textmate/textmate.
//! - BBEdit: the producer's BBEdit 16.0 User Manual, pp. 55 and 101, File > Save.
//!
//! These are English menu contracts, not authorization. The native caller must also prove
//! the signed process/grant, exact original writable source/window/document and current
//! runtime consent. Missing, localized or changed menus refuse. Internal command names and
//! Interface Builder object IDs are not AXIdentifiers and must not be invented as such.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Find,
    Save,
    NewDocument,
    NewTab,
    ContextMenu,
}

#[derive(Clone, Copy)]
enum Producer {
    Code,
    TextEdit,
    CotEditor,
    TextMate,
    BBEdit,
    Cursor,
}

fn producer(bundle: &str) -> Option<Producer> {
    match bundle {
        "com.microsoft.VSCode"
        | "com.microsoft.VSCodeInsiders"
        | "com.vscodium"
        | "com.vscodium.VSCodiumInsiders" => Some(Producer::Code),
        "com.apple.TextEdit" => Some(Producer::TextEdit),
        "com.coteditor.CotEditor" => Some(Producer::CotEditor),
        "com.macromates.TextMate" => Some(Producer::TextMate),
        "com.barebones.bbedit" => Some(Producer::BBEdit),
        // Existing positive source-editor identity only. Public fork compatibility is
        // insufficient proof of this closed-source producer's native menu routes.
        "com.todesktop.230313mzl4w4u92" => Some(Producer::Cursor),
        _ => None,
    }
}

/// Catalogue eligibility only; this cannot mint a command permit or a capture grant.
pub(crate) fn supports(bundle: &str, command: Command) -> bool {
    producer(bundle).is_some()
        && (command == Command::ContextMenu || !command.paths(bundle).is_empty())
}

impl Command {
    pub(crate) fn paths(self, bundle: &str) -> &'static [&'static [&'static str]] {
        match (producer(bundle), self) {
            (Some(Producer::Code), Self::Find) => &[&["Edit", "Find"]],
            (Some(Producer::Code), Self::Save) => &[&["File", "Save"]],
            (Some(Producer::Code), Self::NewDocument | Self::NewTab) => {
                &[&["File", "New Text File"]]
            }
            (Some(Producer::TextEdit), Self::Find) => &[&["Edit", "Find", "Find"]],
            (Some(Producer::TextEdit), Self::Save) => &[&["File", "Save"]],
            (Some(Producer::TextEdit), Self::NewDocument) => &[&["File", "New"]],
            (Some(Producer::CotEditor), Self::Find) => &[&["Find", "Find…"]],
            (Some(Producer::CotEditor), Self::Save) => &[&["File", "Save"]],
            (Some(Producer::CotEditor), Self::NewDocument) => &[&["File", "New"]],
            (Some(Producer::CotEditor), Self::NewTab) => &[&["File", "New Tab"]],
            (Some(Producer::TextMate), Self::Find) => &[&["Edit", "Find", "Find and Replace…"]],
            (Some(Producer::TextMate), Self::Save) => &[&["File", "Save"]],
            (Some(Producer::TextMate), Self::NewDocument) => &[&["File", "New"]],
            (Some(Producer::TextMate), Self::NewTab) => &[&["File", "New Tab"]],
            (Some(Producer::BBEdit), Self::Save) => &[&["File", "Save"]],
            _ => &[],
        }
    }
    /// Permission comes from the student's local imperative, never a screenshot/model action.
    pub(crate) fn explicitly_requested(self, goal: &str, do_mode: bool) -> bool {
        if !do_mode || goal.len() > 2000 {
            return false;
        }
        let text = goal.to_ascii_lowercase();
        if ["don't", "do not", "never", "without"]
            .iter()
            .any(|v| text.contains(v))
        {
            return false;
        }
        text.split(" then ")
            .flat_map(|part| part.split(" and "))
            .any(|part| {
                let mut part = part.trim();
                for prefix in [
                    "hey neb, ",
                    "neb, ",
                    "neb ",
                    "mew, ",
                    "please ",
                    "can you ",
                    "could you ",
                ] {
                    part = part.strip_prefix(prefix).unwrap_or(part);
                }
                match self {
                    Self::Save => part == "save" || part.starts_with("save "),
                    Self::Find => {
                        part.starts_with("find ")
                            || part.starts_with("search for ")
                            || part == "open find"
                    }
                    Self::NewDocument => [
                        "new document",
                        "new file",
                        "create a new document",
                        "create a new file",
                        "open a new document",
                        "open a new file",
                    ]
                    .iter()
                    .any(|v| part == *v || part.starts_with(&format!("{v} "))),
                    Self::NewTab => ["new tab", "open a new tab", "create a new tab"]
                        .iter()
                        .any(|v| part == *v || part.starts_with(&format!("{v} "))),
                    Self::ContextMenu => {
                        part.starts_with("right click")
                            || part.starts_with("right-click")
                            || part == "open the context menu"
                            || part == "open context menu"
                    }
                }
            })
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Find => "Find",
            Self::Save => "Save",
            Self::NewDocument => "New Document",
            Self::NewTab => "New Tab",
            Self::ContextMenu => "Open Menu",
        }
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Item {
    pub role: String,
    pub title: String,
    pub enabled: bool,
}
/// Exact unique enabled menu matching is necessary, but never grants authority by itself.
pub(crate) fn choose(items: &[Item], title: &str, root: bool) -> Option<usize> {
    if items.is_empty() || items.len() > 128 {
        return None;
    }
    let mut found = items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.title == title);
    let (index, item) = found.next()?;
    (found.next().is_none()
        && item.enabled
        && item.role == if root { "AXMenuBarItem" } else { "AXMenuItem" })
    .then_some(index)
}
/// A proof may block; its deadline is checked after it completes, immediately before dispatch.
pub(crate) fn before_dispatch(deadline: std::time::Instant, current: impl Fn() -> bool) -> bool {
    current() && std::time::Instant::now() < deadline
}

#[cfg(test)]
mod tests {
    use super::*;
    fn item(role: &str, title: &str, enabled: bool) -> Item {
        Item {
            role: role.into(),
            title: title.into(),
            enabled,
        }
    }
    #[test]
    fn model_or_show_request_cannot_supply_local_execution_intent() {
        assert!(Command::Save.explicitly_requested("please save this file", true));
        assert!(Command::Save.explicitly_requested("write a paragraph and save", true));
        assert!(Command::Find.explicitly_requested("find photosynthesis", true));
        assert!(!Command::Save.explicitly_requested("where is Save?", true));
        assert!(!Command::Save.explicitly_requested("show me Save", false));
        assert!(!Command::Save.explicitly_requested("do not save", true));
        assert!(!Command::Save.explicitly_requested("save", false));
    }
    #[test]
    fn proof_finishing_after_deadline_never_authorizes_a_late_dispatch() {
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(1);
        assert!(!before_dispatch(deadline, || {
            std::thread::sleep(std::time::Duration::from_millis(3));
            true
        }));
        assert!(!before_dispatch(
            std::time::Instant::now() + std::time::Duration::from_secs(1),
            || false
        ));
        assert!(before_dispatch(
            std::time::Instant::now() + std::time::Duration::from_secs(1),
            || true
        ));
    }
    #[test]
    fn code_producers_use_only_the_published_source_commands() {
        for bundle in [
            "com.microsoft.VSCode",
            "com.microsoft.VSCodeInsiders",
            "com.vscodium",
            "com.vscodium.VSCodiumInsiders",
        ] {
            assert_eq!(Command::Find.paths(bundle), &[&["Edit", "Find"][..]]);
            assert_eq!(Command::Save.paths(bundle), &[&["File", "Save"][..]]);
            for command in [Command::NewDocument, Command::NewTab] {
                assert_eq!(command.paths(bundle), &[&["File", "New Text File"][..]]);
                assert!(!command.paths(bundle).contains(&&["File", "New File"][..]));
            }
            for command in [
                Command::Find,
                Command::Save,
                Command::NewDocument,
                Command::NewTab,
                Command::ContextMenu,
            ] {
                assert!(supports(bundle, command));
            }
        }
    }
    #[test]
    fn native_commands_do_not_borrow_another_producers_routes() {
        assert_eq!(
            Command::Find.paths("com.apple.TextEdit"),
            &[&["Edit", "Find", "Find"][..]]
        );
        assert_eq!(
            Command::Find.paths("com.coteditor.CotEditor"),
            &[&["Find", "Find…"][..]]
        );
        assert_eq!(
            Command::Find.paths("com.macromates.TextMate"),
            &[&["Edit", "Find", "Find and Replace…"][..]]
        );
        for bundle in [
            "com.apple.TextEdit",
            "com.coteditor.CotEditor",
            "com.macromates.TextMate",
        ] {
            assert_eq!(Command::Save.paths(bundle), &[&["File", "Save"][..]]);
            assert_eq!(Command::NewDocument.paths(bundle), &[&["File", "New"][..]]);
            assert!(supports(bundle, Command::Find));
            assert!(supports(bundle, Command::Save));
            assert!(supports(bundle, Command::NewDocument));
            assert!(supports(bundle, Command::ContextMenu));
        }
        for bundle in ["com.coteditor.CotEditor", "com.macromates.TextMate"] {
            assert_eq!(Command::NewTab.paths(bundle), &[&["File", "New Tab"][..]]);
            assert!(supports(bundle, Command::NewTab));
        }
        assert!(!supports("com.apple.TextEdit", Command::NewTab));
        assert_eq!(
            Command::Save.paths("com.barebones.bbedit"),
            &[&["File", "Save"][..]]
        );
        assert!(supports("com.barebones.bbedit", Command::Save));
        for command in [Command::Find, Command::NewDocument, Command::NewTab] {
            assert!(!supports("com.barebones.bbedit", command));
        }
    }
    #[test]
    fn unknown_bundles_and_unproved_variants_never_get_fallback_commands() {
        for bundle in [
            "",
            "com.example.Editor",
            "com.microsoft.VSCode.evil",
            "COM.MICROSOFT.VSCODE",
            "com.coteditor.CotEditor.beta",
            "com.apple.Pages",
            "org.libreoffice.script",
            "pro.writer.mac",
        ] {
            for command in [
                Command::Find,
                Command::Save,
                Command::NewDocument,
                Command::NewTab,
                Command::ContextMenu,
            ] {
                assert!(
                    !supports(bundle, command),
                    "unexpected command {command:?} for {bundle}"
                );
                assert!(command.paths(bundle).is_empty());
            }
        }
        for command in [
            Command::Find,
            Command::Save,
            Command::NewDocument,
            Command::NewTab,
        ] {
            assert!(!supports("com.todesktop.230313mzl4w4u92", command));
            assert!(command.paths("com.todesktop.230313mzl4w4u92").is_empty());
        }
        // Cursor retains only its already established source identity and live AXShowMenu proof.
        assert!(supports(
            "com.todesktop.230313mzl4w4u92",
            Command::ContextMenu
        ));
    }
    #[test]
    fn published_paths_never_include_executable_or_expanded_variants() {
        assert_eq!(Command::ContextMenu.title(), "Open Menu");
        for bundle in [
            "com.microsoft.VSCode",
            "com.microsoft.VSCodeInsiders",
            "com.vscodium",
            "com.vscodium.VSCodiumInsiders",
            "com.apple.TextEdit",
            "com.coteditor.CotEditor",
            "com.macromates.TextMate",
            "com.barebones.bbedit",
            "com.todesktop.230313mzl4w4u92",
        ] {
            assert!(Command::ContextMenu.paths(bundle).is_empty());
            for command in [
                Command::Find,
                Command::Save,
                Command::NewTab,
                Command::NewDocument,
            ] {
                assert_eq!(supports(bundle, command), !command.paths(bundle).is_empty());
                for path in command.paths(bundle) {
                    assert!(!path.is_empty());
                    for title in *path {
                        assert!(![
                            "Run",
                            "Command Palette",
                            "Save As…",
                            "Save As...",
                            "Terminal",
                            "New File",
                            "New Document",
                            "New File…",
                            "New File..."
                        ]
                        .contains(title));
                    }
                }
            }
        }
    }
    #[test]
    fn exact_unique_enabled_native_item_is_required() {
        assert_eq!(
            choose(&[item("AXMenuItem", "Save", true)], "Save", false),
            Some(0)
        );
        assert_eq!(
            choose(&[item("AXMenuBarItem", "File", true)], "File", true),
            Some(0)
        );
        for nodes in [
            vec![item("AXMenuItem", "Save", false)],
            vec![item("AXButton", "Save", true)],
            vec![item("AXMenuItem", "Save As…", true)],
            vec![item("AXMenuItem", "save", true)],
            vec![
                item("AXMenuItem", "Save", true),
                item("AXMenuItem", "Save", true),
            ],
        ] {
            assert_eq!(choose(&nodes, "Save", false), None);
        }
        assert_eq!(
            choose(&vec![item("AXMenuItem", "Save", true); 129], "Save", false),
            None
        );
    }
}
