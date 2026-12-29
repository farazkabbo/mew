//! Finder-only rule renames. Names stay on this device; the shared planner supplies preview
//! names, and the shared atomic executor journals every completed move for one-step undo.
use super::{home, log_path, native};
use crate::screen::cursor::{
    rename,
    rename_rule::{self, RenameRule},
};
use serde::Deserialize;
use std::{
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::AppHandle;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Item {
    path: PathBuf,
    selected: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Items {
    items: Vec<Item>,
}
#[derive(Clone)]
struct Identity {
    device: u64,
    inode: u64,
}
impl Identity {
    fn at(path: &Path) -> Option<Self> {
        let m = std::fs::symlink_metadata(path).ok()?;
        (m.is_file() || m.is_dir()).then_some(())?;
        (!m.file_type().is_symlink()).then_some(Self {
            device: m.dev(),
            inode: m.ino(),
        })
    }
    fn matches(&self, path: &Path) -> bool {
        path.canonicalize().is_ok_and(|canonical| canonical == path)
            && Self::at(path)
                .is_some_and(|now| now.device == self.device && now.inode == self.inode)
    }
}
struct VerifiedPlan {
    moves: Vec<(PathBuf, PathBuf)>,
    identities: Vec<Identity>,
}
impl VerifiedPlan {
    /// Both in-flight and completed moves remain tied to their original inode. A replacement
    /// at an old name is never renamed just because a confirmation used that name earlier.
    fn current(&self) -> bool {
        self.moves
            .iter()
            .zip(&self.identities)
            .all(|((from, to), identity)| match Identity::at(from) {
                Some(now) => {
                    now.device == identity.device
                        && now.inode == identity.inode
                        && (identity.matches(from) || identity.matches(to))
                }
                None => identity.matches(to),
            })
    }
}
fn allowed_source(home: &Path, path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute()
        || path
            .to_str()
            .is_none_or(|s| s.len() > 4096 || s.chars().any(char::is_control))
    {
        return Err("A selected item has an unsupported name.".into());
    }
    Identity::at(path)
        .ok_or("Only ordinary files and folders can be renamed; aliases and links are refused.")?;
    let canonical = path.canonicalize().map_err(|_| "A selected item moved.")?;
    let relative = canonical
        .strip_prefix(home)
        .map_err(|_| "Keep the selected items in your own folders.")?;
    let components: Vec<_> = relative.components().collect();
    if components.is_empty()
        || components.iter().enumerate().any(|(i, c)| {
            let Component::Normal(part) = c else {
                return true;
            };
            let name = part.to_string_lossy();
            name.starts_with('.')
                || i == 0 && name == "Library"
                || Path::new(part)
                    .extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|e| {
                        [
                            "app",
                            "bundle",
                            "framework",
                            "photoslibrary",
                            "plugin",
                            "appex",
                        ]
                        .contains(&e.to_ascii_lowercase().as_str())
                    })
        })
    {
        return Err(
            "Private system folders and application packages can't be renamed here.".into(),
        );
    }
    Ok(canonical)
}
fn prepare(
    bytes: &[u8],
    home: &Path,
    rule: &RenameRule,
    which: Option<&str>,
) -> Result<VerifiedPlan, String> {
    let listed: Items =
        serde_json::from_slice(bytes).map_err(|_| "Couldn't read Finder's items.")?;
    if listed.items.len() > rename::MAX_FILES {
        return Err("Select at most 500 items.".into());
    }
    let mut all = Vec::new();
    let mut selected = Vec::new();
    let raw_paths = listed
        .items
        .iter()
        .map(|item| item.path.clone())
        .collect::<Vec<_>>();
    if let Some(named) = which.and_then(|name| rename_rule::named_item(&raw_paths, name)) {
        allowed_source(home, named)?;
    }
    for item in listed.items {
        let path = match allowed_source(home, &item.path) {
            Ok(path) => path,
            Err(error) if item.selected => return Err(error),
            Err(_) => continue,
        };
        if item.selected && !selected.contains(&path) {
            selected.push(path.clone());
        }
        if !all.contains(&path) {
            all.push(path);
        }
    }
    if let Some(named) = which.and_then(|name| rename_rule::named_item(&all, name)) {
        selected = vec![named.clone()];
    }
    if selected.is_empty() {
        return Err("Select the files or folders to rename in Finder or on the desktop, then ask again. A named item must identify just one item.".into());
    }
    if selected.iter().any(|parent| {
        selected
            .iter()
            .any(|other| other != parent && other.starts_with(parent))
    }) {
        return Err("Select a folder or the items inside it, rather than both together.".into());
    }
    let moves = rename_rule::plan(&selected, rule, |p| std::fs::symlink_metadata(p).is_ok())?;
    let identities = moves
        .iter()
        .map(|(from, _)| Identity::at(from).ok_or("A selected item moved.".to_owned()))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(VerifiedPlan { moves, identities })
}
pub(super) fn run(
    app: &AppHandle,
    rule: &RenameRule,
    which: Option<&str>,
    current: &dyn Fn() -> bool,
) -> Result<String, String> {
    let bytes = native(
        &[
            "items".into(),
            if which.is_some() { "named" } else { "selected" }.into(),
        ],
        current,
        Duration::from_secs(15),
    )?;
    let plan = prepare(&bytes, &home()?, rule, which)?;
    if !current() || !plan.current() {
        return Err("The selected items changed.".into());
    }
    let preview = rename::preview(&plan.moves, rename::MAX_FILES);
    let reply = native(
        &[
            "confirm".into(),
            format!(
                "Rename {} item(s)?\n\n{preview}\n\nUndo rename restores the original names.",
                plan.moves.len()
            ),
        ],
        current,
        Duration::from_secs(120),
    )?;
    if serde_json::from_slice::<serde_json::Value>(&reply)
        .ok()
        .and_then(|v| v.get("confirmed").and_then(|v| v.as_bool()))
        != Some(true)
    {
        return Err(String::new());
    }
    let log = log_path(app)?;
    if rename::read_log(&log).is_some_and(|l| l.entries.iter().any(|entry| entry.done)) {
        return Err("Undo the previous rename before starting another.".into());
    }
    std::fs::create_dir_all(log.parent().ok_or("Invalid undo log folder.")?)
        .map_err(|_| "Couldn't keep an undo note; no names were changed.")?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let valid = || current() && plan.current();
    if !valid() {
        return Err("The selected items changed or the rename was cancelled.".into());
    }
    let count = rename::apply_cancellable(&plan.moves, &log, now, &valid).map_err(|_| {
        "Couldn't complete the rename. Use Undo rename to restore completed changes."
    })?;
    if count == 0 {
        return Err("Those items couldn't be renamed; their names may now be taken.".into());
    }
    Ok(format!(
        "Renamed {count} of {} item(s). Say ‘undo the rename’ to restore their names.",
        plan.moves.len()
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> PathBuf {
        let p = std::env::temp_dir().join(format!("neb-rule-rename-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&p).unwrap();
        p.canonicalize().unwrap()
    }
    fn rule() -> RenameRule {
        rename_rule::parse(&serde_json::json!({ "prefix": "2026 " })).unwrap()
    }
    fn body(items: &[(&Path, bool)]) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({"items":items.iter().map(|(p, selected)| serde_json::json!({"path":p,"selected":selected})).collect::<Vec<_>>()})).unwrap()
    }
    #[test]
    fn case_only_rule_keeps_the_same_bound_item_and_undo_restores_it() {
        let root = fixture();
        let source = root.join("notes.txt");
        std::fs::write(&source, b"fixture").unwrap();
        let upper = rename_rule::parse(&serde_json::json!({"case":"upper"})).unwrap();
        let plan = prepare(&body(&[(&source, true)]), &root, &upper, None).unwrap();
        let log = root.join("undo.json");
        assert_eq!(
            rename::apply_cancellable(&plan.moves, &log, 1, &|| plan.current()).unwrap(),
            1
        );
        assert!(plan.current());
        assert!(root.join("NOTES.txt").exists());
        assert_eq!(rename::undo(&log).unwrap(), 1);
        assert!(std::fs::read_dir(&root)
            .unwrap()
            .any(|item| item.unwrap().file_name() == "notes.txt"));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn unselected_packages_do_not_block_an_ordinary_named_item_but_cannot_be_targets() {
        let root = fixture();
        let file = root.join("notes.pdf");
        let package = root.join("App.app");
        std::fs::write(&file, b"fixture").unwrap();
        std::fs::create_dir(&package).unwrap();
        let payload = body(&[(&file, false), (&package, false)]);
        assert!(prepare(&payload, &root, &rule(), Some("notes")).is_ok());
        assert!(prepare(&payload, &root, &rule(), Some("App.app")).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn selected_and_spoken_named_files_share_the_rule_planner_and_keep_extensions() {
        let root = fixture();
        let a = root.join("notes.pdf");
        let b = root.join("essay.txt");
        std::fs::write(&a, b"fixture").unwrap();
        std::fs::write(&b, b"fixture").unwrap();
        let payload = body(&[(&a, true), (&b, false)]);
        let selected = prepare(&payload, &root, &rule(), None).unwrap();
        assert_eq!(selected.moves[0], (a.clone(), root.join("2026 notes.pdf")));
        let named = prepare(&payload, &root, &rule(), Some("essay")).unwrap();
        assert_eq!(named.moves[0], (b.clone(), root.join("2026 essay.txt")));
        assert!(named.current());
        // Replacing a confirmed source must invalidate even when its name is identical.
        std::fs::rename(&b, root.join("other.txt")).unwrap();
        std::fs::write(&b, b"replacement").unwrap();
        assert!(!named.current());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn scope_refuses_symlinks_private_folders_and_application_packages() {
        let root = fixture();
        let outside = fixture();
        let file = outside.join("outside.txt");
        std::fs::write(&file, b"x").unwrap();
        let link = root.join("alias.txt");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        for path in [&file, &link, &root] {
            assert!(allowed_source(&root, path).is_err());
        }
        for directory in ["Library", ".private", "App.app"] {
            let dir = root.join(directory);
            std::fs::create_dir(&dir).unwrap();
            let p = dir.join("data.txt");
            std::fs::write(&p, b"x").unwrap();
            assert!(allowed_source(&root, &p).is_err());
        }
        std::fs::remove_dir_all(root).unwrap();
        std::fs::remove_dir_all(outside).unwrap();
    }
    #[test]
    fn confirmed_rename_remains_bound_during_partial_progress_and_is_undoable() {
        let root = fixture();
        let a = root.join("a.txt");
        let b = root.join("b.txt");
        std::fs::write(&a, b"a").unwrap();
        std::fs::write(&b, b"b").unwrap();
        let p = prepare(&body(&[(&a, true), (&b, true)]), &root, &rule(), None).unwrap();
        let log = root.join("undo.json");
        assert_eq!(
            rename::apply_cancellable(&p.moves, &log, 1, &|| p.current()).unwrap(),
            2
        );
        assert!(p.current());
        assert_eq!(rename::undo(&log).unwrap(), 2);
        assert!(a.exists() && b.exists());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn overlapping_folder_and_child_are_refused_before_confirmation() {
        let root = fixture();
        let folder = root.join("folder");
        std::fs::create_dir(&folder).unwrap();
        let child = folder.join("child.txt");
        std::fs::write(&child, b"x").unwrap();
        assert!(prepare(
            &body(&[(&folder, true), (&child, true)]),
            &root,
            &rule(),
            None
        )
        .is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
