use super::catalog::{download_for, system_install_hint, ArchiveFormat};
use super::install::{find_binary, relative_path, swap_in, unpack_into_staging, MARKER_FILE};
use crate::archive::extract_tar_gz;

fn extract_zip(archive: &Path, dest: &Path) -> Result<(), String> {
    crate::archive::extract_zip(archive, dest, |_| false)
}
use super::runtime::{self, port_is_free, LaunchPlan};
use super::*;
use crate::config::AppSettings;
use std::fs::{self, File};
use std::io::Write;
use std::net::TcpListener;
use std::path::Path;

const PLATFORMS: [(&str, &str); 6] = [
    ("windows", "x86_64"),
    ("windows", "aarch64"),
    ("linux", "x86_64"),
    ("linux", "aarch64"),
    ("macos", "x86_64"),
    ("macos", "aarch64"),
];

fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
    let file = File::create(path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    for (name, body) in entries {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body).unwrap();
    }
    zip.finish().unwrap();
}

// --- catalog ---------------------------------------------------------------

/// Release files as upstream publishes them, tricky neighbours included:
/// other platforms and arches, enterprise builds, unversioned `-latest`
/// copies, checksum lists, packages, and a file left from an older version.
fn release_files(kind: AddonKind) -> (&'static str, Vec<&'static str>) {
    match kind {
        AddonKind::Redis => (
            "8.10.3",
            vec![
                "Redis-8.10.3-Windows-x64-cygwin.zip",
                "Redis-8.10.3-Windows-x64-cygwin-with-Service.zip",
                "Redis-8.10.3-Windows-x64-msys2.zip",
                "Redis-8.10.3-Windows-x64-msys2-with-Service.zip",
                "Redis-8.10.3-Windows-x64-msys2.zip.sha256",
                "Redis-8.10.2-Windows-x64-msys2.zip",
                "sha256sums.txt",
            ],
        ),
        AddonKind::Mailpit => (
            "1.34.0",
            vec![
                "checksums.txt",
                "mailpit-darwin-amd64.tar.gz",
                "mailpit-darwin-arm64.tar.gz",
                "mailpit-linux-386.tar.gz",
                "mailpit-linux-amd64.tar.gz",
                "mailpit-linux-amd64.tar.gz.sbom.json",
                "mailpit-linux-arm.tar.gz",
                "mailpit-linux-arm64.tar.gz",
                "mailpit-windows-386.zip",
                "mailpit-windows-amd64.zip",
                "mailpit-windows-arm64.zip",
                "mailpit_1.34.0_linux_amd64.deb",
                "mailpit_1.34.0_linux_amd64.rpm",
            ],
        ),
        AddonKind::Meilisearch => (
            "1.57.0",
            vec![
                "meilisearch-enterprise-linux-aarch64",
                "meilisearch-enterprise-linux-amd64",
                "meilisearch-enterprise-macos-amd64",
                "meilisearch-enterprise-macos-apple-silicon",
                "meilisearch-enterprise-windows-amd64.exe",
                "meilisearch-linux-aarch64",
                "meilisearch-linux-amd64",
                "meilisearch-macos-amd64",
                "meilisearch-macos-apple-silicon",
                "meilisearch-openapi.json",
                "meilisearch-windows-amd64.exe",
                "meilisearch.deb",
            ],
        ),
        AddonKind::Centrifugo => (
            "6.10.4",
            vec![
                "centrifugo_6.10.3_windows_amd64.zip",
                "centrifugo_6.10.4_checksums.txt",
                "centrifugo_6.10.4_darwin_amd64.tar.gz",
                "centrifugo_6.10.4_darwin_arm64.tar.gz",
                "centrifugo_6.10.4_freebsd_amd64.tar.gz",
                "centrifugo_6.10.4_linux_386.tar.gz",
                "centrifugo_6.10.4_linux_amd64.deb",
                "centrifugo_6.10.4_linux_amd64.rpm",
                "centrifugo_6.10.4_linux_amd64.tar.gz",
                "centrifugo_6.10.4_linux_arm64.tar.gz",
                "centrifugo_6.10.4_linux_armv6.tar.gz",
                "centrifugo_6.10.4_windows_386.zip",
                "centrifugo_6.10.4_windows_amd64.zip",
                "centrifugo_6.10.4_windows_arm64.zip",
            ],
        ),
        AddonKind::Rustfs => (
            "1.0.6",
            vec![
                "rustfs-1.0.6.sha256sums.txt",
                "rustfs-1.0.6.x86_64.rpm",
                "rustfs-linux-aarch64-gnu-latest.zip",
                "rustfs-linux-aarch64-gnu-v1.0.6.zip",
                "rustfs-linux-aarch64-musl-latest.zip",
                "rustfs-linux-aarch64-musl-v1.0.6.zip",
                "rustfs-linux-x86_64-gnu-v1.0.6.zip",
                "rustfs-linux-x86_64-musl-latest.zip",
                "rustfs-linux-x86_64-musl-v1.0.6.zip",
                "rustfs-linux-x86_64-musl-v1.0.6.zip.sha256",
                "rustfs-macos-aarch64-latest.zip",
                "rustfs-macos-aarch64-v1.0.6.zip",
                "rustfs-windows-x86_64-latest.zip",
                "rustfs-windows-x86_64-v1.0.6.zip",
                "rustfs_1.0.6_amd64.deb",
            ],
        ),
    }
}

