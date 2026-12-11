//! Owner-only device-local pins. No executable paths are exposed through the IPC view.
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};
const MAX_BYTES: u64 = 65_536;
pub(super) const MAX_GRANTS: usize = 32;
// Darwin fcntl.h: O_NOFOLLOW. A final symlink is never opened, including reads.
const O_NOFOLLOW: i32 = 0x100;
unsafe extern "C" {
    fn geteuid() -> u32;
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Pin {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub bundle_id: String,
    pub executable: PathBuf,
    pub code_hash: String,
    pub control: bool,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    grants: Vec<Pin>,
}
fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "Native app registry unavailable",
    )
}
fn owner(metadata: &fs::Metadata, directory: bool) -> bool {
    metadata.uid() == unsafe { geteuid() }
        && (metadata.is_dir() && directory
            || metadata.is_file() && !directory && metadata.nlink() == 1)
        && metadata.mode() & 0o077 == 0
}
fn valid_string(s: &str, limit: usize) -> bool {
    !s.is_empty() && s.len() <= limit && !s.chars().any(char::is_control)
}
pub(super) fn valid(p: &Pin) -> bool {
    p.id.len() == 32
        && p.id.bytes().all(|b| b.is_ascii_hexdigit())
        && valid_string(&p.name, 256)
        && valid_string(&p.publisher, 512)
        && valid_string(&p.bundle_id, 255)
        && p.bundle_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        && p.executable.is_absolute()
        && p.executable.to_str().is_some_and(|s| valid_string(s, 4096))
        && (40..=128).contains(&p.code_hash.len())
        && p.code_hash.len().is_multiple_of(2)
        && p.code_hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn validate(pins: &[Pin]) -> io::Result<()> {
    if pins.len() > MAX_GRANTS || pins.iter().any(|p| !valid(p)) {
        return Err(invalid());
    }
    for (i, pin) in pins.iter().enumerate() {
        if pins[..i]
            .iter()
            .any(|p| p.id == pin.id || p.bundle_id == pin.bundle_id)
        {
            return Err(invalid());
        }
    }
    Ok(())
}
/// Refuse symlinks in every existing component; the dedicated directory must be owner-only.
pub(super) fn directory(path: &Path) -> io::Result<()> {
    if !path.is_absolute() {
        return Err(invalid());
    }
    let mut prefix = PathBuf::new();
    for part in path.components() {
        if matches!(part, std::path::Component::ParentDir) {
            return Err(invalid());
        }
        prefix.push(part);
        match fs::symlink_metadata(&prefix) {
            Ok(m) if m.file_type().is_symlink() || !m.is_dir() => return Err(invalid()),
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                use std::os::unix::fs::DirBuilderExt;
                fs::DirBuilder::new().mode(0o700).create(&prefix)?;
            }
            Err(e) => return Err(e),
        }
    }
    if !owner(&fs::symlink_metadata(path)?, true) {
        return Err(invalid());
    }
    Ok(())
}
pub(super) fn load(path: &Path) -> io::Result<Vec<Pin>> {
    directory(path.parent().ok_or_else(invalid)?)?;
    let mut file = match OpenOptions::new()
        .read(true)
        .custom_flags(O_NOFOLLOW)
        .open(path)
    {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e),
    };
    let metadata = file.metadata()?;
    if !owner(&metadata, false) || metadata.len() > MAX_BYTES {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    Read::by_ref(&mut file)
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(invalid());
    }
    let document: Document = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    validate(&document.grants)?;
    Ok(document.grants)
}
pub(super) fn save(path: &Path, pins: &[Pin]) -> io::Result<()> {
    validate(pins)?;
    let parent = path.parent().ok_or_else(invalid)?;
    directory(parent)?;
    if let Ok(m) = fs::symlink_metadata(path) {
        if !owner(&m, false) {
            return Err(invalid());
        }
    }
    let bytes = serde_json::to_vec(&Document {
        grants: pins.to_vec(),
    })
    .map_err(|_| invalid())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(invalid());
    }
    let temporary = parent.join(format!(".native-apps-{}", random_id()?));
    let result = (|| {
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .custom_flags(O_NOFOLLOW)
            .open(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        fs::rename(&temporary, path)?;
        File::open(parent)?.sync_all()
    })();
    let _ = fs::remove_file(temporary);
    result
}
pub(super) fn random_id() -> io::Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| invalid())?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    fn pin() -> Pin {
        Pin {
            id: "a".repeat(32),
            name: "Example".into(),
            publisher: "Example Inc".into(),
            bundle_id: "org.example.Editor".into(),
            executable: "/Applications/Example.app/Contents/MacOS/Example".into(),
            code_hash: "ab".repeat(20),
            control: false,
        }
    }
    fn folder() -> PathBuf {
        let p = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("neb-native-test-{}", random_id().unwrap()));
        directory(&p).unwrap();
        p
    }
    #[test]
    fn owner_only_atomic_roundtrip_defaults_empty() {
        let folder = folder();
        let path = folder.join("grants.json");
        assert!(load(&path).unwrap().is_empty());
        save(&path, &[pin()]).unwrap();
        assert!(load(&path).unwrap() == vec![pin()]);
        assert_eq!(fs::metadata(&path).unwrap().mode() & 0o777, 0o600);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    fn rejects_symlinks_hardlinks_permissions_and_oversized_data() {
        let folder = folder();
        let path = folder.join("grants.json");
        let real = folder.join("real");
        save(&real, &[pin()]).unwrap();
        std::os::unix::fs::symlink(&real, &path).unwrap();
        assert!(load(&path).is_err());
        assert!(save(&path, &[]).is_err());
        fs::remove_file(&path).unwrap();
        fs::hard_link(&real, &path).unwrap();
        assert!(load(&path).is_err());
        assert!(save(&path, &[]).is_err());
        fs::remove_file(&path).unwrap();
        fs::set_permissions(&real, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(load(&real).is_err());
        fs::set_permissions(&real, fs::Permissions::from_mode(0o600)).unwrap();
        fs::write(&real, vec![b' '; MAX_BYTES as usize + 1]).unwrap();
        assert!(load(&real).is_err());
        fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    fn duplicate_caps_and_invalid_identity_never_persist() {
        assert!(validate(&[pin(), pin()]).is_err());
        let mut pins = vec![];
        for i in 0..33 {
            let mut p = pin();
            p.id = format!("{i:032x}");
            p.bundle_id = format!("org.example.App{i}");
            pins.push(p);
        }
        assert!(validate(&pins).is_err());
        let mut p = pin();
        p.code_hash = "AB".repeat(20);
        assert!(!valid(&p));
        let mut p = pin();
        p.executable = "relative".into();
        assert!(!valid(&p));
    }
}
