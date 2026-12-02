//! Finding or downloading the ngrok agent.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::SystemTime;

pub(super) const NGROK_COMPONENT: &str = "ngrok";

/// The pinned ngrok agent release. URLs and SHA-256 come from ngrok's own
/// archive page (ngrok.com/download/archive/ngrok/ngrok-v3/stable/
/// ngrok_archive), cross-checked against Homebrew and Scoop. Update the
/// version and all of `NGROK_DOWNLOADS` together, to a release at least two
/// weeks old.
pub(super) const NGROK_VERSION: &str = "3.39.13";

/// (OS, architecture, URL, SHA-256) of the `.zip` for each supported
/// platform. Every archive holds the single binary at its root.
const NGROK_DOWNLOADS: [(&str, &str, &str, &str); 6] = [
    (
        "windows",
        "x86_64",
        "https://bin.ngrok.com/a/VUnfuMhAnU/ngrok-v3-3.39.13-windows-amd64.zip",
        "438bad3dbefd7e244be9dfae3889dcf99073b515845b66ab5617e4887bc24636",
    ),
    (
        "windows",
        "aarch64",
        "https://bin.ngrok.com/a/37ZCdf8Whho/ngrok-v3-3.39.13-windows-arm64.zip",
        "704fef53596f014e4f6b5684b4685194d5c08b1662ead5b5e889815e895103c0",
    ),
    (
        "linux",
        "x86_64",
        "https://bin.ngrok.com/a/jQMhXh8f1Sf/ngrok-v3-3.39.13-linux-amd64.zip",
        "c3bb99ccd29f6ed4a901cf88100d646256d291d80fc94f53c241f8d544f2a8a5",
    ),
    (
        "linux",
        "aarch64",
        "https://bin.ngrok.com/a/fHFXnkSsn7G/ngrok-v3-3.39.13-linux-arm64.zip",
        "c99b6ad44ace52d38ae1fc90959ac0bd393cb941655ab404124ce5e5c43ec27d",
    ),
    (
        "macos",
        "x86_64",
        "https://bin.ngrok.com/a/9bmfVHa69NJ/ngrok-v3-3.39.13-darwin-amd64.zip",
        "b0ec8786315fd41e4da490aa88cf7868f554ef7ea2873b435ce971d02961c1a9",
    ),
    (
        "macos",
        "aarch64",
        "https://bin.ngrok.com/a/msmi2kd3cjc/ngrok-v3-3.39.13-darwin-arm64.zip",
        "514967480546b968e87e9ec47efd513ce5012e11000957f9696a05c73b05b908",
    ),
];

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
    let (url, sha256) = ngrok_download(std::env::consts::OS, std::env::consts::ARCH)?;
    let archive = install_dir.join("ngrok-download.zip");

    let client = crate::download::client("CHAMP HTTPS tunnel installer")?;
    // Checked against the pinned SHA-256 before anything is unpacked: the
    // binary also receives the user's ngrok authtoken.
    crate::download::download_verified(
        &client,
        url,
        &archive,
        "ngrok",
        &crate::download::Expected {
            sha256: Some(sha256),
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
            "version={NGROK_VERSION}\ninstalled_at={:?}\n",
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

/// The ngrok to run: CHAMP's own copy when it is the pinned, verified
/// release, else one the user placed in the runtime folder or on PATH. A
/// CHAMP copy from an older version (including the unverified `v3-stable`
/// downloads of earlier releases) is not returned, so it gets replaced.
pub(super) fn detect_ngrok(runtime_dir: &Path) -> Option<PathBuf> {
    let [managed, others @ ..] = runtime_ngrok_paths(runtime_dir);
    let managed_is_current = crate::runtime::downloader::read_marker_version(
        &crate::runtime::layout::marker_path(runtime_dir, "ngrok"),
    )
    .is_some_and(|version| version == NGROK_VERSION);
    if managed.exists() && managed_is_current {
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

/// The pinned archive URL and SHA-256 for `os`/`arch`
/// (`std::env::consts` values).
pub(super) fn ngrok_download(os: &str, arch: &str) -> Result<(&'static str, &'static str), String> {
    NGROK_DOWNLOADS
        .iter()
        .find(|(download_os, download_arch, _, _)| *download_os == os && *download_arch == arch)
        .map(|(_, _, url, sha256)| (*url, *sha256))
        .ok_or_else(|| format!("Automatic HTTPS tunnel runtime is not available for {os}/{arch}"))
}

pub(super) fn ngrok_executable_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "ngrok.exe"
    } else {
        "ngrok"
    }
}

pub(super) fn extract_ngrok_zip(archive_path: &Path, target: &Path) -> Result<(), String> {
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
