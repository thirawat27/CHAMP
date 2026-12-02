//! Crash-safe file writes shared by settings, catalog, and secret storage.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

const RENAME_ATTEMPTS: usize = 5;
const RENAME_RETRY_DELAY: Duration = Duration::from_millis(50);

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A unique sibling of `path`, so the final rename stays on one filesystem.
fn temp_sibling(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "champ".to_string());
    let unique = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    path.with_file_name(format!("{name}.{}.{unique}.tmp", std::process::id()))
}

#[cfg(unix)]
fn create_temp(path: &Path, private: bool) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    let mode = if private { 0o600 } else { 0o644 };
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)
}

#[cfg(windows)]
fn create_temp(path: &Path, private: bool) -> io::Result<File> {
    let file = OpenOptions::new().write(true).create_new(true).open(path)?;
    if private {
        // Set while the file is still empty; the rename into place keeps it.
        restrict_to_owner(path)?;
    }
    Ok(file)
}

/// Replace the file's inherited ACL with a protected one: full control for
/// its owner and SYSTEM only. A portable data folder on a second drive
/// usually lets every local user read files, which exposed the agent token
/// and the ngrok authtoken.
#[cfg(windows)]
fn restrict_to_owner(path: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    };
    use windows_sys::Win32::Security::{
        SetFileSecurityW, DACL_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION,
        PSECURITY_DESCRIPTOR,
    };

    // P: protected (no inherited entries); OW: the file's owner; SY: SYSTEM.
    let sddl: Vec<u16> = "D:P(A;;FA;;;OW)(A;;FA;;;SY)\0".encode_utf16().collect();
    let mut descriptor: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    // SAFETY: `sddl` is NUL-terminated; the descriptor is freed below.
    let converted = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            std::ptr::null_mut(),
        )
    };
    if converted == 0 {
        return Err(io::Error::last_os_error());
    }
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `wide` is NUL-terminated and `descriptor` is valid until freed.
    let applied = unsafe {
        SetFileSecurityW(
            wide.as_ptr(),
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            descriptor,
        )
    };
    let result = if applied == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    };
    // SAFETY: allocated by ConvertStringSecurityDescriptorToSecurityDescriptorW.
    unsafe { LocalFree(descriptor as _) };
    result
}

/// Antivirus and indexers can briefly hold a just-written file open on Windows.
fn rename_with_retry(from: &Path, to: &Path) -> io::Result<()> {
    let mut attempt = 1;
    loop {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(_) if attempt < RENAME_ATTEMPTS => {
                attempt += 1;
                thread::sleep(RENAME_RETRY_DELAY);
            }
            Err(error) => return Err(error),
        }
    }
}

fn write_replacing(path: &Path, contents: &[u8], private: bool) -> io::Result<()> {
    let temp = temp_sibling(path);
    let result = create_temp(&temp, private)
        .and_then(|mut file| {
            file.write_all(contents)?;
            file.sync_all()
        })
        .and_then(|()| rename_with_retry(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Replace `path` so readers and crashes see the old or the new content, never
/// a truncated file.
pub fn atomic_write(path: &Path, contents: impl AsRef<[u8]>) -> io::Result<()> {
    write_replacing(path, contents.as_ref(), false)
}

/// [`atomic_write`] for secrets: on Unix the file is owner-only from creation,
/// with no window in which the umask could leave it readable by others.
pub fn write_private(path: &Path, contents: impl AsRef<[u8]>) -> io::Result<()> {
    write_replacing(path, contents.as_ref(), true)
}

/// Which step of [`replace_dir`] failed.
#[derive(Debug)]
pub enum ReplaceDirError {
    /// The existing `target` could not be moved aside (often a running
    /// program holding files in it on Windows). Nothing changed.
    MoveOld(io::Error),
    /// `staging` could not take its place; the old `target` was put back.
    MoveNew(io::Error),
}

/// Move a finished `staging` directory to `target`. The previous `target` is
/// kept at `backup` (the caller deletes or recovers it) and put back if the
/// move fails, so a failure never leaves nothing behind.
pub fn replace_dir(staging: &Path, target: &Path, backup: &Path) -> Result<(), ReplaceDirError> {
    let had_previous = target.exists();
    if had_previous {
        fs::rename(target, backup).map_err(ReplaceDirError::MoveOld)?;
    }
    if let Err(error) = fs::rename(staging, target) {
        if had_previous {
            let _ = fs::rename(backup, target);
        }
        return Err(ReplaceDirError::MoveNew(error));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_replaces_content_and_leaves_no_temp_file() {
        let temp = tempfile::tempdir().expect("failed to create temp dir");
        let target = temp.path().join("settings.json");

        atomic_write(&target, "first").unwrap();
        atomic_write(&target, "second").unwrap();

        assert_eq!(fs::read_to_string(&target).unwrap(), "second");
        let entries = fs::read_dir(temp.path()).unwrap().count();
        assert_eq!(entries, 1, "temp files must not be left behind");
    }

    #[test]
    fn failed_write_keeps_previous_content_and_cleans_up() {
        let temp = tempfile::tempdir().expect("failed to create temp dir");
        // Renaming onto a non-empty directory fails on every platform.
        let target = temp.path().join("occupied");
        fs::create_dir_all(target.join("child")).unwrap();

        assert!(atomic_write(&target, "data").is_err());

        assert!(target.join("child").is_dir());
        let entries = fs::read_dir(temp.path()).unwrap().count();
        assert_eq!(entries, 1, "temp file must be removed after a failure");
    }

    #[cfg(unix)]
    #[test]
    fn write_private_creates_owner_only_file() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().expect("failed to create temp dir");
        let target = temp.path().join("token");

        write_private(&target, "secret").unwrap();

        let mode = fs::metadata(&target).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;

    #[test]
    fn write_private_gives_a_protected_owner_only_acl() {
        let temp = tempfile::tempdir().expect("failed to create temp dir");
        let target = temp.path().join("token");

        write_private(&target, "secret").unwrap();
        write_private(&target, "rotated").unwrap();

        // The owner can still read and replace it.
        assert_eq!(fs::read_to_string(&target).unwrap(), "rotated");
        let acl = std::process::Command::new("icacls")
            .arg(&target)
            .output()
            .unwrap();
        let acl = String::from_utf8_lossy(&acl.stdout);
        // Account names are localized, so check language-independent marks:
        // `(I)` flags an inherited entry (a protected ACL has none), and the
        // two entries are the owner and SYSTEM, each with full control.
        assert!(!acl.contains("(I)"), "{acl}");
        assert_eq!(acl.matches(":(F)").count(), 2, "{acl}");
    }
}
