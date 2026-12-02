//! Refreshing the runtime catalog from upstream release metadata.
//!
//! No release is pinned in code: every install path refreshes the components it
//! is about to download (`refresh_for_install`), so a first install always gets
//! the newest upstream release. When a lookup fails, that component keeps the
//! last known catalog entry (the `config/runtime-config.json` override written by
//! an earlier refresh, else the embedded `runtime-config.json`), so one broken
//! source never blocks an install.
//!
//! | Component  | Version source                                   | SHA-256 |
//! |------------|--------------------------------------------------|---------|
//! | Caddy      | GitHub releases (`caddyserver/caddy`)             | GitHub asset digest |
//! | PHP        | `php_catalog` (php.net feeds, static-php listing) | Windows: `releases.json` |
//! | MySQL      | `mysql/mysql-server` release tags, confirmed on cdn.mysql.com | none (Oracle publishes only MD5 and PGP signatures): TLS only |
//! | PostgreSQL | postgresql.org `versions.json`, confirmed on EDB / Percona | Windows: EDB `<zip>.sha256`; macOS (EDB) and Linux (Percona): none, TLS only |
//! | phpMyAdmin | phpmyadmin.net `version.json`                     | `<zip>.sha256` |
//! | Adminer    | GitHub releases (`vrana/adminer`), adminer.org as fallback | GitHub asset digest (none from the fallback) |

use super::{
    embedded_default_runtime_config, get_config, replace_runtime_config,
    runtime_config_to_packages, Checksums, PackageSelection, PackagesConfig, RuntimeConfig, Urls,
    VersionInfo, VersionInfoSingleUrl,
};
use crate::runtime::php_catalog::version_key;
use crate::runtime::platform::Platform;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Release tags of the official MySQL source mirror. dev.mysql.com answers
/// automated clients with an error page, so its download page cannot be read.
const MYSQL_TAGS_URL: &str =
    "https://api.github.com/repos/mysql/mysql-server/git/matching-refs/tags/mysql-";

/// MySQL release lines with their LTS and end-of-life status. Upstream tags
/// carry no LTS marker and dev.mysql.com refuses automated clients.
const MYSQL_LIFECYCLE_URL: &str = "https://endoflife.date/api/v1/products/mysql";

/// Every PostgreSQL major with its newest minor release and support status.
const POSTGRESQL_VERSIONS_URL: &str = "https://www.postgresql.org/versions.json";

/// How many of the newest supported PostgreSQL majors the catalog offers.
pub(super) const POSTGRESQL_MAJORS_OFFERED: usize = 3;

const PHPMYADMIN_VERSION_URL: &str = "https://www.phpmyadmin.net/home_page/version.json";
const PHPMYADMIN_DOWNLOADS_URL: &str = "https://www.phpmyadmin.net/downloads/";
const ADMINER_VERSION_URL: &str = "https://www.adminer.org/version/?current=0&lang=en";

/// A tag can be pushed, or a version announced, a little before the binaries
/// reach the download host, so a few older patches of a line are tried too.
const CANDIDATES_PER_LINE: usize = 3;

/// Catalog requests are small; a stalled one must not hang the caller, such as
/// an install's refresh or the first-run wizard.
pub(super) fn catalog_http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("CHAMP runtime catalog refresher")
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(20))
        .https_only(true)
        .build()
        .map_err(|e| format!("Failed to create HTTP client: {}", e))
}

/// Which catalog components a refresh looks up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CatalogParts {
    pub caddy: bool,
    pub php: bool,
    pub mysql: bool,
    pub postgresql: bool,
    pub phpmyadmin: bool,
    pub adminer: bool,
}

impl CatalogParts {
    pub const ALL: Self = Self {
        caddy: true,
        php: true,
        mysql: true,
        postgresql: true,
        phpmyadmin: true,
        adminer: true,
    };

    /// Exactly the components `download_all_with_skip(skip)` installs for
    /// `selection`: Caddy, PHP, the chosen engine, and the chosen manager.
    pub fn for_install(selection: &PackageSelection, skip: &[&str]) -> Self {
        // Same inference as `PackageSelection::normalized`, without touching
        // the global catalog.
        let postgresql = match selection.database_engine.as_str() {
            "postgresql" => true,
            "mysql" => false,
            _ => selection.tool_is_adminer(),
        };
        let adminer = postgresql || selection.tool_is_adminer();
        let skipped = |name: &str| skip.contains(&name);
        // The manager's component is named "adminer" in the downloader, so a
        // skipped "adminer" skips whichever manager is selected.
        let tool_skipped = skipped("adminer") || (!adminer && skipped("phpmyadmin"));
        Self {
            caddy: !skipped("caddy"),
            php: !skipped("php"),
            mysql: !postgresql && !skipped("mysql"),
            postgresql: postgresql && !skipped("postgresql"),
            phpmyadmin: !adminer && !tool_skipped,
            adminer: adminer && !tool_skipped,
        }
    }

    fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn flags(&mut self) -> [(&'static str, &mut bool); 6] {
        [
            ("Caddy", &mut self.caddy),
            ("PHP", &mut self.php),
            ("MySQL", &mut self.mysql),
            ("PostgreSQL", &mut self.postgresql),
            ("phpMyAdmin", &mut self.phpmyadmin),
            ("Adminer", &mut self.adminer),
        ]
    }

    /// Drop components refreshed successfully within `RECENTLY_REFRESHED`: the
    /// first-run wizard refreshes everything on open, and the install that
    /// follows a minute later need not ask upstream (and GitHub's hourly limit)
    /// again.
    fn without_recently_refreshed(mut self) -> Self {
        if let Ok(refreshed_at) = REFRESHED_AT.lock() {
            for (name, flag) in self.flags() {
                if refreshed_at
                    .get(name)
                    .is_some_and(|at| at.elapsed() < RECENTLY_REFRESHED)
                {
                    *flag = false;
                }
            }
        }
        self
    }
}

const RECENTLY_REFRESHED: Duration = Duration::from_secs(5 * 60);

/// When each component (by report name) last refreshed successfully.
static REFRESHED_AT: Mutex<BTreeMap<&'static str, Instant>> = Mutex::new(BTreeMap::new());

/// What a refresh found: components refreshed from upstream and the ones that
/// kept their last known catalog entry, with the reason.
#[derive(Debug, Default)]
pub struct CatalogRefreshReport {
    pub refreshed: Vec<&'static str>,
    pub failed: Vec<(&'static str, String)>,
}

impl CatalogRefreshReport {
    fn record<T>(
        &mut self,
        component: &'static str,
        result: Option<Result<T, String>>,
    ) -> Option<T> {
        match result? {
            Ok(value) => {
                self.refreshed.push(component);
                Some(value)
            }
            Err(error) => {
                eprintln!(
                    "runtime catalog: could not look up the newest {component} ({error}); keeping the last known catalog entry"
                );
                self.failed.push((component, error));
                None
            }
        }
    }
}

/// One release line (`mysql-8.4`, `postgresql-18`) of a database catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PlannedLine {
    pub id: String,
    /// Versions to try, newest first; empty when upstream does not list the line.
    pub candidates: Vec<String>,
}

/// A planned line after checking the download host.
#[derive(Debug, Clone)]
pub(super) enum LineResult {
    Found(Box<VersionInfo>),
    /// No candidate could be confirmed: keep the known entry with this id.
    Unresolved(String),
}

/// Upstream lookups; `None` means not looked up or the lookup failed, and the
/// component keeps its current catalog entries.
#[derive(Debug, Default)]
pub(super) struct Upstream {
    pub caddy: Option<VersionInfo>,
    pub php: Option<Vec<VersionInfo>>,
    pub mysql: Option<Vec<LineResult>>,
    pub postgresql: Option<Vec<LineResult>>,
    pub phpmyadmin: Option<VersionInfoSingleUrl>,
    pub adminer: Option<VersionInfoSingleUrl>,
}

/// Refresh the whole runtime catalog (the first-run wizard and Settings).
///
/// Network failures are non-fatal; the current local catalog is returned so the
/// UI can continue to work offline.
pub async fn refresh_runtime_catalog() -> Result<PackagesConfig, String> {
    let keep = [crate::config::AppSettings::load().package_selection];
    refresh_catalog(CatalogParts::ALL, &keep).await;
    let config = get_config().unwrap_or_else(embedded_default_runtime_config);
    Ok(runtime_config_to_packages(&config))
}

/// Refresh only the PHP section of the catalog (three small JSON requests), so
/// the dashboard can offer patch updates for the active PHP.
pub async fn refresh_php_catalog() -> Result<(), String> {
    let parts = CatalogParts {
        php: true,
        ..CatalogParts::default()
    }
    .without_recently_refreshed();
    if parts.is_empty() {
        return Ok(());
    }
    let report = refresh_catalog(parts, &[]).await;
    match report.failed.into_iter().next() {
        Some((_, error)) => Err(error),
        None => Ok(()),
    }
}

/// Refresh what an install of `selection` (minus `skip`) is about to download,
/// so it resolves the newest upstream release. Failures are logged and leave the
/// last known entries in place; they never fail the install.
pub async fn refresh_for_install(
    selection: &PackageSelection,
    skip: &[&str],
) -> CatalogRefreshReport {
    let parts = CatalogParts::for_install(selection, skip).without_recently_refreshed();
    if parts.is_empty() {
        return CatalogRefreshReport::default();
    }
    // The saved selection's release lines stay in the catalog too, so this
    // refresh never removes the line another part of the app points at.
    let keep = [
        selection.clone(),
        crate::config::AppSettings::load().package_selection,
    ];
    refresh_catalog(parts, &keep).await
}

/// Look `parts` up upstream, merge the results into the catalog, and persist it.
/// `keep` names selections whose release lines must stay in the catalog.
pub async fn refresh_catalog(
    parts: CatalogParts,
    keep: &[PackageSelection],
) -> CatalogRefreshReport {
    let client = match catalog_http_client() {
        Ok(client) => client,
        Err(error) => {
            eprintln!("runtime catalog: {error}; keeping the last known catalog");
            return CatalogRefreshReport {
                refreshed: Vec::new(),
                failed: vec![("catalog", error)],
            };
        }
    };
    let known = get_config().unwrap_or_else(embedded_default_runtime_config);
    let (upstream, report) =
        fetch_upstream(&client, Platform::current(), parts, &known, keep).await;

    // Re-read: another refresh may have finished while this one waited.
    let mut config = get_config().unwrap_or_else(embedded_default_runtime_config);
    if apply_upstream(&mut config, upstream) {
        if let Err(error) = persist_runtime_config_override(&config) {
            eprintln!(
                "runtime catalog: {error}; the refreshed catalog is used for this session only"
            );
        }
        replace_runtime_config(Some(config));
    }
    if let Ok(mut refreshed_at) = REFRESHED_AT.lock() {
        let now = Instant::now();
        for name in &report.refreshed {
            refreshed_at.insert(name, now);
        }
    }
    report
}

/// Run the upstream lookups for `parts` concurrently.
pub(super) async fn fetch_upstream(
    client: &reqwest::Client,
    platform: Platform,
    parts: CatalogParts,
    known: &RuntimeConfig,
    keep: &[PackageSelection],
) -> (Upstream, CatalogRefreshReport) {
    let keep_mysql: Vec<String> = keep.iter().map(|s| s.mysql.clone()).collect();
    let keep_postgresql: Vec<String> = keep.iter().map(|s| s.postgresql.clone()).collect();

    let (caddy, php, mysql, postgresql, phpmyadmin, adminer) = tokio::join!(
        when(parts.caddy, fetch_caddy(client, platform)),
        when(parts.php, async {
            crate::runtime::php_catalog::fetch_latest_php(client)
                .await
                .ok_or_else(|| "php.net feeds unreachable or empty".to_string())
        }),
        when(
            parts.mysql,
            fetch_mysql(
                client,
                platform,
                &known.binaries.mysql.versions,
                &keep_mysql
            )
        ),
        when(
            parts.postgresql,
            fetch_postgresql(client, platform, &keep_postgresql)
        ),
        when(parts.phpmyadmin, fetch_phpmyadmin(client)),
        when(parts.adminer, fetch_adminer(client)),
    );

    let mut report = CatalogRefreshReport::default();
    let upstream = Upstream {
        caddy: report.record("Caddy", caddy),
        php: report.record("PHP", php),
        mysql: report.record("MySQL", mysql),
        postgresql: report.record("PostgreSQL", postgresql),
        phpmyadmin: report.record("phpMyAdmin", phpmyadmin),
        adminer: report.record("Adminer", adminer),
    };
    (upstream, report)
}

async fn when<T>(
    enabled: bool,
    lookup: impl std::future::Future<Output = Result<T, String>>,
) -> Option<Result<T, String>> {
    if enabled {
        Some(lookup.await)
    } else {
        None
    }
}

/// Merge upstream results into `config`. A component upstream did not answer
/// for keeps its current entries (override file, else embedded catalog).
/// Returns whether anything changed.
pub(super) fn apply_upstream(config: &mut RuntimeConfig, upstream: Upstream) -> bool {
    let binaries = &mut config.binaries;
    let mut changed = false;
    if let Some(caddy) = upstream.caddy {
        changed |= replace_versions(&mut binaries.caddy.versions, caddy);
    }
    if let Some(php) = upstream.php {
        changed |= crate::runtime::php_catalog::merge_php_versions(&mut binaries.php.versions, php);
    }
    if let Some(lines) = upstream.mysql {
        changed |= merge_database_lines(&mut binaries.mysql.versions, lines, mysql_default);
    }
    if let Some(lines) = upstream.postgresql {
        changed |=
            merge_database_lines(&mut binaries.postgresql.versions, lines, postgresql_default);
    }
    if let Some(tool) = upstream.phpmyadmin {
        changed |= replace_database_tool(&mut binaries.phpmyadmin.versions, "phpmyadmin", tool);
    }
    if let Some(tool) = upstream.adminer {
        changed |= replace_database_tool(&mut binaries.phpmyadmin.versions, "adminer", tool);
    }
    changed
}

// ---------------------------------------------------------------------------
// Lookups
// ---------------------------------------------------------------------------

async fn get_text(client: &reqwest::Client, url: &str) -> Result<String, String> {
    client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("{url}: {e}"))?
        .error_for_status()
        .map_err(|e| format!("{url}: {e}"))?
        .text()
        .await
        .map_err(|e| format!("{url}: {e}"))
}