/// The file each platform must take from `release_files`, `None` where
/// CHAMP has no portable build. Windows on ARM runs x64 builds through
/// emulation unless upstream ships an ARM one (Mailpit).
fn expected_file(kind: AddonKind, os: &str, arch: &str) -> Option<&'static str> {
    Some(match (kind, os, arch) {
        (AddonKind::Redis, "windows", _) => "Redis-8.10.3-Windows-x64-msys2.zip",
        (AddonKind::Redis, _, _) => return None,
        (AddonKind::Mailpit, "windows", "x86_64") => "mailpit-windows-amd64.zip",
        (AddonKind::Mailpit, "windows", _) => "mailpit-windows-arm64.zip",
        (AddonKind::Mailpit, "linux", "x86_64") => "mailpit-linux-amd64.tar.gz",
        (AddonKind::Mailpit, "linux", _) => "mailpit-linux-arm64.tar.gz",
        (AddonKind::Mailpit, "macos", "x86_64") => "mailpit-darwin-amd64.tar.gz",
        (AddonKind::Mailpit, "macos", _) => "mailpit-darwin-arm64.tar.gz",
        (AddonKind::Meilisearch, "windows", _) => "meilisearch-windows-amd64.exe",
        (AddonKind::Meilisearch, "linux", "x86_64") => "meilisearch-linux-amd64",
        (AddonKind::Meilisearch, "linux", _) => "meilisearch-linux-aarch64",
        (AddonKind::Meilisearch, "macos", "x86_64") => "meilisearch-macos-amd64",
        (AddonKind::Meilisearch, "macos", _) => "meilisearch-macos-apple-silicon",
        (AddonKind::Centrifugo, "windows", _) => "centrifugo_6.10.4_windows_amd64.zip",
        (AddonKind::Centrifugo, "linux", "x86_64") => "centrifugo_6.10.4_linux_amd64.tar.gz",
        (AddonKind::Centrifugo, "linux", _) => "centrifugo_6.10.4_linux_arm64.tar.gz",
        (AddonKind::Centrifugo, "macos", "x86_64") => "centrifugo_6.10.4_darwin_amd64.tar.gz",
        (AddonKind::Centrifugo, "macos", _) => "centrifugo_6.10.4_darwin_arm64.tar.gz",
        (AddonKind::Rustfs, "windows", _) => "rustfs-windows-x86_64-v1.0.6.zip",
        (AddonKind::Rustfs, "linux", "x86_64") => "rustfs-linux-x86_64-musl-v1.0.6.zip",
        (AddonKind::Rustfs, "linux", _) => "rustfs-linux-aarch64-musl-v1.0.6.zip",
        (AddonKind::Rustfs, "macos", "x86_64") => return None,
        (AddonKind::Rustfs, "macos", _) => "rustfs-macos-aarch64-v1.0.6.zip",
        _ => return None,
    })
}

#[test]
fn every_platform_takes_exactly_its_own_release_file() {
    for kind in ALL_ADDONS {
        let (version, files) = release_files(kind);
        for (os, arch) in PLATFORMS {
            let picked: Vec<&str> = match download_for(kind, os, arch) {
                Some(download) => files
                    .iter()
                    .copied()
                    .filter(|name| download.matches(name, version))
                    .collect(),
                None => Vec::new(),
            };
            let expected: Vec<&str> = expected_file(kind, os, arch).into_iter().collect();
            assert_eq!(picked, expected, "{kind:?} {os}/{arch}");
        }
    }
}

#[test]
fn the_catalog_names_no_version_url_or_checksum() {
    for kind in ALL_ADDONS {
        for (os, arch) in PLATFORMS {
            let Some(download) = download_for(kind, os, arch) else {
                continue;
            };
            assert!(!download.owner.is_empty() && !download.repo.is_empty());
            for text in [
                download.owner,
                download.repo,
                download.asset,
                download.binary,
            ] {
                assert!(!text.contains('/') && !text.contains(':'), "{text}");
                assert!(!install::is_sha256(text), "{text}");
            }
            // A version only ever comes from the release, never the catalog.
            let digits_outside_placeholder = download
                .asset
                .replace("{version}", "")
                .replace("amd64", "")
                .replace("arm64", "")
                .replace("x86_64", "")
                .replace("aarch64", "")
                .replace("x64", "")
                .replace("msys2", "");
            assert!(
                !digits_outside_placeholder.contains(|c: char| c.is_ascii_digit()),
                "{kind:?} {os}/{arch} pins something: {}",
                download.asset
            );
            // A bare file name, found wherever the archive puts it.
            let binary = relative_path(download.binary).expect("safe binary name");
            assert_eq!(binary.components().count(), 1);
            assert_eq!(os == "windows", download.binary.ends_with(".exe"));
            let zip = download.asset.ends_with(".zip");
            let tar_gz = download.asset.ends_with(".tar.gz");
            assert_eq!(zip, download.format == ArchiveFormat::Zip, "{kind:?}");
            assert_eq!(tar_gz, download.format == ArchiveFormat::TarGz, "{kind:?}");
        }
    }
}

#[test]
fn tags_that_are_not_versions_never_match() {
    let download = download_for(AddonKind::Rustfs, "windows", "x86_64").unwrap();
    assert!(download.matches("rustfs-windows-x86_64-v1.0.6.zip", "1.0.6"));
    for tag in ["latest", "nightly", "", "v1.0.6", "1.0.6/../x"] {
        let name = download.asset.replace("{version}", tag);
        assert!(!download.matches(&name, tag), "{tag:?}");
    }
    let centrifugo = download_for(AddonKind::Centrifugo, "linux", "x86_64").unwrap();
    // The file must belong to the release it is listed under.
    assert!(!centrifugo.matches("centrifugo_6.10.3_linux_amd64.tar.gz", "6.10.4"));
}

#[test]
fn redis_downloads_only_on_windows_and_arm_windows_uses_x64_builds() {
    for (os, arch) in PLATFORMS {
        let windows = os == "windows";
        assert_eq!(download_for(AddonKind::Redis, os, arch).is_some(), windows);
        if !windows {
            assert!(system_install_hint(AddonKind::Redis, os).is_some());
        }
    }
    for kind in [
        AddonKind::Redis,
        AddonKind::Meilisearch,
        AddonKind::Centrifugo,
        AddonKind::Rustfs,
    ] {
        assert_eq!(
            download_for(kind, "windows", "aarch64"),
            download_for(kind, "windows", "x86_64")
        );
    }
}

#[test]
fn a_bare_executable_download_is_installed_as_the_binary() {
    let dir = tempfile::tempdir().unwrap();
    let download = dir.path().join("meilisearch.part");
    fs::write(&download, b"fake server").unwrap();
    let staging = dir.path().join("staging");

    let relative = unpack_into_staging(
        AddonKind::Meilisearch,
        &download,
        ArchiveFormat::Binary,
        &staging,
        "meilisearch.exe",
        "1.57.0",
    )
    .unwrap();

    assert_eq!(relative, Path::new("meilisearch.exe"));
    assert_eq!(
        fs::read(staging.join("meilisearch.exe")).unwrap(),
        b"fake server"
    );
    assert!(staging.join(MARKER_FILE).is_file());
}

#[test]
fn unknown_platforms_have_nothing_to_download() {
    for kind in ALL_ADDONS {
        assert!(download_for(kind, "freebsd", "x86_64").is_none());
        assert!(download_for(kind, "windows", "x86").is_none());
    }
}

