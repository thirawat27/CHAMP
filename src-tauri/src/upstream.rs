//! Finding the newest upstream release of a component at install time, with
//! the SHA-256 its host publishes, so nothing pins a version in the code.
//!
//! GitHub computes a SHA-256 `digest` for every release asset and returns it
//! in the releases API, which lets a just-published release be verified the
//! same way a pinned one was: the download must match what GitHub stored.

use reqwest::Client;
use serde::Deserialize;

/// Releases looked at, newest first. A platform build can be missing from the
/// very latest release (Meilisearch 1.56.2 shipped without Apple Silicon), so
/// a few older ones are kept in reach.
const RELEASES_PER_PAGE: u32 = 15;

/// One downloadable file of a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAsset {
    /// Release version without a leading `v` (`2.11.9`).
    pub version: String,
    pub name: String,
    pub url: String,
    /// Lowercase hex SHA-256 from the host.
    pub sha256: String,
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
}

/// An HTTPS-only client for release metadata (GitHub wants a User-Agent).
pub fn metadata_client() -> Result<Client, String> {
    crate::download::client(concat!(
        "CHAMP/",
        env!("CARGO_PKG_VERSION"),
        " (+https://github.com/thirawat27/CHAMP)"
    ))
}

/// The newest stable release of `owner/repo` with an asset that `pick`
/// accepts (given the asset name and the release version), and its SHA-256.
pub async fn github_release_asset(
    client: &Client,
    owner: &str,
    repo: &str,
    pick: impl Fn(&str, &str) -> bool,
) -> Result<ReleaseAsset, String> {
    let url = format!(
        "https://api.github.com/repos/{owner}/{repo}/releases?per_page={RELEASES_PER_PAGE}"
    );
    let response = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Could not reach GitHub for {repo}: {e}"))?;
    let status = response.status();
    if status == reqwest::StatusCode::FORBIDDEN || status == reqwest::StatusCode::TOO_MANY_REQUESTS
    {
        return Err(format!(
            "GitHub refused the release lookup for {repo} (HTTP {status}); its hourly limit for this network may be used up. Try again later."
        ));
    }
    let releases: Vec<GitHubRelease> = response
        .error_for_status()
        .map_err(|e| format!("GitHub release lookup for {repo} failed: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Unexpected GitHub answer for {repo}: {e}"))?;
    newest_matching_asset(&releases, &pick).ok_or_else(|| {
        format!(
            "No {repo} release has a verified download for this system ({}/{}).",
            std::env::consts::OS,
            std::env::consts::ARCH
        )
    })
}

fn newest_matching_asset(
    releases: &[GitHubRelease],
    pick: &impl Fn(&str, &str) -> bool,
) -> Option<ReleaseAsset> {
    releases
        .iter()
        .filter(|release| !release.draft && !release.prerelease)
        .find_map(|release| {
            let version = release
                .tag_name
                .strip_prefix('v')
                .unwrap_or(&release.tag_name);
            release.assets.iter().find_map(|asset| {
                // Only an asset with a SHA-256 can be verified; skip the rest.
                let sha256 = asset
                    .digest
                    .as_deref()?
                    .strip_prefix("sha256:")?
                    .to_ascii_lowercase();
                let valid = sha256.len() == 64 && sha256.bytes().all(|b| b.is_ascii_hexdigit());
                (valid && pick(&asset.name, version)).then(|| ReleaseAsset {
                    version: version.to_string(),
                    name: asset.name.clone(),
                    url: asset.browser_download_url.clone(),
                    sha256,
                })
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, prerelease: bool, assets: &[(&str, Option<&str>)]) -> GitHubRelease {
        GitHubRelease {
            tag_name: tag.to_string(),
            draft: false,
            prerelease,
            assets: assets
                .iter()
                .map(|(name, digest)| GitHubAsset {
                    name: name.to_string(),
                    browser_download_url: format!("https://example.invalid/{tag}/{name}"),
                    digest: digest.map(str::to_string),
                })
                .collect(),
        }
    }

    const SHA: &str = "sha256:AABBCCDDEEFF00112233445566778899aabbccddeeff00112233445566778899";

    #[test]
    fn the_newest_stable_release_with_a_matching_verified_asset_wins() {
        let releases = vec![
            release("v2.0.0-rc1", true, &[("tool-mac-arm64.zip", Some(SHA))]),
            // Latest stable, but the Apple Silicon build is missing.
            release("v1.9.2", false, &[("tool-linux-amd64.zip", Some(SHA))]),
            release("v1.9.1", false, &[("tool-mac-arm64.zip", Some(SHA))]),
        ];
        let found = newest_matching_asset(&releases, &|name: &str, _: &str| {
            name == "tool-mac-arm64.zip"
        })
        .unwrap();
        assert_eq!(found.version, "1.9.1");
        assert_eq!(found.sha256.len(), 64);
        assert_eq!(found.sha256, found.sha256.to_ascii_lowercase());
    }

    #[test]
    fn assets_without_a_valid_digest_are_never_offered() {
        let releases = vec![
            release("1.0.1", false, &[("a.zip", None)]),
            release("1.0.0", false, &[("a.zip", Some("sha256:nothex"))]),
        ];
        assert!(newest_matching_asset(&releases, &|_: &str, _: &str| true).is_none());
    }

    #[test]
    fn the_version_given_to_pick_has_no_leading_v() {
        let releases = vec![release(
            "v6.10.4",
            false,
            &[("centrifugo_6.10.4_windows_amd64.zip", Some(SHA))],
        )];
        let found = newest_matching_asset(&releases, &|name: &str, version: &str| {
            name == format!("centrifugo_{version}_windows_amd64.zip")
        })
        .unwrap();
        assert_eq!(found.version, "6.10.4");
    }
}
