//! Account-local counts with fixed keys; no screen text, geometry, names or provider calls.
use crate::screen::cursor::telemetry::Counts;
use std::{io::Read, sync::Mutex};
use tauri::{AppHandle, Manager};
static FILE: Mutex<()> = Mutex::new(());
fn path(app: &AppHandle) -> Option<std::path::PathBuf> {
    let stamp = super::service_call::credential_stamp(app).ok()?;
    let scope = stamp[..12]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    Some(
        app.path()
            .app_config_dir()
            .ok()?
            .join(format!("mac-cursor-counts-{scope}.json")),
    )
}
fn read(path: &std::path::Path) -> Counts {
    let mut text = String::new();
    let _ = std::fs::File::open(path).and_then(|f| f.take(16385).read_to_string(&mut text));
    if text.len() > 16384 {
        return Counts::default();
    }
    Counts::parse(&text)
}
pub fn view(app: &AppHandle) -> Counts {
    let _guard = FILE.lock().unwrap_or_else(|p| p.into_inner());
    path(app).map(|p| read(&p)).unwrap_or_default()
}
pub fn add(app: &AppHandle, key: &str) {
    if !crate::screen::cursor::telemetry::KEYS.contains(&key) {
        return;
    }
    let Some(path) = path(app) else {
        return;
    };
    let _guard = FILE.lock().unwrap_or_else(|p| p.into_inner());
    let mut counts = read(&path);
    let entry = counts.0.entry(key.into()).or_default();
    *entry = entry.saturating_add(1);
    if let Ok(bytes) = serde_json::to_vec(&counts) {
        let temp = path.with_extension("json.tmp");
        if std::fs::write(&temp, bytes).is_ok() {
            let _ = std::fs::rename(temp, path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let dir =
                std::env::temp_dir().join(format!("neb-counts-read-{}", uuid::Uuid::new_v4()));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }
        fn file(&self) -> PathBuf {
            self.0.join("counts.json")
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn persisted_counts_are_restored_but_unknown_fields_are_not_retained() {
        let fixture = Fixture::new();
        let path = fixture.file();
        fs::write(
            &path,
            br#"{"do_it_done":7,"catch_shown":3,"synthetic-document.txt":99}"#,
        )
        .unwrap();

        let counts = read(&path);
        assert_eq!(counts.get("do_it_done"), 7);
        assert_eq!(counts.get("catch_shown"), 3);
        assert_eq!(counts.0.len(), 2);
        assert!(!counts.0.contains_key("synthetic-document.txt"));
    }

    #[test]
    fn missing_corrupt_or_unreadable_count_files_default_safely() {
        let fixture = Fixture::new();
        let path = fixture.file();
        assert_eq!(read(&path), Counts::default());

        fs::write(&path, br#"{"do_it_done":7"#).unwrap();
        assert_eq!(read(&path), Counts::default());
        fs::write(&path, [0xff, 0xfe, 0xfd]).unwrap();
        assert_eq!(read(&path), Counts::default());
        // Opening the owned directory cannot provide a valid counts document either.
        assert_eq!(read(&fixture.0), Counts::default());
    }

    #[test]
    fn valid_prefix_in_an_oversized_file_is_not_accepted_as_a_truncated_document() {
        let fixture = Fixture::new();
        let path = fixture.file();
        let mut bytes = br#"{"do_it_done":7}"#.to_vec();
        bytes.resize(16_384, b' ');
        fs::write(&path, &bytes).unwrap();
        assert_eq!(read(&path).get("do_it_done"), 7);

        bytes.push(b' ');
        fs::write(&path, &bytes).unwrap();
        assert_eq!(read(&path), Counts::default());
        bytes.resize(100_000, b' ');
        fs::write(&path, &bytes).unwrap();
        assert_eq!(read(&path), Counts::default());
    }
}