/// Whether the host serves `url` (a HEAD request; nothing is downloaded).
async fn download_exists(client: &reqwest::Client, url: &str) -> bool {
    let exists = |url: String| async move {
        client
            .head(url)
            .send()
            .await
            .is_ok_and(|response| response.status().is_success())
    };
    // cdn.mysql.com moves superseded patches to `/archives/`, where the
    // downloader looks for them too.
    exists(url.to_string()).await
        || match mysql_archive_url(url) {
            Some(archive) => exists(archive).await,
            None => false,
        }
}

/// The SHA-256 a host publishes next to a download as `<url>.sha256`.
async fn fetch_sha256_sidecar(client: &reqwest::Client, url: &str) -> Option<String> {
    let text = get_text(client, &format!("{url}.sha256")).await.ok()?;
    parse_sha256_file(&text, url.rsplit('/').next())
}

/// Parse a `sha256sum`-style line (`<hex>  <file>`). When the line names a
/// file, it must be `expected_file`.
pub(super) fn parse_sha256_file(text: &str, expected_file: Option<&str>) -> Option<String> {
    let mut tokens = text.split_whitespace();
    let hash = tokens.next()?.to_ascii_lowercase();
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    match (tokens.next(), expected_file) {
        (Some(file), Some(expected)) if file.trim_start_matches('*') != expected => None,
        _ => Some(hash),
    }
}

async fn fetch_caddy(client: &reqwest::Client, platform: Platform) -> Result<VersionInfo, String> {
    let asset =
        crate::upstream::github_release_asset(client, "caddyserver", "caddy", |name, version| {
            // A new x.y.0 line waits for its first patch release.
            name == caddy_asset_name(version, platform) && !is_first_release(version, 2)
        })
        .await?;
    if !is_plausible_version(&asset.version) {
        return Err(format!("unexpected Caddy version {:?}", asset.version));
    }
    Ok(caddy_release(&asset.version, platform, &asset.sha256))
}