/// An asset as `upstream::github_release_asset` returns it.
fn release_asset(sha256: &str) -> crate::upstream::ReleaseAsset {
    crate::upstream::ReleaseAsset {
        version: "1.34.0".to_string(),
        name: "mailpit-windows-amd64.zip".to_string(),
        // Never reached: the checksum is checked first.
        url: "https://example.invalid/mailpit-windows-amd64.zip".to_string(),
        sha256: sha256.to_string(),
    }
}

#[tokio::test]
async fn nothing_installs_without_a_sha256() {
    let download = download_for(AddonKind::Mailpit, "windows", "x86_64").unwrap();
    for sha256 in ["", "abc", &"z".repeat(64), &"a".repeat(63)] {
        let dir = tempfile::tempdir().unwrap();
        let error = install::install(
            AddonKind::Mailpit,
            download,
            &release_asset(sha256),
            dir.path(),
            |_| {},
        )
        .await
        .unwrap_err();
        assert!(error.contains("SHA-256"), "{error}");
        assert!(
            !install::addons_runtime_dir(dir.path()).exists(),
            "nothing may be written before the checksum is known"
        );
    }
}

#[test]
fn addon_kind_serializes_as_its_key() {
    for kind in ALL_ADDONS {
        assert_eq!(
            serde_json::to_string(&kind).unwrap(),
            format!("\"{}\"", kind.key())
        );
        let back: AddonKind = serde_json::from_str(&format!("\"{}\"", kind.key())).unwrap();
        assert_eq!(back, kind);
    }
    assert!(serde_json::from_str::<AddonKind>("\"mongodb\"").is_err());
}

// --- install ---------------------------------------------------------------

#[test]
fn relative_path_refuses_escapes() {
    assert!(relative_path("a/b.exe").is_some());
    for bad in ["", "../x", "a/../x", "/abs", "a//b", "a\\b", "C:/x", "./x"] {
        assert!(relative_path(bad).is_none(), "{bad:?} must be refused");
    }
}

#[test]
fn unpack_writes_the_marker_last_and_finds_the_binary() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("a.zip");
    // Laid out like the Redis build: the folder name carries the version.
    write_zip(
        &archive,
        &[
            ("Redis-9.0.1-Windows-x64-msys2/redis-server.exe", b"MZ"),
            ("Redis-9.0.1-Windows-x64-msys2/redis-cli.exe", b"MZ"),
            ("Redis-9.0.1-Windows-x64-msys2/README", b"hi"),
        ],
    );
    let staging = dir.path().join("staging");

    let relative = unpack_into_staging(
        AddonKind::Redis,
        &archive,
        ArchiveFormat::Zip,
        &staging,
        "redis-server.exe",
        "9.0.1",
    )
    .unwrap();

    assert_eq!(
        relative,
        Path::new("Redis-9.0.1-Windows-x64-msys2").join("redis-server.exe")
    );
    let marker = fs::read_to_string(staging.join(MARKER_FILE)).unwrap();
    assert!(marker.starts_with("version=9.0.1\n"), "{marker}");
    assert!(
        marker.contains("\nbinary=Redis-9.0.1-Windows-x64-msys2/redis-server.exe\n"),
        "{marker}"
    );
}

#[test]
fn unpack_refuses_a_binary_path_instead_of_a_name() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("a.zip");
    write_zip(&archive, &[("pkg/server.exe", b"MZ")]);
    for bad in ["pkg/server.exe", "../server.exe", ""] {
        let error = unpack_into_staging(
            AddonKind::Redis,
            &archive,
            ArchiveFormat::Zip,
            &dir.path().join("staging"),
            bad,
            "1",
        )
        .unwrap_err();
        assert!(error.contains("binary name"), "{bad:?}: {error}");
    }
}

#[test]
fn binary_search_is_shallowest_first_and_bounded() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("b/deeper")).unwrap();
    fs::create_dir_all(root.join("a")).unwrap();
    fs::write(root.join("b/deeper/mailpit"), b"x").unwrap();
    fs::write(root.join("a/mailpit"), b"x").unwrap();
    // A folder with the binary's name is not the binary.
    fs::create_dir_all(root.join("mailpit.exe")).unwrap();
    assert_eq!(
        find_binary(root, "mailpit"),
        Some(Path::new("a").join("mailpit"))
    );
    assert_eq!(find_binary(root, "mailpit.exe"), None);

    let deep = root.join("1/2/3/4");
    fs::create_dir_all(&deep).unwrap();
    fs::write(deep.join("rustfs"), b"x").unwrap();
    assert_eq!(
        find_binary(root, "rustfs"),
        None,
        "too deep to be the binary"
    );
    fs::write(root.join("1/2/3/rustfs"), b"x").unwrap();
    assert_eq!(
        find_binary(root, "rustfs"),
        Some(Path::new("1").join("2").join("3").join("rustfs"))
    );
}

#[test]
fn unpack_fails_when_the_binary_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("a.zip");
    write_zip(&archive, &[("other.exe", b"MZ")]);
    let staging = dir.path().join("staging");

    let error = unpack_into_staging(
        AddonKind::Redis,
        &archive,
        ArchiveFormat::Zip,
        &staging,
        "redis-server.exe",
        "1",
    )
    .unwrap_err();
    assert!(
        error.contains("not found in the downloaded archive"),
        "{error}"
    );
    assert!(!staging.join(MARKER_FILE).exists());
}

#[test]
fn zip_slip_entries_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("evil.zip");
    write_zip(&archive, &[("../escaped.txt", b"x")]);
    let dest = dir.path().join("dest");
    fs::create_dir_all(&dest).unwrap();

    assert!(extract_zip(&archive, &dest).is_err());
    assert!(!dir.path().join("escaped.txt").exists());
}

#[test]
fn a_corrupt_archive_is_an_error_not_a_panic() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("broken.zip");
    fs::write(&archive, b"<html>not a zip</html>").unwrap();
    assert!(extract_zip(&archive, dir.path()).is_err());

    let tarball = dir.path().join("broken.tar.gz");
    fs::write(&tarball, b"not gzip").unwrap();
    assert!(extract_tar_gz(&tarball, dir.path()).is_err());
}

