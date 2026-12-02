//! Where each optional service is published, and which release file to take.
//!
//! Nothing here names a version, URL, or checksum. At install time CHAMP asks
//! GitHub for the newest stable release with a file matching the platform's
//! asset name (`crate::upstream`), and installs it only after checking the
//! SHA-256 GitHub stores for that file. A file without one is never offered,
//! so an add-on is never installed unverified.
//!
//! Redis publishes no official Windows build; CHAMP uses the community build
//! most Windows stacks ship. On macOS and Linux CHAMP uses a `redis-server`
//! already installed by the system package manager. Mailpit and Meilisearch
//! publish official builds for every platform.

use super::AddonKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ArchiveFormat {
    Zip,
    TarGz,
    /// The download is the executable itself (Meilisearch).
    Binary,
}

/// Stands for the release version (without a leading `v`) in an asset name.
const VERSION: &str = "{version}";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct AddonDownload {
    /// GitHub `owner/repo` that publishes the releases.
    pub owner: &'static str,
    pub repo: &'static str,
    /// The release file for this platform; `{version}` stands for the
    /// release version. Only an exact match is taken, so enterprise builds,
    /// `-latest` copies, checksum lists, and other platforms never are.
    pub asset: &'static str,
    pub format: ArchiveFormat,
    /// File name of the server executable. Archives may nest it in a folder
    /// named after the version, so it is searched for after unpacking.
    pub binary: &'static str,
}

impl AddonDownload {
    /// Whether `name` is this platform's file of release `version`.
    pub fn matches(&self, name: &str, version: &str) -> bool {
        // Real versions start with a digit; this keeps tags such as `latest`
        // or `nightly` out even if they are published as stable releases.
        version.starts_with(|c: char| c.is_ascii_digit())
            && version
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+' | '_'))
            && name == self.asset.replace(VERSION, version)
    }
}

const fn github(
    owner: &'static str,
    repo: &'static str,
    asset: &'static str,
    format: ArchiveFormat,
    binary: &'static str,
) -> Option<AddonDownload> {
    Some(AddonDownload {
        owner,
        repo,
        asset,
        format,
        binary,
    })
}

fn redis_download(os: &str, arch: &str) -> Option<AddonDownload> {
    match (os, arch) {
        // Windows on ARM runs the x64 build through its built-in emulation.
        ("windows", "x86_64" | "aarch64") => github(
            "redis-windows",
            "redis-windows",
            "Redis-{version}-Windows-x64-msys2.zip",
            ArchiveFormat::Zip,
            "redis-server.exe",
        ),
        _ => None,
    }
}

fn mailpit_download(os: &str, arch: &str) -> Option<AddonDownload> {
    let (asset, format, binary) = match (os, arch) {
        ("windows", "x86_64") => (
            "mailpit-windows-amd64.zip",
            ArchiveFormat::Zip,
            "mailpit.exe",
        ),
        ("windows", "aarch64") => (
            "mailpit-windows-arm64.zip",
            ArchiveFormat::Zip,
            "mailpit.exe",
        ),
        ("linux", "x86_64") => (
            "mailpit-linux-amd64.tar.gz",
            ArchiveFormat::TarGz,
            "mailpit",
        ),
        ("linux", "aarch64") => (
            "mailpit-linux-arm64.tar.gz",
            ArchiveFormat::TarGz,
            "mailpit",
        ),
        ("macos", "x86_64") => (
            "mailpit-darwin-amd64.tar.gz",
            ArchiveFormat::TarGz,
            "mailpit",
        ),
        ("macos", "aarch64") => (
            "mailpit-darwin-arm64.tar.gz",
            ArchiveFormat::TarGz,
            "mailpit",
        ),
        _ => return None,
    };
    github("axllent", "mailpit", asset, format, binary)
}