async fn fetch_mysql(
    client: &reqwest::Client,
    platform: Platform,
    known: &[VersionInfo],
    keep_ids: &[String],
) -> Result<Vec<LineResult>, String> {
    let text = get_text(client, MYSQL_TAGS_URL).await?;
    let releases = mysql_releases_from_refs(&text);
    if releases.is_empty() {
        return Err("no MySQL release tags found".to_string());
    }
    // Without the lifecycle answer the lines the catalog already marks LTS
    // are refreshed; an innovation line is never guessed to be LTS.
    let lts_lines = match get_text(client, MYSQL_LIFECYCLE_URL).await {
        Ok(text) => mysql_lts_lines(&text),
        Err(error) => {
            eprintln!("runtime catalog: MySQL lifecycle lookup failed: {error}");
            Vec::new()
        }
    };
    let plan = plan_mysql_lines(&releases, &lts_lines, known, keep_ids);
    // No SHA-256 is published for MySQL archives (only MD5 and PGP signatures),
    // so these entries stay TLS-only.
    let mut lines = resolve_lines(client, platform, plan, mysql_version).await;
    for line in &mut lines {
        if let LineResult::Found(info) = line {
            info.lts |= lts_lines
                .iter()
                .any(|lts| info.id == format!("mysql-{lts}"));
        }
    }
    Ok(lines)
}

async fn fetch_postgresql(
    client: &reqwest::Client,
    platform: Platform,
    keep_ids: &[String],
) -> Result<Vec<LineResult>, String> {
    let text = get_text(client, POSTGRESQL_VERSIONS_URL).await?;
    let majors = postgresql_majors(&text);
    if majors.is_empty() {
        return Err("postgresql.org versions.json listed no releases".to_string());
    }
    let plan = plan_postgresql_lines(&majors, keep_ids);
    let mut lines = resolve_lines(client, platform, plan, postgresql_version).await;
    // EDB publishes `<zip>.sha256` for its Windows binaries; its macOS zips and
    // Percona's Linux tarballs have none, so those stay TLS-only.
    for line in &mut lines {
        if let LineResult::Found(info) = line {
            if let Some(url) = platform_url(&info.urls, platform)
                .filter(|url| url.starts_with("https://get.enterprisedb.com/"))
                .cloned()
            {
                let checksum = fetch_sha256_sidecar(client, &url).await;
                set_platform_checksum(&mut info.checksums, platform, checksum);
            }
        }
    }
    Ok(lines)
}

/// For each line, the newest candidate whose download exists for `platform`.
async fn resolve_lines(
    client: &reqwest::Client,
    platform: Platform,
    plan: Vec<PlannedLine>,
    build: fn(&str) -> VersionInfo,
) -> Vec<LineResult> {
    let mut lines = Vec::with_capacity(plan.len());
    for line in plan {
        let mut found = None;
        for candidate in line.candidates.iter().take(CANDIDATES_PER_LINE) {
            let info = build(candidate);
            let available = match platform_url(&info.urls, platform) {
                // No build for this platform: nothing to confirm or install.
                None => true,
                Some(url) => download_exists(client, url).await,
            };
            if available {
                found = Some(info);
                break;
            }
        }
        lines.push(match found {
            Some(info) => LineResult::Found(Box::new(info)),
            None => {
                eprintln!(
                    "runtime catalog: no download confirmed for {} (tried {:?}); keeping the known entry",
                    line.id, line.candidates
                );
                LineResult::Unresolved(line.id)
            }
        });
    }
    lines
}

async fn fetch_phpmyadmin(client: &reqwest::Client) -> Result<VersionInfoSingleUrl, String> {
    let version = match get_text(client, PHPMYADMIN_VERSION_URL).await {
        Ok(text) => phpmyadmin_version_from_json(&text),
        Err(error) => {
            eprintln!("runtime catalog: {error}");
            None
        }
    };
    let version = match version {
        Some(version) => version,
        // Fallback: the download links on the downloads page.
        None => {
            fetch_version_from_text(client, PHPMYADMIN_DOWNLOADS_URL, PHPMYADMIN_VERSION_MARKER)
                .await
                .ok_or("no phpMyAdmin version found")?
        }
    };
    let mut info = phpmyadmin_version(&version);
    info.checksum = fetch_sha256_sidecar(client, &info.url).await;
    Ok(info)
}

async fn fetch_adminer(client: &reqwest::Client) -> Result<VersionInfoSingleUrl, String> {
    match crate::upstream::github_release_asset(client, "vrana", "adminer", |name, version| {
        name == adminer_asset_name(version)
    })
    .await
    {
        Ok(asset) if is_plausible_version(&asset.version) => {
            return Ok(adminer_release(&asset.version, &asset.url, &asset.sha256));
        }
        Ok(asset) => eprintln!(
            "runtime catalog: unexpected Adminer version {:?}",
            asset.version
        ),
        Err(error) => eprintln!("runtime catalog: {error}"),
    }
    // Fallback: adminer.org, which publishes no checksum.
    let version = fetch_version_from_text(client, ADMINER_VERSION_URL, ADMINER_VERSION_MARKER)
        .await
        .ok_or("no Adminer version found on GitHub or adminer.org")?;
    Ok(adminer_version(&version))
}

pub(super) async fn fetch_version_from_text(
    client: &reqwest::Client,
    url: &str,
    marker: &str,
) -> Option<String> {
    let text = get_text(client, url).await.ok()?;
    version_after_marker(&text, marker)
}

// ---------------------------------------------------------------------------
// Parsers and planning (pure, tested with fixtures)
// ---------------------------------------------------------------------------

