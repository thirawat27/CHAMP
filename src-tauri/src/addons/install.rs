//! Finding the newest release of an add-on, downloading, verifying, and
//! unpacking it, and finding its binary.

use super::catalog::{AddonDownload, ArchiveFormat};
use super::AddonKind;
use crate::upstream::ReleaseAsset;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The largest add-on (Meilisearch, about 350 MB) is well under this; a bigger
/// body is not the release.
const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;
pub(super) const MARKER_FILE: &str = ".champ-addon";
/// How deep the server binary may sit in an unpacked archive
/// (`Redis-<version>-Windows-x64-msys2/redis-server.exe` is depth 2).
const BINARY_SEARCH_DEPTH: usize = 3;
/// Entries looked at before giving up, so a huge archive cannot stall a poll.
const BINARY_SEARCH_LIMIT: usize = 5_000;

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
///
/// The marker names where the binary was found; installs from before it did
/// (or a hand-edited marker) fall back to searching the folder.
pub(super) fn installed_binary(
    runtime_dir: &Path,
    kind: AddonKind,
    download: &AddonDownload,
) -> Option<PathBuf> {
    installed_version(runtime_dir, kind)?;
    let dir = install_dir(runtime_dir, kind);
    let recorded = fs::read_to_string(dir.join(MARKER_FILE))
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix("binary=").and_then(relative_path))
        .map(|relative| dir.join(relative))
        .filter(|binary| binary.is_file() && binary.file_name() == Some(download.binary.as_ref()));
    recorded.or_else(|| find_binary(&dir, download.binary).map(|relative| dir.join(relative)))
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

/// Where a file called `name` sits under `root` (relative, shallowest first),
/// looking at most `BINARY_SEARCH_DEPTH` folders down and never following
/// links out of the folder.
pub(super) fn find_binary(root: &Path, name: &str) -> Option<PathBuf> {
    let mut level = vec![PathBuf::new()];
    let mut seen = 0usize;
    for _ in 0..=BINARY_SEARCH_DEPTH {
        let mut next = Vec::new();
        // Sorted so the same archive always gives the same answer.
        level.sort();
        for relative in level {
            let Ok(entries) = fs::read_dir(root.join(&relative)) else {
                continue;
            };
            let mut entries: Vec<_> = entries.flatten().collect();
            entries.sort_by_key(|entry| entry.file_name());
            for entry in entries {
                seen += 1;
                if seen > BINARY_SEARCH_LIMIT {
                    return None;
                }
                let Ok(file_type) = entry.file_type() else {
                    continue;
                };
                let path = relative.join(entry.file_name());
                if file_type.is_file() && entry.file_name() == name {
                    return Some(path);
                }
                if file_type.is_dir() {
                    next.push(path);
                }
            }
        }
        if next.is_empty() {
            break;
        }
        level = next;
    }
    None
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

/// The newest stable release of `download` for this platform, with the
/// SHA-256 GitHub stores for the file (read-only metadata, one request).
pub(super) async fn resolve_latest(download: &AddonDownload) -> Result<ReleaseAsset, String> {
    let client = crate::upstream::metadata_client()?;
    crate::upstream::github_release_asset(
        &client,
        download.owner,
        download.repo,
        |name, version| download.matches(name, version),
    )
    .await
}

/// A lowercase or uppercase hex SHA-256, the only checksum an install accepts.
pub(super) fn is_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Download, verify, and unpack release file `asset` into the add-on's
/// install folder.
///
/// The archive is checked against the release's SHA-256 before anything is
/// unpacked, and the new folder replaces the old one only once it is complete.
pub(super) async fn install(
    kind: AddonKind,
    download: AddonDownload,
    asset: &ReleaseAsset,
    runtime_dir: &Path,
    progress: impl Fn(u8),
) -> Result<PathBuf, String> {
    // Checked before anything touches the network or the install folder.
    if !is_sha256(&asset.sha256) {
        return Err(format!(
            "{} {} has no SHA-256 checksum, so CHAMP will not install it.",
            kind.display_name(),
            asset.version
        ));
    }
    let root = addons_runtime_dir(runtime_dir);
    fs::create_dir_all(&root).map_err(|e| format!("Failed to create add-on folder: {}", e))?;

    let archive = root.join(format!(".{}-download", kind.key()));
    download_archive(kind, asset, &archive, &progress).await?;

    let staging = root.join(format!(".{}-staging", kind.key()));
    let final_dir = install_dir(runtime_dir, kind);
    let version = asset.version.clone();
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
        .and_then(|relative| swap_in(&staging_for_task, &final_dir).map(|()| relative))
    })
    .await
    .map_err(|e| format!("{} install task failed: {}", kind.display_name(), e))?;
    let _ = fs::remove_file(&archive);
    if unpacked.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    let relative = unpacked?;
    progress(100);

    install_dir(runtime_dir, kind)
        .join(relative)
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

/// Download the archive, checked against the release's SHA-256 before
/// anything is unpacked.
async fn download_archive(
    kind: AddonKind,
    asset: &ReleaseAsset,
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
        &asset.url,
        archive,
        kind.display_name(),
        &crate::download::Expected {
            sha256: Some(&asset.sha256),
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

/// Unpack `archive` into a fresh `staging` folder, find the executable named
/// `binary`, and write the marker last. Returns the binary's relative path.
pub(super) fn unpack_into_staging(
    kind: AddonKind,
    archive: &Path,
    format: ArchiveFormat,
    staging: &Path,
    binary: &str,
    version: &str,
) -> Result<PathBuf, String> {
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
    // A bare file name: the executable is found wherever the archive put it.
    if relative_path(binary).is_none_or(|path| path.components().count() != 1) {
        return Err("Invalid add-on binary name".to_string());
    }
    match format {
        // Only `binary` needs to run, and it is marked executable below.
        ArchiveFormat::Zip => crate::archive::extract_zip(archive, staging, |_| false)?,
        ArchiveFormat::TarGz => crate::archive::extract_tar_gz(archive, staging)?,
        ArchiveFormat::Binary => {
            fs::copy(archive, staging.join(binary))
                .map_err(|e| format!("Failed to install {}: {}", kind.display_name(), e))?;
        }
    }

    let relative = find_binary(staging, binary).ok_or_else(|| {
        format!(
            "{} was not found in the downloaded archive ({}).",
            kind.display_name(),
            binary
        )
    })?;
    crate::archive::make_executable(&staging.join(&relative))?;
    let recorded = relative
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");

    // Written last: a folder without it is an interrupted install.
    fs::write(
        staging.join(MARKER_FILE),
        format!(
            "version={}\nbinary={}\ninstalled_at={:?}\n",
            version,
            recorded,
            SystemTime::now()
        ),
    )
    .map_err(|e| format!("Failed to write the {} marker: {}", kind.display_name(), e))?;
    Ok(relative)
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