#[test]
fn tar_gz_archives_unpack() {
    let dir = tempfile::tempdir().unwrap();
    let tarball = dir.path().join("mailpit.tar.gz");
    {
        let encoder =
            flate2::write::GzEncoder::new(File::create(&tarball).unwrap(), Default::default());
        let mut builder = tar::Builder::new(encoder);
        let body = b"#!/bin/sh\n";
        let mut header = tar::Header::new_gnu();
        header.set_size(body.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, "mailpit", &body[..])
            .unwrap();
        builder.into_inner().unwrap().finish().unwrap();
    }
    let staging = dir.path().join("staging");
    unpack_into_staging(
        AddonKind::Mailpit,
        &tarball,
        ArchiveFormat::TarGz,
        &staging,
        "mailpit",
        "1.34.0",
    )
    .unwrap();
    assert!(staging.join("mailpit").is_file());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(staging.join("mailpit"))
            .unwrap()
            .permissions()
            .mode();
        assert_ne!(mode & 0o111, 0, "the binary must be executable");
    }
}

#[test]
fn swap_in_replaces_an_existing_install() {
    let dir = tempfile::tempdir().unwrap();
    let final_dir = dir.path().join("redis");
    let staging = dir.path().join(".redis-staging");
    fs::create_dir_all(&final_dir).unwrap();
    fs::write(final_dir.join("old.txt"), "old").unwrap();
    fs::create_dir_all(&staging).unwrap();
    fs::write(staging.join("new.txt"), "new").unwrap();

    swap_in(&staging, &final_dir).unwrap();

    assert!(final_dir.join("new.txt").exists());
    assert!(!final_dir.join("old.txt").exists());
    assert!(!staging.exists());
    assert!(!dir.path().join(".redis-old").exists());
}

#[test]
fn swap_in_keeps_the_old_install_when_the_new_one_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let final_dir = dir.path().join("redis");
    fs::create_dir_all(&final_dir).unwrap();
    fs::write(final_dir.join("old.txt"), "old").unwrap();

    assert!(swap_in(&dir.path().join("missing-staging"), &final_dir).is_err());
    assert!(
        final_dir.join("old.txt").exists(),
        "a failed install must not remove the working one"
    );
}

#[test]
fn an_install_folder_without_a_marker_does_not_count() {
    let dir = tempfile::tempdir().unwrap();
    let runtime_dir = dir.path();
    let download = download_for(AddonKind::Mailpit, "windows", "x86_64").unwrap();
    let addon_dir = install::install_dir(runtime_dir, AddonKind::Mailpit);
    fs::create_dir_all(&addon_dir).unwrap();
    fs::write(addon_dir.join("mailpit.exe"), b"MZ").unwrap();

    assert!(install::installed_binary(runtime_dir, AddonKind::Mailpit, &download).is_none());

    // A marker from before CHAMP recorded the binary: found by searching.
    fs::write(addon_dir.join(MARKER_FILE), "version=1.34.0\n").unwrap();
    assert_eq!(
        install::installed_binary(runtime_dir, AddonKind::Mailpit, &download),
        Some(addon_dir.join("mailpit.exe"))
    );
    assert_eq!(
        install::installed_version(runtime_dir, AddonKind::Mailpit).as_deref(),
        Some("1.34.0")
    );
}

#[test]
fn the_recorded_binary_is_used_only_when_it_is_safe_and_present() {
    let dir = tempfile::tempdir().unwrap();
    let runtime_dir = dir.path();
    let download = download_for(AddonKind::Redis, "windows", "x86_64").unwrap();
    let addon_dir = install::install_dir(runtime_dir, AddonKind::Redis);
    let nested = addon_dir.join("Redis-9.0.1-Windows-x64-msys2");
    fs::create_dir_all(&nested).unwrap();
    fs::write(nested.join("redis-server.exe"), b"MZ").unwrap();

    fs::write(
        addon_dir.join(MARKER_FILE),
        "version=9.0.1\nbinary=Redis-9.0.1-Windows-x64-msys2/redis-server.exe\n",
    )
    .unwrap();
    assert_eq!(
        install::installed_binary(runtime_dir, AddonKind::Redis, &download),
        Some(nested.join("redis-server.exe"))
    );

    // An escaping or stale entry falls back to the bounded search.
    for recorded in [
        "../../evil/redis-server.exe",
        "gone/redis-server.exe",
        "x/README",
    ] {
        fs::write(
            addon_dir.join(MARKER_FILE),
            format!("version=9.0.1\nbinary={recorded}\n"),
        )
        .unwrap();
        assert_eq!(
            install::installed_binary(runtime_dir, AddonKind::Redis, &download),
            Some(nested.join("redis-server.exe")),
            "{recorded}"
        );
    }
}

#[test]
fn only_one_install_per_addon_at_a_time() {
    // The only non-ignored test that takes an install guard, so it owns them.
    let first = InstallGuard::acquire(AddonKind::Redis).expect("first install");
    assert!(InstallGuard::acquire(AddonKind::Redis).is_none());
    assert!(is_installing(AddonKind::Redis));
    drop(first);
    assert!(!is_installing(AddonKind::Redis));
    assert!(InstallGuard::acquire(AddonKind::Redis).is_some());
}

// --- spec ------------------------------------------------------------------

#[test]
fn every_kind_has_one_spec_with_unique_ports() {
    for kind in ALL_ADDONS {
        let spec = spec::spec(kind);
        assert_eq!(spec.kind, kind);
        assert_eq!(AddonKind::from_key(spec.key), Some(kind));
        assert!(!spec.ports.is_empty());
        if let Some(role) = spec.web_role {
            assert!(spec.ports.iter().any(|port| port.role == role), "{kind:?}");
        }
    }
    let defaults: Vec<u16> = SPECS
        .iter()
        .flat_map(|spec| spec.ports.iter().map(|port| port.default))
        .collect();
    let unique: HashSet<u16> = defaults.iter().copied().collect();
    assert_eq!(unique.len(), defaults.len(), "default ports must not clash");
}

// --- settings --------------------------------------------------------------

#[test]
fn settings_from_before_addons_load_with_defaults() {
    let old = r#"{"web_port":8080,"php_port":9000,"mysql_port":3306}"#;
    let settings: AppSettings = serde_json::from_str(old).unwrap();
    assert_eq!(settings.addons, AddonSettings::default());
    assert_eq!(
        ports_for(AddonKind::Mailpit, &settings.addons),
        vec![1025, 8025]
    );
}