/// MySQL Community releases by line (`"8.4"` -> `["8.4.13.1", "8.4.13", ...]`,
/// newest first) from the GitHub matching-refs answer. Cluster, preview, and
/// respin tags are ignored; a malformed answer gives an empty map.
pub(super) fn mysql_releases_from_refs(text: &str) -> BTreeMap<String, Vec<String>> {
    let refs: Vec<Value> = serde_json::from_str(text).unwrap_or_default();
    let mut lines: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for entry in refs {
        let Some(version) = entry["ref"]
            .as_str()
            .and_then(|name| name.strip_prefix("refs/tags/mysql-"))
        else {
            continue;
        };
        // Only plain numbered releases: "8.4.13" or a hotfix "9.7.4.1".
        if version.split('.').count() < 3 || !is_plausible_version(version) {
            continue;
        }
        lines
            .entry(version_major_minor(version))
            .or_default()
            .push(version.to_string());
    }
    for versions in lines.values_mut() {
        versions.sort_by_key(|version| std::cmp::Reverse(version_key(version)));
        versions.dedup();
    }
    lines
}

/// Supported MySQL LTS lines (`["9.7", "8.4"]`) from endoflife.date's product
/// answer; a malformed answer gives an empty list.
pub(super) fn mysql_lts_lines(text: &str) -> Vec<String> {
    let value: Value = serde_json::from_str(text).unwrap_or_default();
    value["result"]["releases"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|release| {
            release["isLts"].as_bool() == Some(true) && release["isEol"].as_bool() == Some(false)
        })
        .filter_map(|release| release["name"].as_str())
        .filter(|name| name.split('.').count() == 2 && is_plausible_version(name))
        .map(str::to_string)
        .collect()
}

/// The MySQL lines to offer, newest first: the supported LTS lines (the
/// newest is the default for a new install; the catalog's known LTS lines
/// when the lifecycle lookup failed) and the lines named in `keep_ids` (a
/// saved selection), so nobody's chosen line disappears. Innovation lines are
/// not offered.
pub(super) fn plan_mysql_lines(
    releases: &BTreeMap<String, Vec<String>>,
    lts_lines: &[String],
    known: &[VersionInfo],
    keep_ids: &[String],
) -> Vec<PlannedLine> {
    let lts_ids: Vec<String> = if lts_lines.is_empty() {
        known
            .iter()
            .filter(|info| info.lts)
            .map(|info| info.id.clone())
            .collect()
    } else {
        lts_lines
            .iter()
            .map(|line| format!("mysql-{line}"))
            .collect()
    };
    let ids = lts_ids.into_iter().chain(
        keep_ids
            .iter()
            .filter(|id| id.starts_with("mysql-"))
            .cloned(),
    );
    planned_lines(ids, "mysql-", |line| {
        releases
            .get(line)
            .map(|versions| versions.iter().take(CANDIDATES_PER_LINE).cloned().collect())
            .unwrap_or_default()
    })
}

/// A PostgreSQL major from postgresql.org's `versions.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PostgresMajor {
    pub major: u32,
    pub latest_minor: u32,
    pub supported: bool,
}

/// Majors from `versions.json`; entries before 10 ("9.6") and malformed
/// entries are skipped, a malformed answer gives an empty list.
pub(super) fn postgresql_majors(text: &str) -> Vec<PostgresMajor> {
    let entries: Vec<Value> = serde_json::from_str(text).unwrap_or_default();
    entries
        .iter()
        .filter_map(|entry| {
            let number = |key: &str| -> Option<u32> {
                match &entry[key] {
                    Value::String(text) => text.parse().ok(),
                    Value::Number(number) => number.as_u64().and_then(|n| u32::try_from(n).ok()),
                    _ => None,
                }
            };
            let major = number("major").filter(|major| (10..100).contains(major))?;
            Some(PostgresMajor {
                major,
                latest_minor: number("latestMinor")?,
                supported: entry["supported"].as_bool().unwrap_or(false),
            })
        })
        .collect()
}

