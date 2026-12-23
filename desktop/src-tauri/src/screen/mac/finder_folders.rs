//! Finder double-click proof. Only owned ordinary folders, never arbitrary file execution.
use std::{
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};
#[derive(PartialEq, Eq)]
pub(super) struct Proof {
    path: PathBuf,
    device: u64,
    inode: u64,
}
fn ordinary_path(path: &Path, home: &Path) -> bool {
    path.is_absolute()
        && home.is_absolute()
        && path.starts_with(home)
        && !path.components().any(|part| {
            let std::path::Component::Normal(name) = part else {
                return !matches!(part, std::path::Component::RootDir);
            };
            let name = name.to_string_lossy().to_ascii_lowercase();
            [
                ".app",
                ".bundle",
                ".workflow",
                ".scptd",
                ".prefpane",
                ".plugin",
                ".kext",
                ".qlgenerator",
                ".saver",
                ".framework",
                ".xpc",
                ".appex",
            ]
            .iter()
            .any(|extension| name.ends_with(extension))
        })
}
impl Proof {
    pub(super) fn names(&self, path: &Path) -> bool {
        self.path == path
    }
    pub(super) fn read(
        path: &Path,
        home: &Path,
        uid: u32,
        package: impl FnOnce(&Path) -> bool,
    ) -> Option<Self> {
        if !ordinary_path(path, home) {
            return None;
        }
        let before = fs::symlink_metadata(path).ok()?;
        if !before.is_dir()
            || before.file_type().is_symlink()
            || before.uid() != uid
            || path.canonicalize().ok()?.as_path() != path
            || package(path)
        {
            return None;
        }
        if path.canonicalize().ok()?.as_path() != path {
            return None;
        }
        let after = fs::symlink_metadata(path).ok()?;
        if !after.is_dir()
            || after.file_type().is_symlink()
            || before.dev() != after.dev()
            || before.ino() != after.ino()
            || before.uid() != after.uid()
        {
            return None;
        }
        Some(Self {
            path: path.to_owned(),
            device: before.dev(),
            inode: before.ino(),
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packages_and_escapes_are_refused_even_when_they_are_directories() {
        let home = Path::new("/Users/synthetic");
        assert!(ordinary_path(&home.join("Documents/notes"), home));
        for path in [
            "/Users/other/folder",
            "/Users/synthetic/../other",
            "/Users/synthetic/Test.app",
            "/Users/synthetic/Test.app/Contents",
            "/Users/synthetic/Automation.workflow",
            "relative",
        ] {
            assert!(!ordinary_path(Path::new(path), home));
        }
    }
    #[test]
    fn actual_proof_refuses_files_symlinks_changed_directories_and_package_metadata() {
        use std::os::unix::fs::symlink;
        let root = std::env::temp_dir().join(format!(
            "neb-folder-proof-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let home = root.canonicalize().unwrap();
        let folder = home.join("notes");
        fs::create_dir(&folder).unwrap();
        let uid = fs::metadata(&home).unwrap().uid();
        let original = Proof::read(&folder, &home, uid, |_| false).unwrap();
        assert!(Proof::read(&folder, &home, uid, |_| true).is_none());
        assert!(Proof::read(&folder, &home, uid.wrapping_add(1), |_| false).is_none());
        let file = home.join("script");
        fs::write(&file, b"synthetic").unwrap();
        assert!(Proof::read(&file, &home, uid, |_| false).is_none());
        let link = home.join("link");
        symlink(&folder, &link).unwrap();
        assert!(Proof::read(&link, &home, uid, |_| false).is_none());
        fs::rename(&folder, home.join("old")).unwrap();
        fs::create_dir(&folder).unwrap();
        assert!(original != Proof::read(&folder, &home, uid, |_| false).unwrap());
        assert!(Proof::read(&folder, &home, uid, |path| {
            fs::rename(path, home.join("moved")).unwrap();
            fs::create_dir(path).unwrap();
            false
        })
        .is_none());
        fs::remove_dir_all(home).unwrap();
    }
}