#[test]
fn flat_pre_1_5_settings_migrate_and_save_in_the_new_shape() {
    let old = r#"{"web_port":8080,"php_port":9000,"mysql_port":3306,"addons":{
        "redis_enabled":true,"redis_port":6390,
        "mailpit_enabled":false,"mailpit_smtp_port":1026,"mailpit_web_port":8026,
        "meilisearch_enabled":true}}"#;
    let settings: AppSettings = serde_json::from_str(old).unwrap();
    let addons = &settings.addons;
    assert!(addons.enabled("redis"));
    assert_eq!(ports_for(AddonKind::Redis, addons), vec![6390]);
    assert!(!addons.enabled("mailpit"));
    assert_eq!(ports_for(AddonKind::Mailpit, addons), vec![1026, 8026]);
    assert!(addons.enabled("meilisearch"));
    assert_eq!(ports_for(AddonKind::Meilisearch, addons), vec![7700]);

    let saved = serde_json::to_string(&settings).unwrap();
    assert!(!saved.contains("redis_port"), "{saved}");
    let reloaded: AppSettings = serde_json::from_str(&saved).unwrap();
    assert_eq!(
        reloaded.addons, settings.addons,
        "round trip must keep every port"
    );
}

#[test]
fn the_new_shape_wins_over_stray_flat_keys() {
    let mixed = r#"{"web_port":8080,"php_port":9000,"mysql_port":3306,"addons":{
        "redis_port":6390,"services":{"redis":{"enabled":true,"ports":{"main":6400}}}}}"#;
    let settings: AppSettings = serde_json::from_str(mixed).unwrap();
    assert_eq!(ports_for(AddonKind::Redis, &settings.addons), vec![6400]);
}

#[test]
fn settings_that_still_name_memcached_load() {
    // Written by versions that offered Memcached; the keys are now ignored.
    let old = r#"{"web_port":8080,"php_port":9000,"mysql_port":3306,"addons":{"redis_enabled":true,"memcached_enabled":true,"memcached_port":11211}}"#;
    let settings: AppSettings = serde_json::from_str(old).unwrap();
    assert!(settings.addons.enabled("redis"));
    let saved = serde_json::to_string(&settings).unwrap();
    assert!(!saved.contains("memcached"), "{saved}");
}

#[test]
fn disabled_addons_never_block_saving_other_settings() {
    // The web server moved onto Mailpit's default port, but Mailpit is off.
    let mut settings = AppSettings {
        web_port: 8025,
        ..Default::default()
    };
    assert!(settings.validate().is_ok());

    settings.addons.set_enabled("mailpit", true);
    let errors = settings.validate().unwrap_err();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("Mailpit web") && e.contains("HTTP/Web")),
        "{errors:?}"
    );
}

#[test]
fn apply_change_validates_ports() {
    let mut settings = AppSettings::default();
    let redis = AddonId::Builtin(AddonKind::Redis);
    let mailpit = AddonId::Builtin(AddonKind::Mailpit);

    let low = AddonChange {
        port: Some(80),
        ..Default::default()
    };
    assert!(apply_change(&mut settings, &redis, &low)
        .unwrap_err()
        .contains("administrator"));

    let web_on_redis = AddonChange {
        web_port: Some(9999),
        ..Default::default()
    };
    assert!(apply_change(&mut settings, &redis, &web_on_redis).is_err());

    let clash = AddonChange {
        enabled: Some(true),
        port: Some(settings.mysql_port.max(1024)),
        ..Default::default()
    };
    // 3306 is above 1024, so this reaches the duplicate check.
    let error = apply_change(&mut settings, &redis, &clash).unwrap_err();
    assert!(
        error.contains("Redis") && error.contains("MySQL"),
        "{error}"
    );
    assert!(
        !settings.addons.enabled("redis"),
        "a refused change saves nothing"
    );

    let smtp_equals_web = AddonChange {
        enabled: Some(true),
        port: Some(8025),
        ..Default::default()
    };
    assert!(apply_change(&mut settings, &mailpit, &smtp_equals_web).is_err());

    let ok = AddonChange {
        enabled: Some(true),
        port: Some(6380),
        ..Default::default()
    };
    apply_change(&mut settings, &redis, &ok).unwrap();
    assert!(settings.addons.enabled("redis"));
    assert_eq!(ports_for(AddonKind::Redis, &settings.addons), vec![6380]);
}

// --- custom add-ons ----------------------------------------------------------

fn custom_addon(command: &Path) -> CustomAddon {
    CustomAddon {
        id: "valkey".to_string(),
        name: "Valkey".to_string(),
        command: command.to_string_lossy().to_string(),
        args: vec![
            "--port".to_string(),
            "{port}".to_string(),
            "--dir".to_string(),
            "{data_dir}".to_string(),
        ],
        port: 6500,
        web: false,
        enabled: true,
    }
}

#[test]
fn custom_addons_are_validated() {
    let dir = tempfile::tempdir().unwrap();
    let binary = dir.path().join("valkey-server.exe");
    fs::write(&binary, b"MZ").unwrap();
    let good = custom_addon(&binary);
    assert!(custom::validate(&good).is_ok());

    for (bad, why) in [
        (
            CustomAddon {
                id: "Valkey".into(),
                ..good.clone()
            },
            "uppercase id",
        ),
        (
            CustomAddon {
                id: "redis".into(),
                ..good.clone()
            },
            "built-in id",
        ),
        (
            CustomAddon {
                id: "a-".into(),
                ..good.clone()
            },
            "trailing hyphen",
        ),
        (
            CustomAddon {
                name: " ".into(),
                ..good.clone()
            },
            "empty name",
        ),
        (
            CustomAddon {
                port: 80,
                ..good.clone()
            },
            "privileged port",
        ),
        (
            CustomAddon {
                command: "valkey-server".into(),
                ..good.clone()
            },
            "relative command",
        ),
        (
            CustomAddon {
                command: dir.path().join("missing.exe").to_string_lossy().to_string(),
                ..good.clone()
            },
            "missing binary",
        ),
    ] {
        assert!(custom::validate(&bad).is_err(), "{why} must be refused");
    }
}

