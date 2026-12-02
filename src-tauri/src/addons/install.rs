//! Downloading, verifying, and unpacking an add-on, and finding its binary.

use super::catalog::{AddonDownload, ArchiveFormat};
use super::AddonKind;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The largest add-on (Meilisearch, about 350 MB) is well under this; a bigger
/// body is not the release.
const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;
pub(super) const MARKER_FILE: &str = ".champ-addon";

pub(super) fn addons_runtime_dir(runtime_dir: &Path) -> PathBuf {
    runtime_dir.join("addons")
}

pub(super) fn install_dir(runtime_dir: &Path, kind: AddonKind) -> PathBuf {
    addons_runtime_dir(runtime_dir).join(kind.key())
}

/// The version CHAMP installed, read from the marker written last by install.
/// A folder without a marker is an interrupted install and does not count.
pub(super) fn installed_version(runtime_dir: &Path, kind: AddonKind) -> Option<String> {
    let marker = install_dir(runtime_dir, kind).join(MARKER_FILE);
    crate::runtime::downloader::read_marker_version(&marker)
}

/// The CHAMP-installed server binary, when the install is complete.
pub(super) fn installed_binary(
    runtime_dir: &Path,
    kind: AddonKind,
    download: &AddonDownload,
) -> Option<PathBuf> {
    installed_version(runtime_dir, kind)?;
    let binary = install_dir(runtime_dir, kind).join(relative_path(download.binary)?);
    binary.is_file().then_some(binary)
}

/// `a/b/c` as a path, refusing anything that could leave the install folder.
pub(super) fn relative_path(value: &str) -> Option<PathBuf> {
    let mut path = PathBuf::new();
    for part in value.split('/') {
        if part.is_empty() || part == "." || part == ".." || part.contains(['\\', ':']) {
            return None;
        }
        path.push(part);
    }
    Some(path)
}

/// A server binary installed by the system package manager (macOS/Linux).
///
/// Apps started from Finder or a desktop launcher get a minimal `PATH`, so the
/// usual Homebrew and distro locations are checked too.
pub(super) fn system_binary(kind: AddonKind) -> Option<PathBuf> {
    if cfg!(windows) {
        return None;
    }
    let name = super::spec::spec(kind).system_binary;
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect())
        .unwrap_or_default();
    for dir in [
        "/opt/homebrew/bin",
        "/usr/local/bin",
        "/home/linuxbrew/.linuxbrew/bin",
        "/usr/bin",
        "/usr/sbin",
    ] {
        dirs.push(PathBuf::from(dir));
    }
    dirs.into_iter()
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

/// Download, verify, and unpack `download` into the add-on's install folder.
///
/// The archive is checked against the pinned SHA-256 before anything is
/// unpacked, and the new folder replaces the old one only once it is complete.
pub(super) async fn install(
    kind: AddonKind,
    version: &str,
    download: AddonDownload,
    runtime_dir: &Path,
    progress: impl Fn(u8),
) -> Result<PathBuf, String> {
    let root = addons_runtime_dir(runtime_dir);
    fs::create_dir_all(&root).map_err(|e| format!("Failed to create add-on folder: {}", e))?;

    let archive = root.join(format!(".{}-download", kind.key()));
    download_archive(kind, &download, &archive, &progress).await?;

    let staging = root.join(format!(".{}-staging", kind.key()));
    let final_dir = install_dir(runtime_dir, kind);
    let version = version.to_string();
    let binary = download.binary;
    let format = download.format;
    let archive_for_task = archive.clone();
    let staging_for_task = staging.clone();
    let unpacked = tauri::async_runtime::spawn_blocking(move || {
        unpack_into_staging(
            kind,
            &archive_for_task,
            format,
            &staging_for_task,
            binary,
            &version,
        )
        .and_then(|()| swap_in(&staging_for_task, &final_dir))
    })
    .await
    .map_err(|e| format!("{} install task failed: {}", kind.display_name(), e))?;
    let _ = fs::remove_file(&archive);
    if unpacked.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    unpacked?;
    progress(100);

    install_dir(runtime_dir, kind)
        .join(relative_path(binary).ok_or("Invalid add-on binary path")?)
        .canonicalize()
        .map(|path| dunce::simplified(&path).to_path_buf())
        .map_err(|e| {
            format!(
                "{} was installed but cannot be found: {}",
                kind.display_name(),
                e
            )
        })
}

