//! Finding or downloading the ngrok agent.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::SystemTime;

pub(super) const NGROK_COMPONENT: &str = "ngrok";

/// ngrok's own release page for the v3 agent: the current stable release,
/// with a download link and its SHA-256 for every platform. Read at install
/// time, so CHAMP always installs the newest agent and never pins one.
const NGROK_ARCHIVE_PAGE: &str =
    "https://ngrok.com/download/archive/ngrok/ngrok-v3/stable/ngrok_archive";

/// Marker version written by CHAMP releases that downloaded the rolling,
/// unverified channel. Such a copy is replaced on the next start.
const UNVERIFIED_CHANNEL_MARKER: &str = "v3-stable";

/// The page is about 3 MB of HTML; far more is not it.
const NGROK_MAX_PAGE_BYTES: usize = 16 * 1024 * 1024;

/// The newest ngrok release for one platform, as the archive page lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NgrokRelease {
    pub version: String,
    pub url: String,
    pub sha256: String,
}

/// The ngrok archive is about 12 MB; anything far bigger is not it.
const NGROK_MAX_DOWNLOAD_BYTES: u64 = 100 * 1024 * 1024;

pub(super) async fn ensure_ngrok_installed(runtime_dir: &Path) -> Result<PathBuf, String> {
    // Detection may run `ngrok version` from PATH, a blocking call that a slow
    // or hung binary would otherwise hold an async worker (and every other
    // tunnel start waiting on TUNNEL_START) for.
    let detect_dir = runtime_dir.to_path_buf();
    let detected = tauri::async_runtime::spawn_blocking(move || detect_ngrok(&detect_dir))
        .await
        .map_err(|e| format!("ngrok detection failed: {e}"))?;
    if let Some(path) = detected {
        return Ok(path);
    }

    let install_dir = runtime_dir.join(NGROK_COMPONENT);
    fs::create_dir_all(&install_dir)
        .map_err(|e| format!("Failed to create ngrok directory: {}", e))?;

    let target = install_dir.join(ngrok_executable_name());
    let platform = ngrok_platform(std::env::consts::OS, std::env::consts::ARCH)?;
    let archive = install_dir.join("ngrok-download.zip");

    let client = crate::download::client("CHAMP HTTPS tunnel installer")?;
    let release = fetch_latest_ngrok(&client, platform).await?;
    // Checked against the SHA-256 ngrok publishes before anything is
    // unpacked: the binary also receives the user's ngrok authtoken.
    crate::download::download_verified(
        &client,
        &release.url,
        &archive,
        "ngrok",
        &crate::download::Expected {
            sha256: Some(&release.sha256),
            size: None,
            max_bytes: NGROK_MAX_DOWNLOAD_BYTES,
        },
        |_, _| {},
    )
    .await?;
    // Extract beside the target and rename: detection checks the marker and
    // that the file exists, so a partial binary there must never be left.
    let partial = target.with_file_name(format!("{}.part", ngrok_executable_name()));
    let extracted = extract_ngrok_zip(&archive, &partial);
    let _ = fs::remove_file(&archive);
    let installed = extracted
        .and_then(|()| crate::archive::make_executable(&partial))
        .and_then(|()| {
            fs::rename(&partial, &target).map_err(|e| format!("Failed to install ngrok: {}", e))
        });
    if installed.is_err() {
        let _ = fs::remove_file(&partial);
    }
    installed?;

    fs::write(
        crate::runtime::layout::marker_path(runtime_dir, "ngrok"),
        format!(
            "version={}\ninstalled_at={:?}\n",
            release.version,
            SystemTime::now()
        ),
    )
    .map_err(|e| format!("Failed to write ngrok marker: {}", e))?;

    Ok(target)
}

pub(super) fn runtime_ngrok_paths(runtime_dir: &Path) -> [PathBuf; 3] {
    let executable = ngrok_executable_name();
    [
        runtime_dir.join(NGROK_COMPONENT).join(executable),
        runtime_dir.join(executable),
        runtime_dir.join("bin").join(executable),
    ]
}

/// The ngrok to run: CHAMP's own copy when it was installed verified (any
/// version: the newest is fetched only when installing), else one the user
/// placed in the runtime folder or on PATH. A copy from the unverified
/// `v3-stable` channel of earlier CHAMP releases is not returned, so it gets
/// replaced by a verified one.
pub(super) fn detect_ngrok(runtime_dir: &Path) -> Option<PathBuf> {
    let [managed, others @ ..] = runtime_ngrok_paths(runtime_dir);
    let managed_is_verified = crate::runtime::downloader::read_marker_version(
        &crate::runtime::layout::marker_path(runtime_dir, "ngrok"),
    )
    .is_some_and(|version| !version.is_empty() && version != UNVERIFIED_CHANNEL_MARKER);
    if managed.exists() && managed_is_verified {
        return Some(managed);
    }
    others
        .into_iter()
        .find(|path| path.exists())
        .or_else(system_ngrok)
}