#[test]
fn custom_addons_join_validation_env_and_args() {
    let dir = tempfile::tempdir().unwrap();
    let binary = dir.path().join("valkey-server.exe");
    fs::write(&binary, b"MZ").unwrap();
    let mut settings = AppSettings::default();

    let clash = CustomAddon {
        port: settings.mysql_port,
        ..custom_addon(&binary)
    };
    assert!(custom::upsert(&mut settings, clash)
        .unwrap_err()
        .contains("MySQL"));
    assert!(
        settings.addons.custom.is_empty(),
        "a refused add-on is not saved"
    );

    custom::upsert(&mut settings, custom_addon(&binary)).unwrap();
    // Saving the same id again replaces it.
    custom::upsert(
        &mut settings,
        CustomAddon {
            port: 6501,
            ..custom_addon(&binary)
        },
    )
    .unwrap();
    assert_eq!(settings.addons.custom.len(), 1);
    assert_eq!(settings.addons.custom[0].port, 6501);

    let pairs = env_pairs(&settings.addons);
    assert!(pairs.contains(&("CHAMP_VALKEY_PORT".to_string(), "6501".to_string())));
    assert!(enabled_ports(&settings.addons).contains(&("Valkey".to_string(), 6501)));

    let data = dir.path().join("data");
    let args = custom::expand_args(&settings.addons.custom[0], &data);
    assert_eq!(args[1], "6501");
    assert_eq!(args[3], data.as_os_str());
    assert_eq!(custom::env_prefix("my-s3"), "CHAMP_MY_S3");

    let id = AddonId::resolve("valkey", &settings.addons).unwrap();
    assert!(matches!(id, AddonId::Custom(_)));
    assert!(AddonId::resolve("nope", &settings.addons).is_err());
}

// --- PHP environment ----------------------------------------------------------

#[test]
fn env_pairs_cover_only_enabled_addons() {
    let mut settings = AddonSettings::default();
    assert!(env_pairs(&settings).is_empty());

    settings.set_enabled("redis", true);
    settings.set_port("redis", "main", 6390);
    settings.set_enabled("mailpit", true);
    let pairs = env_pairs(&settings);
    let has = |key: &str, value: &str| pairs.contains(&(key.to_string(), value.to_string()));
    assert!(has("CHAMP_REDIS_PORT", "6390"));
    assert!(has("CHAMP_REDIS_URL", "redis://127.0.0.1:6390"));
    assert!(has("CHAMP_MAILPIT_URL", "http://127.0.0.1:8025/"));
    assert!(!pairs.iter().any(|(key, _)| key.contains("MEILISEARCH")));

    settings.set_enabled("meilisearch", true);
    settings.set_port("meilisearch", "main", 7710);
    assert!(env_pairs(&settings).contains(&(
        "CHAMP_MEILISEARCH_HOST".to_string(),
        "http://127.0.0.1:7710".to_string()
    )));
}

#[test]
fn sendmail_command_is_shell_quoted_and_refuses_quotes() {
    let path =
        Path::new("/Users/me/Library/Application Support/CHAMP/runtime/addons/mailpit/mailpit");
    assert_eq!(
        sendmail_command(path, 1026).unwrap(),
        "'/Users/me/Library/Application Support/CHAMP/runtime/addons/mailpit/mailpit' sendmail -t -i -S 127.0.0.1:1026"
    );
    assert!(sendmail_command(Path::new("/tmp/it's/mailpit"), 1025).is_none());
    assert!(sendmail_command(Path::new("/tmp/a\"b/mailpit"), 1025).is_none());
}

// --- runtime ---------------------------------------------------------------

/// One test owns Redis's runtime entry; the map is process-wide. The live
/// test also uses Redis but only runs on its own with `--ignored`.
#[test]
fn start_reports_busy_ports_and_spawn_failures_then_stop_clears_them() {
    let dir = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let busy = listener.local_addr().unwrap().port();
    assert!(!port_is_free(busy));

    let plan = |port: u16| LaunchPlan {
        name: "Redis".to_string(),
        binary: dir.path().join("does-not-exist").join("redis-server.exe"),
        args: Vec::new(),
        data_dir: dir.path().join("data"),
        log_path: dir.path().join("redis.log"),
        ports: vec![port],
        stop: StopMethod::RedisShutdown,
        owned_binary: false,
        env: Vec::new(),
    };

    let error = runtime::start("redis", plan(busy)).unwrap_err();
    assert!(
        error.contains(&format!("port {busy} is already in use")),
        "{error}"
    );
    let (state, stored, _) = runtime::snapshot("redis");
    assert_eq!(state, ServiceState::Error);
    assert_eq!(stored.as_deref(), Some(error.as_str()));

    drop(listener);
    let error = runtime::start("redis", plan(busy)).unwrap_err();
    assert!(error.starts_with("Failed to start Redis"), "{error}");

    // Stop on an add-on that never ran succeeds and clears the error.
    runtime::stop("redis").unwrap();
    let (state, stored, _) = runtime::snapshot("redis");
    assert_eq!(state, ServiceState::Stopped);
    assert!(stored.is_none());

    // A repeated stop is harmless.
    runtime::stop("redis").unwrap();
}

fn launch_strings(kind: AddonKind, ports: &[u16]) -> Vec<String> {
    spec::launch_args(kind, ports, &std::env::temp_dir())
        .iter()
        .map(|arg| arg.to_string_lossy().to_string())
        .collect()
}

#[test]
fn centrifugo_and_rustfs_listen_only_on_loopback() {
    let config: serde_json::Value = serde_json::from_str(&spec::centrifugo_config(8010)).unwrap();
    assert_eq!(config["http_server"]["address"], "127.0.0.1");
    assert_eq!(config["http_server"]["port"], 8010);
    assert_eq!(config["admin"]["enabled"], true);
    // No token checks in dev mode, so only local pages may connect.
    let origins = config["client"]["allowed_origins"].as_array().unwrap();
    assert!(!origins.iter().any(|origin| origin == "*"));
    assert!(origins
        .iter()
        .any(|origin| origin == "http://*.localhost:*"));

    let dir = tempfile::tempdir().unwrap();
    spec::prepare(AddonKind::Centrifugo, &[8010], dir.path()).unwrap();
    assert!(dir.path().join("config.json").is_file());
    let args = launch_strings(AddonKind::Centrifugo, &[8010]);
    assert_eq!(args[0], "-c");

    let args = launch_strings(AddonKind::Rustfs, &[9100, 9101]);
    assert_eq!(args[0], "server");
    assert!(args
        .windows(2)
        .any(|w| w == ["--address", "127.0.0.1:9100"]));
    assert!(args
        .windows(2)
        .any(|w| w == ["--console-address", "127.0.0.1:9101"]));
    assert!(spec::launch_env(AddonKind::Rustfs).contains(&("RUSTFS_CHECK_UPDATE", "false")));

    let mut settings = AddonSettings::default();
    settings.set_enabled("rustfs", true);
    settings.set_enabled("centrifugo", true);
    let pairs = env_pairs(&settings);
    assert!(pairs.contains(&(
        "CHAMP_S3_ENDPOINT".to_string(),
        "http://127.0.0.1:9100".to_string()
    )));
    assert!(pairs.contains(&(
        "CHAMP_CENTRIFUGO_API_URL".to_string(),
        "http://127.0.0.1:8000/api".to_string()
    )));
}