/// The PostgreSQL lines to offer, newest first: the newest supported majors
/// plus the majors named in `keep_ids`.
pub(super) fn plan_postgresql_lines(
    majors: &[PostgresMajor],
    keep_ids: &[String],
) -> Vec<PlannedLine> {
    let mut supported: Vec<&PostgresMajor> = majors.iter().filter(|m| m.supported).collect();
    supported.sort_by_key(|m| std::cmp::Reverse(m.major));
    let ids = supported
        .iter()
        .take(POSTGRESQL_MAJORS_OFFERED)
        .map(|m| format!("postgresql-{}", m.major))
        .chain(
            keep_ids
                .iter()
                .filter(|id| id.starts_with("postgresql-"))
                .cloned(),
        );
    planned_lines(ids, "postgresql-", |line| {
        majors
            .iter()
            .find(|m| m.major.to_string() == line)
            .map(|m| {
                (0..=m.latest_minor)
                    .rev()
                    .take(CANDIDATES_PER_LINE)
                    .map(|minor| format!("{}.{minor}", m.major))
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// Dedupe ids, drop unsafe ones, sort newest line first, attach candidates.
fn planned_lines(
    ids: impl Iterator<Item = String>,
    prefix: &str,
    candidates: impl Fn(&str) -> Vec<String>,
) -> Vec<PlannedLine> {
    let mut ids: Vec<String> = ids
        .filter(|id| super::is_safe_path_segment(id) && id.len() > prefix.len())
        .collect();
    ids.sort_by_key(|id| std::cmp::Reverse(version_key(&id[prefix.len()..])));
    ids.dedup();
    ids.into_iter()
        .map(|id| PlannedLine {
            candidates: candidates(&id[prefix.len()..]),
            id,
        })
        .collect()
}

/// The default for a new MySQL install: the newest LTS line.
pub(super) fn mysql_default(info: &VersionInfo) -> bool {
    info.lts
}

/// The default for a new PostgreSQL install: the newest major that has had a
/// minor release (`18.7`, not a brand-new `19.0`).
pub(super) fn postgresql_default(info: &VersionInfo) -> bool {
    !is_first_release(&info.version, 1)
}

/// Whether `version` is the first release of its line: every component after
/// the first `line_parts` is zero (`8.6.0` with 2, `19.0` with 1). A version
/// that does not parse counts as a first release.
pub(crate) fn is_first_release(version: &str, line_parts: usize) -> bool {
    let rest: Vec<&str> = version.split('.').skip(line_parts).collect();
    rest.is_empty()
        || rest
            .iter()
            .all(|part| part.parse::<u32>().map_or(true, |number| number == 0))
}

/// Rebuild a database catalog from resolved lines (newest first). An
/// unresolved line keeps its known entry; the newest line `is_default` accepts
/// becomes the default for new installs (the newest line when none does). A
/// line's LTS flag carries over. Returns whether anything changed.
pub(super) fn merge_database_lines(
    existing: &mut Vec<VersionInfo>,
    lines: Vec<LineResult>,
    is_default: fn(&VersionInfo) -> bool,
) -> bool {
    let mut next: Vec<VersionInfo> = lines
        .into_iter()
        .filter_map(|line| match line {
            LineResult::Found(mut info) => {
                if let Some(known) = existing.iter().find(|known| known.id == info.id) {
                    info.lts |= known.lts;
                }
                Some(*info)
            }
            LineResult::Unresolved(id) => existing.iter().find(|known| known.id == id).cloned(),
        })
        .collect();
    if next.is_empty() {
        return false;
    }
    let default = next.iter().position(is_default).unwrap_or(0);
    for (index, info) in next.iter_mut().enumerate() {
        info.selected = index == default;
    }
    replace_version_list(existing, next)
}

pub(super) fn phpmyadmin_version_from_json(text: &str) -> Option<String> {
    let value: Value = serde_json::from_str(text).ok()?;
    value["version"]
        .as_str()
        .filter(|version| is_plausible_version(version))
        .map(str::to_string)
}

pub(super) fn version_after_marker(text: &str, marker: &str) -> Option<String> {
    let haystack = if marker.is_empty() {
        text
    } else {
        let index = text.find(marker)? + marker.len();
        &text[index..]
    };

    let marker_found = marker.is_empty() || text.contains(marker);

    for (start, ch) in haystack.char_indices() {
        if !ch.is_ascii_digit() {
            continue;
        }

        let candidate: String = haystack[start..]
            .chars()
            .take_while(|value| value.is_ascii_digit() || *value == '.')
            .collect();
        let candidate = candidate.trim_end_matches('.').to_string();

        // M-10: only accept a candidate that looks like a real version. If the
        // upstream page wording changed and the first digit run after the marker
        // is not a plausible version (e.g. a year "2024" with no dot, or "0"),
        // keep scanning rather than composing a wrong number into download URLs.
        if is_plausible_version(&candidate) {
            return Some(candidate);
        }
    }

    // M-10: a marker was found but nothing after it parsed as a plausible
    // version. Surface this in logs so a broken scrape is visible instead of
    // silently keeping (or worse, picking a wrong) value. Returning None makes
    // the caller keep its existing local catalog entry, the safe outcome.
    if marker_found {
        eprintln!(
            "runtime catalog refresh: marker {:?} found but no plausible version followed; keeping local catalog entry",
            marker
        );
    }

    None
}

/// M-10: reject implausible version strings scraped from upstream HTML.
///
/// A plausible version has at least one `.`, every dot-separated segment is a
/// non-empty run of ASCII digits, the major segment parses to a `u16` in
/// `1..=99` (rejecting "0" and absurd values), and the whole thing is short.
pub(super) fn is_plausible_version(candidate: &str) -> bool {
    if candidate.len() > 14 {
        return false;
    }
    if !candidate.contains('.') {
        return false;
    }

    let mut segments = candidate.split('.');

    let major = match segments.next() {
        Some(segment) => segment,
        None => return false,
    };
    if major.is_empty() || !major.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    match major.parse::<u16>() {
        Ok(value) if (1..=99).contains(&value) => {}
        _ => return false,
    }

    // Remaining segments (there is at least one because of the '.' check) must
    // each be a non-empty run of ASCII digits.
    segments.all(|segment| !segment.is_empty() && segment.bytes().all(|b| b.is_ascii_digit()))
}

pub(super) fn persist_runtime_config_override(config: &RuntimeConfig) -> Result<(), String> {
    let app_paths = crate::runtime::locator::get_app_data_paths()
        .map_err(|e| format!("Failed to get app data paths: {}", e))?;
    fs::create_dir_all(&app_paths.config_dir)
        .map_err(|e| format!("Failed to create config directory: {}", e))?;
    let target = app_paths.config_dir.join("runtime-config.json");
    let content = serde_json::to_string_pretty(config)
        .map_err(|e| format!("Failed to serialize runtime config: {}", e))?;
    crate::fs_util::atomic_write(&target, format!("{content}\n"))
        .map_err(|e| format!("Failed to write {}: {}", target.display(), e))
}

// ---------------------------------------------------------------------------
// Catalog merging
// ---------------------------------------------------------------------------

pub(super) fn replace_versions(versions: &mut Vec<VersionInfo>, next: VersionInfo) -> bool {
    replace_version_list(versions, vec![next])
}

/// A checksum upstream did not supply this time is taken from the catalog when
/// the release is unchanged (same id and version): dropping it would silently
/// disable verification. A checksum upstream did supply always wins.
pub(super) fn keep_known_checksums(current: &[VersionInfo], next: &mut [VersionInfo]) {
    for entry in next {
        if let Some(known) = current
            .iter()
            .find(|known| known.id == entry.id && known.version == entry.version)
        {
            let fill = |slot: &mut Option<String>, known: &Option<String>| {
                if slot.is_none() {
                    slot.clone_from(known);
                }
            };
            let c = &mut entry.checksums;
            let k = &known.checksums;
            fill(&mut c.windows_x64, &k.windows_x64);
            fill(&mut c.windows_arm64, &k.windows_arm64);
            fill(&mut c.linux_x64, &k.linux_x64);
            fill(&mut c.linux_arm64, &k.linux_arm64);
            fill(&mut c.macos_x64, &k.macos_x64);
            fill(&mut c.macos_arm64, &k.macos_arm64);
        }
    }
}

pub(super) fn replace_version_list(
    versions: &mut Vec<VersionInfo>,
    next: Vec<VersionInfo>,
) -> bool {
    let mut next = next;
    keep_known_checksums(versions, &mut next);
    let changed = serde_json::to_value(&*versions).ok() != serde_json::to_value(&next).ok();
    if changed {
        *versions = next;
    }
    changed
}

pub(super) fn version_major_minor(version: &str) -> String {
    let mut parts = version.split('.');
    match (parts.next(), parts.next()) {
        (Some(major), Some(minor)) => format!("{major}.{minor}"),
        _ => version.to_string(),
    }
}

pub(super) fn platform_url(urls: &Urls, platform: Platform) -> Option<&String> {
    match platform {
        Platform::WindowsX64 => urls.windows_x64.as_ref(),
        Platform::WindowsArm64 => urls.windows_arm64.as_ref(),
        Platform::LinuxX64 => urls.linux_x64.as_ref(),
        Platform::LinuxArm64 => urls.linux_arm64.as_ref(),
        Platform::MacOSX64 => urls.macos_x64.as_ref(),
        Platform::MacOSArm64 => urls.macos_arm64.as_ref(),
    }
}

fn set_platform_checksum(checksums: &mut Checksums, platform: Platform, value: Option<String>) {
    let slot = match platform {
        Platform::WindowsX64 => &mut checksums.windows_x64,
        Platform::WindowsArm64 => &mut checksums.windows_arm64,
        Platform::LinuxX64 => &mut checksums.linux_x64,
        Platform::LinuxArm64 => &mut checksums.linux_arm64,
        Platform::MacOSX64 => &mut checksums.macos_x64,
        Platform::MacOSArm64 => &mut checksums.macos_arm64,
    };
    *slot = value;
}

// ---------------------------------------------------------------------------
// Catalog entries built from a version number
// ---------------------------------------------------------------------------

/// Caddy's `(os, arch, extension)` naming for each catalog platform key.
const CADDY_TARGETS: [(&str, &str, &str); 6] = [
    ("windows", "amd64", "zip"),
    ("windows", "arm64", "zip"),
    ("linux", "amd64", "tar.gz"),
    ("linux", "arm64", "tar.gz"),
    ("mac", "amd64", "tar.gz"),
    ("mac", "arm64", "tar.gz"),
];

/// File name of Caddy's release asset for `platform`.
pub(super) fn caddy_asset_name(version: &str, platform: Platform) -> String {
    let index = match platform {
        Platform::WindowsX64 => 0,
        Platform::WindowsArm64 => 1,
        Platform::LinuxX64 => 2,
        Platform::LinuxArm64 => 3,
        Platform::MacOSX64 => 4,
        Platform::MacOSArm64 => 5,
    };
    caddy_file(version, CADDY_TARGETS[index])
}

fn caddy_file(version: &str, (os, arch, extension): (&str, &str, &str)) -> String {
    format!("caddy_{version}_{os}_{arch}.{extension}")
}

pub(super) fn caddy_version(version: &str) -> VersionInfo {
    let url = |index: usize| {
        Some(format!(
            "https://github.com/caddyserver/caddy/releases/download/v{version}/{}",
            caddy_file(version, CADDY_TARGETS[index])
        ))
    };
    VersionInfo {
        id: format!("caddy-{}", version_major_minor(version)),
        version: version.to_string(),
        selected: true,
        display_name: format!("Caddy {version}"),
        eol: false,
        lts: true,
        checksums: Checksums::default(),
        urls: Urls {
            windows_x64: url(0),
            windows_arm64: url(1),
            linux_x64: url(2),
            linux_arm64: url(3),
            macos_x64: url(4),
            macos_arm64: url(5),
        },
    }
}

/// A Caddy entry with the GitHub digest of this platform's asset.
pub(super) fn caddy_release(version: &str, platform: Platform, sha256: &str) -> VersionInfo {
    let mut info = caddy_version(version);
    set_platform_checksum(&mut info.checksums, platform, Some(sha256.to_string()));
    info
}

pub(super) fn mysql_version(version: &str) -> VersionInfo {
    let family = version_major_minor(version);
    VersionInfo {
        id: format!("mysql-{family}"),
        version: version.to_string(),
        selected: true,
        display_name: format!("MySQL {version}"),
        eol: false,
        lts: false,
        checksums: Checksums::default(),
        urls: Urls {
            windows_x64: Some(format!("https://cdn.mysql.com/Downloads/MySQL-{family}/mysql-{version}-winx64.zip")),
            windows_arm64: None,
            linux_x64: Some(format!("https://cdn.mysql.com/Downloads/MySQL-{family}/mysql-{version}-linux-glibc2.28-x86_64.tar.xz")),
            linux_arm64: Some(format!("https://cdn.mysql.com/Downloads/MySQL-{family}/mysql-{version}-linux-glibc2.28-aarch64.tar.xz")),
            macos_x64: Some(format!("https://cdn.mysql.com/Downloads/MySQL-{family}/mysql-{version}-macos15-x86_64.tar.gz")),
            macos_arm64: Some(format!("https://cdn.mysql.com/Downloads/MySQL-{family}/mysql-{version}-macos15-arm64.tar.gz")),
        },
    }
}

/// cdn.mysql.com keeps only the current patch release under `/Downloads/` and
/// moves superseded builds to `/archives/mysql-<family>/`.
pub fn mysql_archive_url(url: &str) -> Option<String> {
    let (family, file) = url
        .strip_prefix("https://cdn.mysql.com/Downloads/MySQL-")?
        .split_once('/')?;
    Some(format!(
        "https://cdn.mysql.com/archives/mysql-{family}/{file}"
    ))
}

pub(super) fn postgresql_version(version: &str) -> VersionInfo {
    let major = version.split('.').next().unwrap_or(version);
    VersionInfo {
        id: format!("postgresql-{major}"),
        version: version.to_string(),
        selected: true,
        display_name: format!("PostgreSQL {version}"),
        eol: false,
        lts: false,
        checksums: Checksums::default(),
        urls: Urls {
            windows_x64: Some(format!("https://get.enterprisedb.com/postgresql/postgresql-{version}-1-windows-x64-binaries.zip")),
            windows_arm64: None,
            linux_x64: Some(format!("https://downloads.percona.com/downloads/postgresql-distribution-{major}/{version}/binary/tarball/percona-postgresql-{version}-ssl3-linux-x86_64.tar.gz")),
            linux_arm64: Some(format!("https://downloads.percona.com/downloads/postgresql-distribution-{major}/{version}/binary/tarball/percona-postgresql-{version}-ssl3-linux-aarch64.tar.gz")),
            macos_x64: Some(format!("https://get.enterprisedb.com/postgresql/postgresql-{version}-1-osx-binaries.zip")),
            macos_arm64: Some(format!("https://get.enterprisedb.com/postgresql/postgresql-{version}-1-osx-binaries.zip")),
        },
    }
}

pub(super) fn phpmyadmin_version(version: &str) -> VersionInfoSingleUrl {
    VersionInfoSingleUrl {
        id: format!("phpmyadmin-{}", version_major_minor(version)),
        version: version.to_string(),
        selected: true,
        display_name: format!("phpMyAdmin {version}"),
        eol: false,
        lts: false,
        checksum: None,
        url: format!("https://files.phpmyadmin.net/phpMyAdmin/{version}/phpMyAdmin-{version}-all-languages.zip"),
    }
}

/// Text right before the version number in phpMyAdmin's download links.
pub(super) const PHPMYADMIN_VERSION_MARKER: &str = "files.phpmyadmin.net/phpMyAdmin/";

/// Text right before the version number on adminer.org's version page.
pub(super) const ADMINER_VERSION_MARKER: &str = "#download\" target=\"_blank\">";

/// Keep exactly one release of a web database manager (`adminer` or
/// `phpmyadmin`): it only ever offers the latest download, so older entries
/// (and ones an earlier bad refresh wrote) point at dead URLs.
pub(super) fn replace_database_tool(
    versions: &mut Vec<VersionInfoSingleUrl>,
    family: &str,
    next: VersionInfoSingleUrl,
) -> bool {
    let unchanged = {
        let mut current = versions.iter().filter(|v| v.id.starts_with(family));
        matches!(
            (current.next(), current.next()),
            (Some(only), None) if only.id == next.id
                && only.version == next.version
                && only.url == next.url
                && (next.checksum.is_none() || only.checksum == next.checksum)
        )
    };
    if unchanged {
        return false;
    }

    let was_selected = versions
        .iter()
        .any(|version| version.id.starts_with(family) && version.selected);
    // An unchanged release keeps its pinned checksum; see `keep_known_checksums`.
    let known_checksum = versions
        .iter()
        .find(|version| {
            version.id == next.id && version.version == next.version && version.url == next.url
        })
        .and_then(|version| version.checksum.clone());
    versions.retain(|version| !version.id.starts_with(family));
    versions.push(VersionInfoSingleUrl {
        selected: was_selected,
        checksum: next.checksum.or(known_checksum),
        ..next
    });
    true
}

/// File name of Adminer's all-drivers, all-languages release asset.
pub(super) fn adminer_asset_name(version: &str) -> String {
    format!("adminer-{version}.php")
}

pub(super) fn adminer_version(version: &str) -> VersionInfoSingleUrl {
    VersionInfoSingleUrl {
        id: format!("adminer-{}", version_major_minor(version)),
        version: version.to_string(),
        selected: false,
        display_name: format!("Adminer {version}"),
        eol: false,
        lts: false,
        checksum: None,
        url: format!("https://www.adminer.org/static/download/{version}/adminer-{version}.php"),
    }
}

/// An Adminer entry for the GitHub release asset and its digest.
pub(super) fn adminer_release(version: &str, url: &str, sha256: &str) -> VersionInfoSingleUrl {
    VersionInfoSingleUrl {
        url: url.to_string(),
        checksum: Some(sha256.to_string()),
        ..adminer_version(version)
    }
}