/// Releases also carry `meilisearch-enterprise-*` builds; only the community
/// edition matches. A release missing a platform's build (1.56.2 had no Apple
/// Silicon one) is skipped for an older release that has it.
fn meilisearch_download(os: &str, arch: &str) -> Option<AddonDownload> {
    let (asset, binary) = match (os, arch) {
        // Windows on ARM runs the x64 build through its built-in emulation.
        ("windows", "x86_64" | "aarch64") => ("meilisearch-windows-amd64.exe", "meilisearch.exe"),
        ("linux", "x86_64") => ("meilisearch-linux-amd64", "meilisearch"),
        ("linux", "aarch64") => ("meilisearch-linux-aarch64", "meilisearch"),
        ("macos", "x86_64") => ("meilisearch-macos-amd64", "meilisearch"),
        ("macos", "aarch64") => ("meilisearch-macos-apple-silicon", "meilisearch"),
        _ => return None,
    };
    github(
        "meilisearch",
        "meilisearch",
        asset,
        ArchiveFormat::Binary,
        binary,
    )
}

fn centrifugo_download(os: &str, arch: &str) -> Option<AddonDownload> {
    let (asset, format, binary) = match (os, arch) {
        // Windows on ARM runs the x64 build through its built-in emulation.
        ("windows", "x86_64" | "aarch64") => (
            "centrifugo_{version}_windows_amd64.zip",
            ArchiveFormat::Zip,
            "centrifugo.exe",
        ),
        ("linux", "x86_64") => (
            "centrifugo_{version}_linux_amd64.tar.gz",
            ArchiveFormat::TarGz,
            "centrifugo",
        ),
        ("linux", "aarch64") => (
            "centrifugo_{version}_linux_arm64.tar.gz",
            ArchiveFormat::TarGz,
            "centrifugo",
        ),
        ("macos", "x86_64") => (
            "centrifugo_{version}_darwin_amd64.tar.gz",
            ArchiveFormat::TarGz,
            "centrifugo",
        ),
        ("macos", "aarch64") => (
            "centrifugo_{version}_darwin_arm64.tar.gz",
            ArchiveFormat::TarGz,
            "centrifugo",
        ),
        _ => return None,
    };
    github("centrifugal", "centrifugo", asset, format, binary)
}

/// RustFS has no Intel Mac build; musl builds run on any Linux. Releases also
/// carry unversioned `-latest` copies, which are never taken.
fn rustfs_download(os: &str, arch: &str) -> Option<AddonDownload> {
    let (asset, binary) = match (os, arch) {
        ("windows", "x86_64" | "aarch64") => ("rustfs-windows-x86_64-v{version}.zip", "rustfs.exe"),
        ("linux", "x86_64") => ("rustfs-linux-x86_64-musl-v{version}.zip", "rustfs"),
        ("linux", "aarch64") => ("rustfs-linux-aarch64-musl-v{version}.zip", "rustfs"),
        ("macos", "aarch64") => ("rustfs-macos-aarch64-v{version}.zip", "rustfs"),
        _ => return None,
    };
    github("rustfs", "rustfs", asset, ArchiveFormat::Zip, binary)
}

/// What CHAMP downloads for `kind` on the given OS/arch (`std::env::consts`
/// values); `None` when there is no portable build (use a system install).
pub(super) fn download_for(kind: AddonKind, os: &str, arch: &str) -> Option<AddonDownload> {
    match kind {
        AddonKind::Redis => redis_download(os, arch),
        AddonKind::Mailpit => mailpit_download(os, arch),
        AddonKind::Meilisearch => meilisearch_download(os, arch),
        AddonKind::Centrifugo => centrifugo_download(os, arch),
        AddonKind::Rustfs => rustfs_download(os, arch),
    }
}

pub(super) fn current_download(kind: AddonKind) -> Option<AddonDownload> {
    download_for(kind, std::env::consts::OS, std::env::consts::ARCH)
}

/// What to tell the user when there is no portable build to download.
pub(super) fn system_install_hint(kind: AddonKind, os: &str) -> Option<&'static str> {
    match (kind, os) {
        (AddonKind::Redis, "macos") => Some("brew install redis"),
        (AddonKind::Redis, "linux") => {
            Some("sudo apt install redis-server  (or your distro's redis package)")
        }
        _ => None,
    }
}