#[test]
fn builtins_listen_only_on_loopback() {
    let args = launch_strings(AddonKind::Mailpit, &[1025, 8025]);
    assert!(args.windows(2).any(|w| w == ["--smtp", "127.0.0.1:1025"]));
    assert!(args.windows(2).any(|w| w == ["--listen", "127.0.0.1:8025"]));
    assert!(args.contains(&"--smtp-auth-accept-any".to_string()));

    let args = launch_strings(AddonKind::Redis, &[7000]);
    assert!(
        args.contains(&"127.0.0.1".to_string()),
        "Redis must bind loopback"
    );
    assert!(args.contains(&"7000".to_string()));

    let args = launch_strings(AddonKind::Meilisearch, &[7000]);
    assert!(args
        .windows(2)
        .any(|w| w == ["--http-addr", "127.0.0.1:7000"]));
    assert!(args.contains(&"--no-analytics".to_string()));
    assert!(args.windows(2).any(|w| w == ["--env", "development"]));
}

/// Looks up (but does not download) the newest release file of every add-on
/// for this platform, read-only GitHub metadata:
/// `cargo test --lib -- --ignored live_newest_addon_releases --nocapture`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "asks GitHub for release metadata"]
async fn live_newest_addon_releases_resolve_for_this_platform() {
    for kind in ALL_ADDONS {
        let Some(download) = super::catalog::current_download(kind) else {
            println!("{kind:?}: no portable build here (system install)");
            continue;
        };
        let asset = install::resolve_latest(&download)
            .await
            .unwrap_or_else(|e| panic!("{kind:?}: {e}"));
        println!(
            "{kind:?}: {} {} sha256={} {}",
            asset.version, asset.name, asset.sha256, asset.url
        );
        assert!(download.matches(&asset.name, &asset.version));
        assert!(install::is_sha256(&asset.sha256));
        assert!(
            asset.url.starts_with("https://github.com/"),
            "{}",
            asset.url
        );
    }
}

/// Downloads the newest real archive for this platform:
/// `cargo test -- --ignored live_mailpit`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "downloads Mailpit from GitHub"]
async fn live_mailpit_install_verifies_and_unpacks() {
    let download =
        super::catalog::current_download(AddonKind::Mailpit).expect("Mailpit downloads everywhere");
    let asset = install::resolve_latest(&download).await.expect("lookup");
    let dir = tempfile::tempdir().unwrap();
    let binary = install::install(AddonKind::Mailpit, download, &asset, dir.path(), |_| {})
        .await
        .expect("install");
    assert!(binary.is_file());
    assert_eq!(
        install::installed_version(dir.path(), AddonKind::Mailpit).as_deref(),
        Some(asset.version.as_str())
    );
}

// --- live end-to-end -------------------------------------------------------

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// Send `request` and read until `expect` appears (or the server stops talking).
fn talk(port: u16, request: &[u8], expect: &str) -> String {
    use std::io::Read;
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .unwrap();
    stream.write_all(request).unwrap();
    let mut reply = String::new();
    let mut buffer = [0_u8; 512];
    while !reply.contains(expect) {
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(read) => reply.push_str(&String::from_utf8_lossy(&buffer[..read])),
        }
    }
    reply
}

/// Speak just enough SMTP to deliver one message.
fn send_smtp(port: u16, subject: &str) {
    use std::io::{BufRead, BufReader};
    let stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .unwrap();
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut writer = stream;
    let mut expect = |code: &str| {
        // Multi-line replies use `250-`; the last line uses `250 `.
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            assert!(line.starts_with(code), "expected {code}, got {line:?}");
            if line.as_bytes().get(3) != Some(&b'-') {
                break;
            }
        }
    };
    expect("220");
    for (command, code) in [
        ("EHLO champ.test\r\n", "250"),
        ("MAIL FROM:<app@champ.test>\r\n", "250"),
        ("RCPT TO:<user@example.test>\r\n", "250"),
        ("DATA\r\n", "354"),
    ] {
        writer.write_all(command.as_bytes()).unwrap();
        expect(code);
    }
    writer
        .write_all(format!("Subject: {subject}\r\n\r\nHello from CHAMP.\r\n.\r\n").as_bytes())
        .unwrap();
    expect("250");
    writer.write_all(b"QUIT\r\n").unwrap();
}

