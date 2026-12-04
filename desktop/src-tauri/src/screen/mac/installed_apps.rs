//! Bounded installed-bundle discovery for explicit Hand requests. Never loads executable code.
use objc2_foundation::{
    NSData, NSDictionary, NSPropertyListMutabilityOptions, NSPropertyListSerialization, NSString,
};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const MAX_ENTRIES: usize = 4096;
const MAX_DEPTH: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
struct BundleInfo {
    id: String,
    executable: String,
    names: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct InstalledApp {
    path: PathBuf,
    root: PathBuf,
    info: BundleInfo,
}

fn discover(
    roots: &[PathBuf],
    requested: &str,
    current: &dyn Fn() -> bool,
    inspect: &dyn Fn(&Path) -> Option<BundleInfo>,
) -> Result<InstalledApp, String> {
    let requested = normalize(requested).ok_or("Name an installed application.")?;
    if !safe_name(&requested) {
        return Err("System tools are yours to open.".into());
    }
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut pending = Vec::new();
    for root in roots {
        match fs::symlink_metadata(root) {
            Ok(m) if m.is_dir() && !m.file_type().is_symlink() => {
                let canonical = root
                    .canonicalize()
                    .map_err(|_| "The application folder changed.")?;
                pending.push((canonical.clone(), 0, canonical));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
            _ => return Err("The application folders couldn't be read safely.".into()),
        }
    }
    let mut found = None;
    let mut entries = 0;
    while let Some((directory, depth, root)) = pending.pop() {
        if !current() || Instant::now() >= deadline {
            return Err("Stopped while finding the application.".into());
        }
        match fs::symlink_metadata(&directory) {
            Ok(m) if m.is_dir() && !m.file_type().is_symlink() => (),
            _ => return Err("The application folder changed.".into()),
        }
        if directory.canonicalize().ok().as_ref() != Some(&directory)
            || !directory.starts_with(&root)
        {
            return Err("The application folder moved outside its approved location.".into());
        }
        let children = match fs::read_dir(&directory) {
            Ok(children) => children,
            Err(_) => return Err("The application inventory couldn't be read completely.".into()),
        };
        for child in children {
            entries += 1;
            if entries > MAX_ENTRIES || !current() || Instant::now() >= deadline {
                return Err("The application inventory changed or exceeded its limit.".into());
            }
            let child = child.map_err(|_| "The application inventory changed.")?;
            let kind = child
                .file_type()
                .map_err(|_| "The application inventory changed.")?;
            if !kind.is_dir() || kind.is_symlink() {
                continue;
            }
            let path = child.path();
            if path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("app"))
            {
                let Some(info) = inspect(&path).filter(safe_info) else {
                    continue;
                };
                let matches = info
                    .names
                    .iter()
                    .map(String::as_str)
                    .chain(path.file_stem().and_then(|s| s.to_str()))
                    .any(|name| normalize(name).as_deref() == Some(&requested));
                if matches {
                    let path = path
                        .canonicalize()
                        .map_err(|_| "The application changed.")?;
                    if !path.starts_with(&root) || root.canonicalize().ok().as_ref() != Some(&root)
                    {
                        return Err("The application moved outside its approved folder.".into());
                    }
                    if found
                        .as_ref()
                        .is_some_and(|app: &InstalledApp| app.path != path)
                    {
                        return Err("More than one installed application has that name. Use its exact bundle name.".into());
                    }
                    found = Some(InstalledApp {
                        path,
                        root: root.clone(),
                        info,
                    });
                }
            } else if depth < MAX_DEPTH && path.extension().is_none() {
                pending.push((path, depth + 1, root.clone()));
            }
        }
    }
    found.ok_or_else(|| "No matching installed application was found.".into())
}

fn normalize(name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty()
        || name.len() > 200
        || name.starts_with('-')
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c, '/' | '\\' | ':'))
    {
        return None;
    }
    let name = if name.to_ascii_lowercase().ends_with(".app") {
        &name[..name.len() - 4]
    } else {
        name
    };
    if name.is_empty() {
        return None;
    }
    Some(
        name.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase(),
    )
}
fn safe_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let compact: String = name.chars().filter(char::is_ascii_alphanumeric).collect();
    ![
        "terminal",
        "iterm",
        "warp",
        "kitty",
        "alacritty",
        "wezterm",
        "hyper",
        "tabby",
        "systemsettings",
        "systempreferences",
        "installer",
        "uninstall",
        "scripteditor",
        "automator",
        "shortcuts",
        "activitymonitor",
        "console",
        "diskutility",
        "keychain",
        "password",
    ]
    .iter()
    .any(|word| compact.contains(word))
}
fn safe_info(info: &BundleInfo) -> bool {
    !info.id.is_empty()
        && info.id.len() <= 256
        && !info.id.chars().any(char::is_control)
        && safe_name(&info.id)
        && safe_name(&info.executable)
        && info
            .names
            .iter()
            .all(|name| normalize(name).is_some_and(|n| safe_name(&n)))
}
fn inspect(path: &Path) -> Option<BundleInfo> {
    let plist = path.join("Contents/Info.plist");
    let metadata = fs::symlink_metadata(&plist).ok()?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > 1_048_576 {
        return None;
    }
    if !plist
        .canonicalize()
        .ok()?
        .starts_with(path.canonicalize().ok()?)
    {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(&plist)
        .ok()?
        .take(1_048_577)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > 1_048_576 {
        return None;
    }
    // Reads bounded plist bytes only; never loads executable bundle code. A null format
    // pointer deliberately ignores the output format of this immutable deserialization.
    let value = unsafe {
        NSPropertyListSerialization::propertyListWithData_options_format_error(
            &NSData::with_bytes(&bytes),
            NSPropertyListMutabilityOptions::Immutable,
            std::ptr::null_mut(),
        )
    }
    .ok()?;
    let dictionary = value.downcast::<NSDictionary>().ok()?;
    let string = |key: &str| {
        dictionary
            .objectForKey(&NSString::from_str(key))?
            .downcast::<NSString>()
            .ok()
            .map(|s| s.to_string())
    };
    if string("CFBundlePackageType").as_deref() != Some("APPL") {
        return None;
    }
    let id = string("CFBundleIdentifier")?;
    let executable = string("CFBundleExecutable")?;
    if executable.is_empty()
        || executable.starts_with('-')
        || executable
            .chars()
            .any(|c| c.is_control() || matches!(c, '/' | '\\' | ':'))
    {
        return None;
    }
    let binary = path.join("Contents/MacOS").join(&executable);
    let binary_meta = fs::symlink_metadata(&binary).ok()?;
    use std::os::unix::fs::PermissionsExt;
    if !binary_meta.is_file()
        || binary_meta.file_type().is_symlink()
        || binary_meta.permissions().mode() & 0o111 == 0
        || !binary
            .canonicalize()
            .ok()?
            .starts_with(path.canonicalize().ok()?)
    {
        return None;
    }
    let names = [string("CFBundleDisplayName"), string("CFBundleName")]
        .into_iter()
        .flatten()
        .collect();
    Some(BundleInfo {
        id,
        executable,
        names,
    })
}
pub(super) fn resolve(requested: &str, current: &dyn Fn() -> bool) -> Result<InstalledApp, String> {
    let mut roots = vec![
        PathBuf::from("/Applications"),
        PathBuf::from("/System/Applications"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join("Applications"));
    }
    discover(&roots, requested, current, &inspect)
}
impl InstalledApp {
    pub(super) fn checked_path(&self, current: &dyn Fn() -> bool) -> Result<&Path, String> {
        if !current()
            || !self.path.starts_with(&self.root)
            || self.root.canonicalize().ok().as_ref() != Some(&self.root)
            || !fs::symlink_metadata(&self.path)
                .is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
            || self.path.canonicalize().ok().as_ref() != Some(&self.path)
            || inspect(&self.path).as_ref() != Some(&self.info)
            || !current()
        {
            return Err("The application changed before it could be opened.".into());
        }
        Ok(&self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("neb-apps-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&root).unwrap();
            Self(root)
        }
        fn app(&self, path: &str) -> PathBuf {
            let path = self.0.join(path);
            fs::create_dir_all(&path).unwrap();
            path
        }
        fn native_app(&self) -> PathBuf {
            use std::os::unix::fs::PermissionsExt;
            let app = self.app("Applications/Tools/Editor.app");
            fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
            fs::write(app.join("Contents/Info.plist"), r#"<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleIdentifier</key><string>org.example.editor</string><key>CFBundleExecutable</key><string>Editor</string><key>CFBundleDisplayName</key><string>Friendly Editor</string></dict></plist>"#).unwrap();
            let executable = app.join("Contents/MacOS/Editor");
            fs::write(&executable, b"synthetic executable, never launched").unwrap();
            fs::set_permissions(executable, fs::Permissions::from_mode(0o700)).unwrap();
            app
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn ordinary(_: &Path) -> Option<BundleInfo> {
        Some(BundleInfo {
            id: "org.example.editor".into(),
            executable: "Editor".into(),
            names: vec!["Friendly Editor".into()],
        })
    }
    #[test]
    fn finds_user_nested_bundle_by_display_name_case_insensitively() {
        let f = Fixture::new();
        let expected = f.app("Applications/Tools/Editor.app");
        let found = discover(
            &[f.0.join("Applications")],
            " friendly EDITOR ",
            &|| true,
            &ordinary,
        )
        .unwrap();
        assert_eq!(found.path, expected.canonicalize().unwrap());
    }
    #[test]
    fn refuses_duplicate_display_names_instead_of_picking_first() {
        let f = Fixture::new();
        f.app("User/Editor.app");
        f.app("System/Other.app");
        assert!(discover(
            &[f.0.join("User"), f.0.join("System")],
            "Friendly Editor",
            &|| true,
            &ordinary
        )
        .is_err());
    }
    #[test]
    fn swapped_parent_cannot_escape_the_approved_application_root() {
        use std::cell::Cell;
        let f = Fixture::new();
        f.app("Applications/Tools/Editor.app");
        f.app("Outside/Editor.app");
        let swapped = Cell::new(false);
        let inspect = |p: &Path| {
            if !swapped.replace(true) {
                fs::rename(f.0.join("Applications/Tools"), f.0.join("OldTools")).unwrap();
                std::os::unix::fs::symlink(f.0.join("Outside"), f.0.join("Applications/Tools"))
                    .unwrap();
            }
            ordinary(p)
        };
        assert!(discover(
            &[f.0.join("Applications")],
            "Friendly Editor",
            &|| true,
            &inspect
        )
        .is_err());
    }
    #[test]
    fn refuses_symlinked_bundles_and_does_not_search_inside_app_packages() {
        let f = Fixture::new();
        let outside = f.app("Outside/Editor.app");
        let root = f.app("Applications/Container.app/Contents/Editor.app");
        std::os::unix::fs::symlink(outside, f.0.join("Applications/Linked.app")).unwrap();
        let inspect = |p: &Path| if p == root { ordinary(p) } else { None };
        assert!(discover(
            &[f.0.join("Applications")],
            "Friendly Editor",
            &|| true,
            &inspect
        )
        .is_err());
    }
    #[test]
    fn refuses_cancelled_requests_and_option_or_path_names() {
        let f = Fixture::new();
        f.app("Editor.app");
        for name in [
            "",
            "--args",
            "../Editor",
            "file:Editor",
            "Terminal",
            "Editor\0",
        ] {
            assert!(discover(std::slice::from_ref(&f.0), name, &|| true, &ordinary).is_err());
        }
        assert!(discover(
            std::slice::from_ref(&f.0),
            "Friendly Editor",
            &|| false,
            &ordinary
        )
        .is_err());
    }
    #[test]
    fn blocked_bundle_identity_cannot_hide_behind_a_friendly_filename() {
        let f = Fixture::new();
        f.app("Editor.app");
        let terminal = |_: &Path| {
            Some(BundleInfo {
                id: "com.apple.Terminal".into(),
                executable: "Terminal".into(),
                names: vec!["Friendly Editor".into()],
            })
        };
        assert!(discover(
            std::slice::from_ref(&f.0),
            "Friendly Editor",
            &|| true,
            &terminal
        )
        .is_err());
    }
    #[test]
    fn reads_real_plist_metadata_and_rechecks_bundle_before_opening() {
        let f = Fixture::new();
        let app = f.native_app();
        let found = discover(
            &[f.0.join("Applications")],
            "FRIENDLY EDITOR",
            &|| true,
            &inspect,
        )
        .unwrap();
        assert_eq!(
            found.checked_path(&|| true).unwrap(),
            app.canonicalize().unwrap()
        );
        assert!(found.checked_path(&|| false).is_err());
        let plist = app.join("Contents/Info.plist");
        let changed = fs::read_to_string(&plist)
            .unwrap()
            .replace("org.example.editor", "org.example.replaced");
        fs::write(plist, changed).unwrap();
        assert!(found.checked_path(&|| true).is_err());
    }
    #[test]
    fn refuses_symlinked_metadata_or_executable_and_malformed_plists() {
        let f = Fixture::new();
        let app = f.native_app();
        let executable = app.join("Contents/MacOS/Editor");
        fs::rename(&executable, f.0.join("outside-executable")).unwrap();
        std::os::unix::fs::symlink(f.0.join("outside-executable"), executable).unwrap();
        assert!(inspect(&app).is_none());
        fs::write(app.join("Contents/Info.plist"), "not a plist").unwrap();
        assert!(inspect(&app).is_none());
    }
    #[test]
    fn discovery_limits_refuse_partial_inventories_and_package_aliases() {
        let f = Fixture::new();
        for i in 0..=MAX_ENTRIES {
            fs::write(f.0.join(format!("entry-{i}")), b"").unwrap();
        }
        assert!(discover(std::slice::from_ref(&f.0), "Editor", &|| true, &ordinary).is_err());
        assert!(!safe_info(&BundleInfo {
            id: "com.apple.ScriptEditor2".into(),
            executable: "Editor".into(),
            names: vec!["Friendly Editor".into()]
        }));
        assert_eq!(normalize(" Editor.APP ").as_deref(), Some("editor"));
    }
}