pub(super) fn system_ngrok() -> Option<PathBuf> {
    let mut command = Command::new("ngrok");
    command
        .arg("version")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    crate::process::command::hide_console(&mut command);
    let output = command.output().ok()?;
    output.status.success().then(|| PathBuf::from("ngrok"))
}

/// ngrok's platform name for `os`/`arch` (`std::env::consts` values).
pub(crate) fn ngrok_platform(os: &str, arch: &str) -> Result<&'static str, String> {
    Ok(match (os, arch) {
        ("windows", "x86_64") => "windows-amd64",
        ("windows", "aarch64") => "windows-arm64",
        ("linux", "x86_64") => "linux-amd64",
        ("linux", "aarch64") => "linux-arm64",
        ("macos", "x86_64") => "darwin-amd64",
        ("macos", "aarch64") => "darwin-arm64",
        _ => {
            return Err(format!(
                "Automatic HTTPS tunnel runtime is not available for {os}/{arch}"
            ))
        }
    })
}

/// Read the newest release for `platform` from ngrok's archive page.
async fn fetch_latest_ngrok(
    client: &reqwest::Client,
    platform: &str,
) -> Result<NgrokRelease, String> {
    let page = client
        .get(NGROK_ARCHIVE_PAGE)
        .send()
        .await
        .and_then(|response| response.error_for_status())
        .map_err(|e| format!("Could not look up the newest ngrok release: {e}"))?
        .text()
        .await
        .map_err(|e| format!("Could not read ngrok's release page: {e}"))?;
    if page.len() > NGROK_MAX_PAGE_BYTES {
        return Err("ngrok's release page is unexpectedly large.".to_string());
    }
    parse_ngrok_archive(&page, platform).ok_or_else(|| {
        format!(
            "ngrok's release page lists no verified {platform} download. Try again later, or install ngrok yourself so it is on PATH."
        )
    })
}

/// The `.zip` link for `platform` and the SHA-256 shown with it. Each
/// download on the page is a link followed by its checksum field:
/// `<a href="https://bin.ngrok.com/a/<id>/ngrok-v3-<version>-<platform>.zip"
/// ...> ... <input ... value="<sha256>">`.
pub(crate) fn parse_ngrok_archive(page: &str, platform: &str) -> Option<NgrokRelease> {
    const LINK_PREFIX: &str = "href=\"https://bin.ngrok.com/a/";
    let suffix = format!("-{platform}.zip\"");
    let mut rest = page;
    while let Some(start) = rest.find(LINK_PREFIX) {
        let after = &rest[start + "href=\"".len()..];
        let url = &after[..after.find('"')?];
        rest = &after[url.len()..];
        if !format!("{url}\"").ends_with(&suffix) {
            continue;
        }
        let file = url.rsplit('/').next()?;
        let version = file
            .strip_prefix("ngrok-v3-")?
            .strip_suffix(&format!("-{platform}.zip"))?;
        let valid_version = !version.is_empty()
            && version
                .split('.')
                .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
        // The checksum belongs to this link only if it comes before the next one.
        let block = &rest[..rest.find(LINK_PREFIX).unwrap_or(rest.len())];
        let Some(sha256) = block
            .split("value=\"")
            .nth(1)
            .and_then(|value| value.get(..64))
            .filter(|sha| sha.bytes().all(|b| b.is_ascii_hexdigit()))
        else {
            continue;
        };
        if valid_version {
            return Some(NgrokRelease {
                version: version.to_string(),
                url: url.to_string(),
                sha256: sha256.to_ascii_lowercase(),
            });
        }
    }
    None
}

pub(crate) fn ngrok_executable_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "ngrok.exe"
    } else {
        "ngrok"
    }
}

pub(crate) fn extract_ngrok_zip(archive_path: &Path, target: &Path) -> Result<(), String> {
    let file =
        File::open(archive_path).map_err(|e| format!("Failed to open ngrok archive: {}", e))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("Failed to read ngrok archive: {}", e))?;
    let mut entry = archive
        .by_name(ngrok_executable_name())
        .map_err(|_| "ngrok binary was not found in the downloaded archive".to_string())?;
    let mut output =
        File::create(target).map_err(|e| format!("Failed to create ngrok binary: {}", e))?;
    std::io::copy(&mut entry, &mut output)
        .map_err(|e| format!("Failed to extract ngrok: {}", e))?;
    Ok(())
}