async fn mailpit_total(web_port: u16) -> u64 {
    let body: serde_json::Value = reqwest::Client::builder()
        .no_proxy()
        .build()
        .unwrap()
        .get(format!("http://127.0.0.1:{web_port}/api/v1/messages"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    body["total"].as_u64().unwrap()
}

async fn install_for_test(kind: AddonKind, runtime_dir: &Path) -> Option<PathBuf> {
    match super::catalog::current_download(kind) {
        Some(download) => {
            let asset = install::resolve_latest(&download)
                .await
                .unwrap_or_else(|e| panic!("{kind:?} lookup failed: {e}"));
            Some(
                install::install(kind, download, &asset, runtime_dir, |_| {})
                    .await
                    .unwrap_or_else(|e| panic!("{kind:?} install failed: {e}")),
            )
        }
        None => install::system_binary(kind),
    }
}

/// Installs and runs the real servers, like the app does:
/// `cargo test --lib live_addons -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "downloads and runs Redis and Mailpit"]
async fn live_addons_start_serve_and_stop() {
    let dir = tempfile::tempdir().unwrap();
    let runtime_dir = dir.path().join("runtime");
    let logs = dir.path().join("logs");
    fs::create_dir_all(&logs).unwrap();

    let plan = |kind: AddonKind, binary: PathBuf, ports: Vec<u16>| {
        let data_dir = dir.path().join("addons").join(kind.key());
        LaunchPlan {
            name: kind.display_name().to_string(),
            binary,
            args: spec::launch_args(kind, &ports, &data_dir),
            data_dir,
            log_path: logs.join(format!("{}.log", kind.key())),
            ports,
            stop: spec::spec(kind).stop,
            owned_binary: true,
            env: Vec::new(),
        }
    };
    let run_blocking =
        |f: Box<dyn FnOnce() -> Result<(), String> + Send>| tokio::task::spawn_blocking(f);

    // Redis: PING, then a write that SHUTDOWN saves to disk.
    if let Some(binary) = install_for_test(AddonKind::Redis, &runtime_dir).await {
        let port = free_port();
        let launch = plan(AddonKind::Redis, binary, vec![port]);
        let data_dir = launch.data_dir.clone();
        run_blocking(Box::new(move || runtime::start("redis", launch)))
            .await
            .unwrap()
            .unwrap_or_else(|e| panic!("Redis start: {e}"));
        assert_eq!(runtime::snapshot("redis").0, ServiceState::Running);
        assert!(talk(port, b"PING\r\n", "PONG").contains("+PONG"));
        assert!(talk(port, b"SET champ ok\r\n", "OK").contains("+OK"));
        run_blocking(Box::new(|| runtime::stop("redis")))
            .await
            .unwrap()
            .unwrap();
        assert!(port_is_free(port), "Redis must release its port");
        assert!(
            data_dir.join("dump.rdb").is_file(),
            "graceful SHUTDOWN must save the data"
        );
        println!("Redis: PING/SET ok, saved on stop");
    } else {
        println!("Redis: skipped (no binary for this system)");
    }

    // Mailpit: an SMTP message lands in the inbox API, and PHP's mail()
    // reaches it through the same php.ini lines CHAMP writes.
    let binary = install_for_test(AddonKind::Mailpit, &runtime_dir)
        .await
        .expect("Mailpit is downloadable everywhere");
    let (smtp, web) = (free_port(), free_port());
    let launch = plan(AddonKind::Mailpit, binary.clone(), vec![smtp, web]);
    run_blocking(Box::new(move || runtime::start("mailpit", launch)))
        .await
        .unwrap()
        .unwrap_or_else(|e| panic!("Mailpit start: {e}"));
    send_smtp(smtp, "CHAMP SMTP test");
    assert_eq!(mailpit_total(web).await, 1);
    println!("Mailpit: SMTP message caught");

    if let Some(php) = installed_php() {
        let ini = dir.path().join("php-mail.ini");
        let route = PhpMailRoute {
            smtp_port: smtp,
            sendmail_path: if cfg!(windows) {
                None
            } else {
                sendmail_command(&binary, smtp)
            },
        };
        fs::write(&ini, format!("[PHP]\n{}", php_mail_ini(&route))).unwrap();
        let output = std::process::Command::new(&php)
            .arg("-n")
            .arg("-c")
            .arg(&ini)
            .arg("-r")
            .arg("exit(mail('user@example.test', 'CHAMP PHP test', 'Hello from mail()') ? 0 : 3);")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "mail() failed: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        assert_eq!(mailpit_total(web).await, 2);
        println!("Mailpit: PHP mail() caught ({})", php.display());
    } else {
        println!("Mailpit: PHP mail() check skipped (no CHAMP PHP installed)");
    }

    run_blocking(Box::new(|| runtime::stop("mailpit")))
        .await
        .unwrap()
        .unwrap();
    assert!(port_is_free(smtp) && port_is_free(web));
}

/// Downloads the real Meilisearch (about 350 MB), indexes a document, and
/// finds it: `cargo test --lib live_meilisearch -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "downloads and runs Meilisearch"]
async fn live_meilisearch_indexes_and_searches() {
    let dir = tempfile::tempdir().unwrap();
    let runtime_dir = dir.path().join("runtime");
    let binary = install_for_test(AddonKind::Meilisearch, &runtime_dir)
        .await
        .expect("Meilisearch is downloadable everywhere");
    let port = free_port();
    let data_dir = dir.path().join("addons").join("meilisearch");
    let launch = LaunchPlan {
        name: "Meilisearch".to_string(),
        binary,
        args: spec::launch_args(AddonKind::Meilisearch, &[port], &data_dir),
        data_dir,
        log_path: dir.path().join("meilisearch.log"),
        ports: vec![port],
        stop: StopMethod::Terminate,
        owned_binary: true,
        env: Vec::new(),
    };
    tokio::task::spawn_blocking(move || runtime::start("meilisearch", launch))
        .await
        .unwrap()
        .unwrap_or_else(|e| panic!("Meilisearch start: {e}"));

    let base = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::new();
    client
        .post(format!("{base}/indexes/books/documents"))
        .json(&serde_json::json!([{ "id": 1, "title": "Champions of PHP" }]))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();
    // Indexing is asynchronous; a typo still finds the document.
    let mut hits = 0;
    for _ in 0..50 {
        let body: serde_json::Value = client
            .get(format!("{base}/indexes/books/search?q=champoins"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        hits = body["hits"].as_array().map_or(0, Vec::len);
        if hits > 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    assert_eq!(hits, 1, "the indexed document must be found");
    println!("Meilisearch: indexed and found with a typo");

    tokio::task::spawn_blocking(|| runtime::stop("meilisearch"))
        .await
        .unwrap()
        .unwrap();
    assert!(port_is_free(port));
}

/// The ini lines `php_config::php_mail_lines` writes, for the live test.
fn php_mail_ini(route: &PhpMailRoute) -> String {
    let mut lines = format!(
        "SMTP = 127.0.0.1\nsmtp_port = {}\nsendmail_from = \"champ@localhost\"\n",
        route.smtp_port
    );
    if let Some(sendmail) = &route.sendmail_path {
        lines.push_str(&format!("sendmail_path = \"{sendmail}\"\n"));
    }
    lines
}

fn installed_php() -> Option<PathBuf> {
    let versions = get_app_data_paths().ok()?.runtime_dir.join("php_versions");
    let name = if cfg!(windows) { "php.exe" } else { "php" };
    fs::read_dir(versions)
        .ok()?
        .flatten()
        .map(|entry| entry.path().join(name))
        .find(|path| path.is_file())
}
