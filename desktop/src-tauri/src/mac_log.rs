//! Private release diagnostics. Only fixed phase names and timing numbers can reach this file;
//! no arbitrary text, URLs, file names, transcripts, screenshots or credentials are accepted.
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
const MAX_BYTES: u64 = 2 * 1024 * 1024;
static LOGGER: OnceLock<Logger> = OnceLock::new();
unsafe extern "C" {
    fn geteuid() -> u32;
}
#[derive(Clone, Copy)]
pub enum Phase {
    Voice,
    Capture,
    Intent,
    Request,
}
impl Phase {
    fn label(self) -> &'static str {
        match self {
            Self::Voice => "voice",
            Self::Capture => "capture",
            Self::Intent => "intent",
            Self::Request => "request",
        }
    }
}
struct Logger {
    dir: PathBuf,
    file: Mutex<File>,
    started: Instant,
}
fn refused() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "Unsafe diagnostics path")
}
fn owned_file(path: &Path) -> io::Result<()> {
    let m = fs::symlink_metadata(path)?;
    if !m.is_file()
        || m.file_type().is_symlink()
        || m.uid() != unsafe { geteuid() }
        || m.nlink() != 1
        || m.mode() & 0o077 != 0
    {
        return Err(refused());
    }
    Ok(())
}
fn append_file(path: &Path) -> io::Result<File> {
    if path.try_exists()? {
        owned_file(path)?;
    }
    OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .custom_flags(0x100)
        .open(path)
}
impl Logger {
    fn open(dir: &Path) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let m = fs::symlink_metadata(dir)?;
        if !m.is_dir() || m.file_type().is_symlink() || m.uid() != unsafe { geteuid() } {
            return Err(refused());
        }
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
        let path = dir.join("neb.log");
        if fs::symlink_metadata(&path).is_ok_and(|m| m.len() >= MAX_BYTES) {
            owned_file(&path)?;
            Self::rotate(dir)?;
        }
        Ok(Self {
            dir: dir.to_path_buf(),
            file: Mutex::new(append_file(&path)?),
            started: Instant::now(),
        })
    }
    fn rotate(dir: &Path) -> io::Result<()> {
        let old = dir.join("neb.old.log");
        if fs::symlink_metadata(&old).is_ok() {
            owned_file(&old)?;
        }
        fs::rename(dir.join("neb.log"), old)
    }
    fn record(&self, phase: Phase, elapsed: Duration) -> io::Result<()> {
        let mut file = self.file.lock().map_err(|_| refused())?;
        if file.metadata()?.len() >= MAX_BYTES {
            Self::rotate(&self.dir)?;
            *file = append_file(&self.dir.join("neb.log"))?;
        }
        let utc = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        writeln!(
            file,
            "unix={}.{:03} elapsed_ms={} phase={} duration_ms={}",
            utc.as_secs(),
            utc.subsec_millis(),
            self.started.elapsed().as_millis(),
            phase.label(),
            elapsed.as_millis()
        )
    }
}
pub fn start(dir: &Path) {
    if cfg!(debug_assertions) {
        return;
    }
    if let Ok(logger) = Logger::open(dir) {
        let _ = LOGGER.set(logger);
    }
}
pub struct Span {
    phase: Phase,
    started: Instant,
}
pub fn span(phase: Phase) -> Span {
    Span {
        phase,
        started: Instant::now(),
    }
}
impl Drop for Span {
    fn drop(&mut self) {
        if let Some(logger) = LOGGER.get() {
            let _ = logger.record(self.phase, self.started.elapsed());
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagnostic_records_are_private_bounded_and_contain_only_fixed_fields() {
        let dir = std::env::temp_dir().join(format!("neb-private-log-{}", uuid::Uuid::new_v4()));
        let logger = Logger::open(&dir).unwrap();
        logger
            .record(Phase::Request, Duration::from_millis(12))
            .unwrap();
        let text = fs::read_to_string(dir.join("neb.log")).unwrap();
        assert!(text.contains("phase=request duration_ms=12"));
        assert_eq!(
            fs::metadata(dir.join("neb.log")).unwrap().mode() & 0o777,
            0o600
        );
        assert_eq!(fs::metadata(&dir).unwrap().mode() & 0o777, 0o700);
        logger.file.lock().unwrap().set_len(MAX_BYTES).unwrap();
        logger.record(Phase::Capture, Duration::ZERO).unwrap();
        assert!(dir.join("neb.old.log").exists());
        assert!(fs::metadata(dir.join("neb.log")).unwrap().len() < 1000);
        drop(logger);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn diagnostics_refuse_symlinks_and_nonprivate_existing_files() {
        let dir = std::env::temp_dir().join(format!("neb-private-log-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("neb.log");
        std::os::unix::fs::symlink(dir.join("target"), &path).unwrap();
        assert!(Logger::open(&dir).is_err());
        fs::remove_file(&path).unwrap();
        fs::write(&path, b"unrelated").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(Logger::open(&dir).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"unrelated");
        fs::remove_dir_all(dir).unwrap();
    }
}