/// Download the archive, checked against the pinned SHA-256 before anything
/// is unpacked.
async fn download_archive(
    kind: AddonKind,
    download: &AddonDownload,
    archive: &Path,
    progress: &impl Fn(u8),
) -> Result<(), String> {
    let client = crate::download::client(concat!(
        "CHAMP-Addon-Installer/",
        env!("CARGO_PKG_VERSION"),
        " (+https://github.com/thirawat27/CHAMP)"
    ))?;
    let mut last_percent = None;
    crate::download::download_verified(
        &client,
        download.url,
        archive,
        kind.display_name(),
        &crate::download::Expected {
            sha256: Some(download.sha256),
            size: None,
            max_bytes: MAX_DOWNLOAD_BYTES,
        },
        |received, total| {
            // Leave the last few percent for unpacking. An unknown length (0)
            // shows no percentage instead of dividing by zero.
            let percent = if received == 0 {
                Some(0)
            } else {
                (received * 95).checked_div(total).map(|p| p.min(95) as u8)
            };
            if percent.is_some() && percent != last_percent {
                last_percent = percent;
                progress(percent.unwrap_or(0));
            }
        },
    )
    .await
    .map(|_| ())
}

pub(super) fn unpack_into_staging(
    kind: AddonKind,
    archive: &Path,
    format: ArchiveFormat,
    staging: &Path,
    binary: &str,
    version: &str,
) -> Result<(), String> {
    if staging.exists() {
        fs::remove_dir_all(staging).map_err(|e| {
            format!(
                "Failed to clear an old {} install: {}",
                kind.display_name(),
                e
            )
        })?;
    }
    fs::create_dir_all(staging).map_err(|e| format!("Failed to create install folder: {}", e))?;
    let binary_path = staging.join(relative_path(binary).ok_or("Invalid add-on binary path")?);
    match format {
        // Only `binary` needs to run, and it is marked executable below.
        ArchiveFormat::Zip => crate::archive::extract_zip(archive, staging, |_| false)?,
        ArchiveFormat::TarGz => crate::archive::extract_tar_gz(archive, staging)?,
        ArchiveFormat::Binary => {
            if let Some(parent) = binary_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create folder: {}", e))?;
            }
            fs::copy(archive, &binary_path)
                .map_err(|e| format!("Failed to install {}: {}", kind.display_name(), e))?;
        }
    }

    if !binary_path.is_file() {
        return Err(format!(
            "{} was not found in the downloaded archive ({}).",
            kind.display_name(),
            binary
        ));
    }
    crate::archive::make_executable(&binary_path)?;

    // Written last: a folder without it is an interrupted install.
    fs::write(
        staging.join(MARKER_FILE),
        format!(
            "version={}\ninstalled_at={:?}\n",
            version,
            SystemTime::now()
        ),
    )
    .map_err(|e| format!("Failed to write the {} marker: {}", kind.display_name(), e))
}

/// Replace `final_dir` with `staging`, keeping the old folder until the new one
/// is in place so a failure never leaves nothing behind.
pub(super) fn swap_in(staging: &Path, final_dir: &Path) -> Result<(), String> {
    let backup = final_dir.with_file_name(format!(
        ".{}-old",
        final_dir
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("addon")
    ));
    if backup.exists() {
        let _ = fs::remove_dir_all(&backup);
    }
    crate::fs_util::replace_dir(staging, final_dir, &backup).map_err(|error| match error {
        crate::fs_util::ReplaceDirError::MoveOld(e) => format!(
            "Failed to replace {} (stop the service and try again): {}",
            final_dir.display(),
            e
        ),
        crate::fs_util::ReplaceDirError::MoveNew(e) => {
            format!("Failed to install {}: {}", final_dir.display(), e)
        }
    })?;
    let _ = fs::remove_dir_all(&backup);
    Ok(())
}
