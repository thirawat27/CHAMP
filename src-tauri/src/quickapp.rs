//! Quick app: create a new PHP project folder from a template in one step.
//!
//! Templates are PHP only (CHAMP dropped other runtimes in 1.4.0): an empty
//! folder, a Composer `create-project` of a fixed framework skeleton (or of a
//! package name the user types, checked against Composer's name rules), or
//! the latest WordPress from wordpress.org. Nothing here runs a shell or a
//! user-supplied command line.
//!
//! Composer is downloaded on first use into `runtime/composer/` (SHA-256 from
//! getcomposer.org) with small `composer` shims, and the CHAMP terminal puts
//! that folder on `PATH`. WordPress zips are checked against the SHA-1 that
//! WordPress.org publishes (it offers no SHA-256).
//!
//! When asked, a database named after the folder is created on the running
//! engine and written into Laravel's `.env` or WordPress's `wp-config.php`.

use crate::agent::database as db;
use crate::config::AppSettings;
use crate::process::ServiceType;
use crate::runtime::locator::get_app_data_paths;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::ffi::OsString;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

const PROGRESS_EVENT: &str = "quick-app-progress";
const USER_AGENT: &str = concat!("CHAMP/", env!("CARGO_PKG_VERSION"));
const COMPOSER_VERSIONS_URL: &str = "https://getcomposer.org/versions";
const COMPOSER_BASE_URL: &str = "https://getcomposer.org";
const WORDPRESS_VERSION_URL: &str = "https://api.wordpress.org/core/version-check/1.7/";
const WORDPRESS_RELEASE_PREFIX: &str = "https://downloads.wordpress.org/release/wordpress-";
const COMPOSER_MAX_BYTES: u64 = 16 * 1024 * 1024;
const WORDPRESS_MAX_BYTES: u64 = 128 * 1024 * 1024;
/// `composer create-project` that runs longer than this is stopped.
const COMPOSER_TIMEOUT: Duration = Duration::from_secs(20 * 60);
/// How long one wait for Composer output lasts before its exit is checked.
const OUTPUT_POLL: Duration = Duration::from_millis(100);
/// Names the path site already serves, so a project there would be hidden.
const RESERVED_NAMES: [&str; 2] = ["phpmyadmin", "adminer"];

/// One project creation at a time.
static BUSY: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Blank,
    Composer(&'static str),
    /// A package the user names (template `composer`).
    CustomComposer,
    WordPress,
}

#[derive(Debug, Clone, Serialize)]
pub struct TemplateInfo {
    pub id: &'static str,
    pub name: &'static str,
    /// The Composer package, when the template is one.
    pub package: Option<&'static str>,
    pub needs_composer: bool,
}

const TEMPLATES: [(&str, &str, Source); 8] = [
    ("blank", "Blank", Source::Blank),
    ("laravel", "Laravel", Source::Composer("laravel/laravel")),
    ("symfony", "Symfony", Source::Composer("symfony/skeleton")),
    (
        "codeigniter",
        "CodeIgniter 4",
        Source::Composer("codeigniter4/appstarter"),
    ),
    ("cakephp", "CakePHP", Source::Composer("cakephp/app")),
    ("slim", "Slim", Source::Composer("slim/slim-skeleton")),
    ("wordpress", "WordPress", Source::WordPress),
    ("composer", "Composer package", Source::CustomComposer),
];

pub fn templates() -> Vec<TemplateInfo> {
    TEMPLATES
        .iter()
        .map(|(id, name, source)| TemplateInfo {
            id,
            name,
            package: match source {
                Source::Composer(package) => Some(package),
                _ => None,
            },
            needs_composer: matches!(source, Source::Composer(_) | Source::CustomComposer),
        })
        .collect()
}

fn template(id: &str) -> Option<Source> {
    TEMPLATES
        .iter()
        .find(|(template, _, _)| *template == id)
        .map(|(_, _, source)| *source)
}

#[derive(Debug, Clone, Deserialize)]
pub struct QuickAppRequest {
    pub name: String,
    pub template: String,
    /// `vendor/package` for the `composer` template.
    #[serde(default)]
    pub package: Option<String>,
    #[serde(default)]
    pub create_database: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct QuickAppResult {
    pub project: String,
    pub path: PathBuf,
    pub url: String,
    /// The database created (or found) for the project.
    pub database: Option<String>,
    /// Follow-up hints for the user, in English (the UI shows them as they are).
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
struct Progress<'a> {
    line: &'a str,
}

// --- validation ---------------------------------------------------------------

/// A folder name that is also a `.localhost` label: lowercase letters, digits,
/// and inner hyphens, starting with a letter.
pub fn validate_name(name: &str) -> Result<(), String> {
    let valid = name.len() <= 63
        && name.starts_with(|ch: char| ch.is_ascii_lowercase())
        && !name.ends_with('-')
        && name
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-');
    if !valid {
        return Err(format!(
            "Invalid project name `{name}`. Use 1-63 lowercase letters, digits, or hyphens, starting with a letter (for example `my-shop`)."
        ));
    }
    if RESERVED_NAMES.contains(&name) {
        return Err(format!(
            "`{name}` is used by CHAMP itself. Pick another name."
        ));
    }
    Ok(())
}

/// Composer's own package name rule (`vendor/package`, lowercase).
pub fn valid_package(package: &str) -> bool {
    let part = |text: &str, inner: &[char]| {
        !text.is_empty()
            && text.len() <= 100
            && text.starts_with(|ch: char| ch.is_ascii_lowercase() || ch.is_ascii_digit())
            && text.ends_with(|ch: char| ch.is_ascii_lowercase() || ch.is_ascii_digit())
            && text
                .chars()
                .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || inner.contains(&ch))
            && !text.contains("..")
            && !text.contains("__")
    };
    match package.split_once('/') {
        Some((vendor, name)) => part(vendor, &['.', '_', '-']) && part(name, &['.', '_', '-']),
        None => false,
    }
}

// --- progress -----------------------------------------------------------------

/// Progress goes to the log file and, inside the app, to the window.
#[derive(Clone)]
struct Reporter {
    app: Option<AppHandle>,
    log: PathBuf,
}

impl Reporter {
    fn line(&self, line: &str) {
        let line = line.trim_end();
        if line.is_empty() {
            return;
        }
        crate::logs::append_line(&self.log, line);
        if let Some(app) = &self.app {
            let _ = app.emit(PROGRESS_EVENT, Progress { line });
        }
    }
}

// --- Composer -----------------------------------------------------------------

fn composer_dir() -> Result<PathBuf, String> {
    Ok(get_app_data_paths()?.runtime_dir.join("composer"))
}

/// `composer` on PATH in CHAMP's terminal: a shim beside `composer.phar`.
fn write_shims(dir: &Path) -> Result<(), String> {
    let write = |name: &str, body: &str| {
        fs::write(dir.join(name), body).map_err(|e| format!("Failed to write {name}: {e}"))
    };
    if cfg!(windows) {
        write("composer.bat", "@php \"%~dp0composer.phar\" %*\r\n")?;
    } else {
        write(
            "composer",
            "#!/bin/sh\nexec php \"$(dirname \"$0\")/composer.phar\" \"$@\"\n",
        )?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(dir.join("composer"), fs::Permissions::from_mode(0o755))
                .map_err(|e| format!("Failed to mark composer executable: {e}"))?;
        }
    }
    Ok(())
}

/// The newest stable `/download/<version>/composer.phar` path from
/// getcomposer.org's `versions` feed.
fn composer_download_path(feed: &serde_json::Value) -> Option<String> {
    let path = feed["stable"][0]["path"].as_str()?;
    let ok = path.starts_with("/download/")
        && path.ends_with("/composer.phar")
        && !path.contains("..")
        && path
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || "/.-".contains(ch));
    ok.then(|| path.to_string())
}

/// The first 64-hex token of a `sha256sum` line.
fn parse_sha256sum(text: &str) -> Option<String> {
    let token = text.split_whitespace().next()?;
    (token.len() == 64 && token.chars().all(|ch| ch.is_ascii_hexdigit()))
        .then(|| token.to_ascii_lowercase())
}

/// `composer.phar`, downloading it on first use.
async fn ensure_composer(reporter: &Reporter) -> Result<PathBuf, String> {
    let dir = composer_dir()?;
    let phar = dir.join("composer.phar");
    if phar.is_file() {
        return Ok(phar);
    }
    reporter.line("Downloading Composer from getcomposer.org...");
    let client = crate::download::client(USER_AGENT)?;
    let feed: serde_json::Value = client
        .get(COMPOSER_VERSIONS_URL)
        .send()
        .await
        .and_then(|response| response.error_for_status())
        .map_err(|e| format!("Failed to look up Composer: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Failed to read the Composer version list: {e}"))?;
    let path = composer_download_path(&feed)
        .ok_or("getcomposer.org did not name a stable Composer release.")?;
    let url = format!("{COMPOSER_BASE_URL}{path}");
    let checksum_text = client
        .get(format!("{url}.sha256sum"))
        .send()
        .await
        .and_then(|response| response.error_for_status())
        .map_err(|e| format!("Failed to get Composer's checksum: {e}"))?
        .text()
        .await
        .map_err(|e| format!("Failed to get Composer's checksum: {e}"))?;
    let sha256 =
        parse_sha256sum(&checksum_text).ok_or("Composer's checksum file was not readable.")?;
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| format!("Failed to create {}: {e}", dir.display()))?;
    crate::download::download_verified(
        &client,
        &url,
        &phar,
        "Composer",
        &crate::download::Expected {
            sha256: Some(&sha256),
            size: None,
            max_bytes: COMPOSER_MAX_BYTES,
        },
        |_, _| {},
    )
    .await?;
    write_shims(&dir)?;
    reporter.line("Composer is ready.");
    Ok(phar)
}

/// Run `composer create-project <package> <name>` in the projects folder,
/// streaming its output.
fn composer_create(
    reporter: &Reporter,
    phar: &Path,
    projects_dir: &Path,
    package: &str,
    name: &str,
) -> Result<(), String> {
    crate::php_settings::ensure_cli_ini();
    let (php, php_ini) = crate::php_settings::php_cli()?;
    let base = get_app_data_paths()?.base_dir;

    let mut args: Vec<OsString> = Vec::new();
    if let Some(ini) = &php_ini {
        args.push("-c".into());
        args.push(ini.clone().into_os_string());
    }
    args.push(phar.as_os_str().to_owned());
    for arg in [
        "create-project",
        package,
        name,
        "--no-interaction",
        "--prefer-dist",
        "--no-progress",
        // Plain text: the window and the log show no color codes.
        "--no-ansi",
    ] {
        args.push(arg.into());
    }

    let mut path_dirs: Vec<PathBuf> = php.parent().map(Path::to_path_buf).into_iter().collect();
    if let Ok(dir) = composer_dir() {
        path_dirs.push(dir);
    }
    path_dirs.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));

    let mut command = Command::new(&php);
    command
        .args(&args)
        .current_dir(projects_dir)
        .env("COMPOSER_HOME", base.join("composer"))
        .env("COMPOSER_NO_INTERACTION", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Ok(joined) = std::env::join_paths(path_dirs) {
        command.env("PATH", joined);
    }
    // Scripts Composer runs (`@php artisan key:generate`) load the same ini.
    if let Some(dir) = php_ini.as_deref().and_then(Path::parent) {
        command.env("PHPRC", dir);
    }
    crate::process::command::hide_console(&mut command);
    crate::process::command::own_process_group(&mut command);

    reporter.line(&format!("composer create-project {package} {name}"));
    let mut child = command
        .spawn()
        .map_err(|e| format!("Failed to run Composer: {e}"))?;
    crate::process::job::bind_child_to_app_lifetime(&child);
    let (sender, receiver) = mpsc::channel::<String>();
    let mut readers = Vec::new();
    for pipe in [
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .flatten()
    {
        let sender = sender.clone();
        readers.push(thread::spawn(move || {
            crate::logs::for_each_line(pipe, |line| sender.send(line).is_ok());
        }));
    }
    drop(sender);

    let deadline = Instant::now() + COMPOSER_TIMEOUT;
    let mut last_lines: Vec<String> = Vec::new();
    let status = loop {
        // One line per turn, so steady output cannot hold off the time limit.
        match receiver.recv_timeout(OUTPUT_POLL) {
            Ok(line) => {
                reporter.line(&line);
                if !line.trim().is_empty() {
                    last_lines.push(line);
                    if last_lines.len() > 6 {
                        last_lines.remove(0);
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            // Both pipes are closed; only the exit is left to wait for.
            Err(mpsc::RecvTimeoutError::Disconnected) => thread::sleep(OUTPUT_POLL),
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                crate::process::command::kill_tree(&mut child);
                let _ = child.wait();
                return Err(format!(
                    "Composer took longer than {} minutes and was stopped.",
                    COMPOSER_TIMEOUT.as_secs() / 60
                ));
            }
            Ok(None) => {}
            Err(e) => return Err(format!("Failed to wait for Composer: {e}")),
        }
    };
    for reader in readers {
        let _ = reader.join();
    }
    for line in receiver.try_iter() {
        reporter.line(&line);
        last_lines.push(line);
    }
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "Composer could not create the project:\n{}",
            last_lines
                .iter()
                .rev()
                .take(4)
                .rev()
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        ))
    }
}

// --- WordPress ----------------------------------------------------------------

/// The release zip URL from WordPress.org's version-check answer.
fn wordpress_download_url(answer: &serde_json::Value) -> Option<String> {
    let url = answer["offers"][0]["download"].as_str()?;
    let version = url
        .strip_prefix(WORDPRESS_RELEASE_PREFIX)?
        .strip_suffix(".zip")?;
    let ok = !version.is_empty() && version.chars().all(|ch| ch.is_ascii_digit() || ch == '.');
    ok.then(|| url.to_string())
}

fn sha1_of(path: &Path) -> Result<String, String> {
    let mut file =
        fs::File::open(path).map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    let mut hasher = Sha1::new();
    let mut buffer = vec![0_u8; 1024 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

async fn install_wordpress(reporter: &Reporter, target: &Path) -> Result<(), String> {
    reporter.line("Looking up the latest WordPress...");
    let client = crate::download::client(USER_AGENT)?;
    let answer: serde_json::Value = client
        .get(WORDPRESS_VERSION_URL)
        .send()
        .await
        .and_then(|response| response.error_for_status())
        .map_err(|e| format!("Failed to look up WordPress: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Failed to read the WordPress version: {e}"))?;
    let url = wordpress_download_url(&answer)
        .ok_or("WordPress.org did not name a release to download.")?;
    let sha1_text = client
        .get(format!("{url}.sha1"))
        .send()
        .await
        .and_then(|response| response.error_for_status())
        .map_err(|e| format!("Failed to get the WordPress checksum: {e}"))?
        .text()
        .await
        .map_err(|e| format!("Failed to get the WordPress checksum: {e}"))?;
    let expected = sha1_text
        .split_whitespace()
        .next()
        .filter(|token| token.len() == 40 && token.chars().all(|ch| ch.is_ascii_hexdigit()))
        .ok_or("The WordPress checksum file was not readable.")?
        .to_ascii_lowercase();

    let paths = get_app_data_paths()?;
    tokio::fs::create_dir_all(&paths.downloads_dir)
        .await
        .map_err(|e| format!("Failed to create the downloads folder: {e}"))?;
    let zip = paths.downloads_dir.join("wordpress-quickapp.zip");
    reporter.line(&format!("Downloading {url}"));
    crate::download::download_verified(
        &client,
        &url,
        &zip,
        "WordPress",
        &crate::download::Expected {
            sha256: None,
            size: None,
            max_bytes: WORDPRESS_MAX_BYTES,
        },
        |_, _| {},
    )
    .await?;

    let target = target.to_path_buf();
    let outcome = tauri::async_runtime::spawn_blocking({
        let zip = zip.clone();
        move || -> Result<(), String> {
            crate::download::verify_checksum("WordPress (SHA-1)", &sha1_of(&zip)?, &expected)?;
            let staging = target.with_file_name(format!(
                ".quickapp-{}",
                target.file_name().unwrap_or_default().to_string_lossy()
            ));
            let _ = fs::remove_dir_all(&staging);
            fs::create_dir_all(&staging).map_err(|e| format!("Failed to unpack: {e}"))?;
            let result = crate::archive::extract_zip(&zip, &staging, |_| false).and_then(|()| {
                fs::rename(staging.join("wordpress"), &target)
                    .map_err(|e| format!("Failed to move WordPress into place: {e}"))
            });
            let _ = fs::remove_dir_all(&staging);
            result
        }
    })
    .await
    .map_err(|e| format!("Unpacking failed: {e}"))?;
    let _ = tokio::fs::remove_file(&zip).await;
    outcome?;
    reporter.line("WordPress unpacked.");
    Ok(())
}

// --- configuration files ------------------------------------------------------

/// Set `KEY=value` lines in a dotenv file: an existing (or commented-out)
/// line is replaced in place, a missing key is appended.
pub fn set_env_values(content: &str, pairs: &[(&str, String)]) -> String {
    let mut lines: Vec<String> = content.lines().map(str::to_string).collect();
    for (key, value) in pairs {
        let prefix = format!("{key}=");
        let position = lines.iter().position(|line| {
            line.trim_start()
                .trim_start_matches('#')
                .trim_start()
                .starts_with(&prefix)
        });
        let line = format!("{key}={value}");
        match position {
            Some(index) => lines[index] = line,
            None => lines.push(line),
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

fn random_phrase() -> Result<String, String> {
    const ALPHABET: &[u8] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!#%*+-.:;=?@^_~";
    let mut bytes = [0_u8; 64];
    getrandom::fill(&mut bytes).map_err(|e| format!("Failed to generate a key: {e}"))?;
    Ok(bytes
        .iter()
        .map(|byte| ALPHABET[usize::from(*byte) % ALPHABET.len()] as char)
        .collect())
}

/// `wp-config.php` from WordPress's sample, pointed at CHAMP's MySQL, with
/// fresh keys and salts.
pub fn wordpress_config(
    sample: &str,
    database: &str,
    port: u16,
    phrase: &mut impl FnMut() -> Result<String, String>,
) -> Result<String, String> {
    let mut config = sample
        .replacen("'database_name_here'", &format!("'{database}'"), 1)
        .replacen("'username_here'", "'root'", 1)
        .replacen("'password_here'", "''", 1)
        .replacen(
            "define( 'DB_HOST', 'localhost' );",
            &format!("define( 'DB_HOST', '127.0.0.1:{port}' );"),
            1,
        );
    while config.contains("'put your unique phrase here'") {
        config = config.replacen(
            "'put your unique phrase here'",
            &format!("'{}'", phrase()?),
            1,
        );
    }
    Ok(config)
}

/// Write the database settings into the new project, when CHAMP knows its
/// convention. Returns a note for the user.
fn configure_database(
    source: Source,
    template_id: &str,
    dir: &Path,
    engine: ServiceType,
    port: u16,
    database: &str,
) -> Result<Option<String>, String> {
    let postgresql = engine == ServiceType::PostgreSQL;
    match (source, template_id) {
        (Source::WordPress, _) if postgresql => Ok(Some(
            "WordPress needs MySQL: switch the database engine to MySQL, then run the WordPress installer.".into(),
        )),
        (Source::WordPress, _) => {
            let sample = fs::read_to_string(dir.join("wp-config-sample.php"))
                .map_err(|e| format!("Failed to read wp-config-sample.php: {e}"))?;
            let config = wordpress_config(&sample, database, port, &mut random_phrase)?;
            fs::write(dir.join("wp-config.php"), config)
                .map_err(|e| format!("Failed to write wp-config.php: {e}"))?;
            Ok(Some("wp-config.php is set up: open the site to run the WordPress installer.".into()))
        }
        (_, "laravel") => {
            let env_path = dir.join(".env");
            let content = fs::read_to_string(&env_path).unwrap_or_default();
            let pairs = [
                ("DB_CONNECTION", if postgresql { "pgsql" } else { "mysql" }.to_string()),
                ("DB_HOST", "127.0.0.1".to_string()),
                ("DB_PORT", port.to_string()),
                ("DB_DATABASE", database.to_string()),
                ("DB_USERNAME", if postgresql { "postgres" } else { "root" }.to_string()),
                ("DB_PASSWORD", String::new()),
            ];
            fs::write(&env_path, set_env_values(&content, &pairs))
                .map_err(|e| format!("Failed to update .env: {e}"))?;
            Ok(Some(
                ".env points at the new database: run `php artisan migrate` in CHAMP's terminal (Ctrl+T)."
                    .into(),
            ))
        }
        _ => Ok(Some(
            "Database created. Copy the connection lines for this framework from the Project configuration tab."
                .into(),
        )),
    }
}

// --- the command --------------------------------------------------------------

struct BusyGuard;

impl Drop for BusyGuard {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::SeqCst);
    }
}

async fn create(app: &AppHandle, request: QuickAppRequest) -> Result<QuickAppResult, String> {
    let name = request.name.trim().to_string();
    validate_name(&name)?;
    let source = template(&request.template)
        .ok_or_else(|| format!("Unknown template `{}`.", request.template))?;
    let package = match source {
        Source::Composer(package) => Some(package.to_string()),
        Source::CustomComposer => {
            let package = request
                .package
                .as_deref()
                .unwrap_or_default()
                .trim()
                .to_lowercase();
            if !valid_package(&package) {
                return Err(format!(
                    "`{package}` is not a Composer package name. Use vendor/package, for example laravel/laravel."
                ));
            }
            Some(package)
        }
        _ => None,
    };

    let paths = get_app_data_paths()?;
    fs::create_dir_all(&paths.projects_dir)
        .map_err(|e| format!("Failed to create the projects folder: {e}"))?;
    let target = paths.projects_dir.join(&name);
    if target.exists() {
        return Err(format!("A project folder named `{name}` already exists."));
    }
    fs::create_dir_all(&paths.logs_dir)
        .map_err(|e| format!("Failed to create logs folder: {e}"))?;
    let reporter = Reporter {
        app: Some(app.clone()),
        log: paths.logs_dir.join("quick-app.log"),
    };
    reporter.line(&format!(
        "--- New project `{name}` ({}) ---",
        request.template
    ));

    // Created here, so on failure only our own folder is removed.
    let made = match (source, &package) {
        (Source::Blank, _) => {
            fs::create_dir_all(&target).map_err(|e| format!("Failed to create {name}: {e}"))?;
            fs::write(
                target.join("index.php"),
                format!("<?php\n\necho 'Hello from {name}';\n"),
            )
            .map_err(|e| format!("Failed to write index.php: {e}"))
        }
        (Source::WordPress, _) => install_wordpress(&reporter, &target).await,
        (_, Some(package)) => {
            let phar = ensure_composer(&reporter).await?;
            let projects_dir = paths.projects_dir.clone();
            let package = package.clone();
            let project = name.clone();
            let reporter = reporter.clone();
            tauri::async_runtime::spawn_blocking(move || {
                composer_create(&reporter, &phar, &projects_dir, &package, &project)
            })
            .await
            .map_err(|e| format!("Composer task failed: {e}"))?
        }
        _ => Err("This template needs a Composer package.".to_string()),
    };
    if let Err(error) = made {
        reporter.line(&error);
        if target.is_dir() {
            let _ = fs::remove_dir_all(&target);
        }
        return Err(error);
    }

    let mut notes = Vec::new();
    let mut database = None;
    if request.create_database {
        match crate::dbbackup::running_database(app).await {
            Some((engine, port)) => {
                let db_name = crate::envprofile::database_name_for(&name);
                let created = tauri::async_runtime::spawn_blocking({
                    let db_name = db_name.clone();
                    move || db::create_database(engine, port, &db_name)
                })
                .await
                .map_err(|e| format!("Database task failed: {e}"))?;
                match created {
                    Ok(_) => {
                        reporter.line(&format!("Database `{db_name}` is ready."));
                        match configure_database(
                            source,
                            &request.template,
                            &target,
                            engine,
                            port,
                            &db_name,
                        ) {
                            Ok(note) => notes.extend(note),
                            Err(error) => notes.push(error),
                        }
                        database = Some(db_name);
                    }
                    Err(error) => notes.push(format!("The database was not created: {error}")),
                }
            }
            None => notes.push(
                "The database is not running, so no database was created. Start the stack and create it in the web database manager (or ask an AI agent to)."
                    .into(),
            ),
        }
    }
    if matches!(source, Source::WordPress) && database.is_none() {
        notes.push("Open the site to run the WordPress installer.".into());
    }

    let settings = AppSettings::load();
    let url = crate::projects::site_url(
        &name,
        crate::process::manager::web_ports(settings.web_port),
        settings.project_domains,
    );
    for note in &notes {
        reporter.line(note);
    }
    reporter.line(&format!("Done: {url}"));
    Ok(QuickAppResult {
        project: name,
        path: target,
        url,
        database,
        notes,
    })
}

#[tauri::command]
pub fn get_quick_app_templates() -> Vec<TemplateInfo> {
    templates()
}

/// Create a project folder from a template (see the module docs).
#[tauri::command]
pub async fn create_quick_app(
    app: AppHandle,
    request: QuickAppRequest,
) -> Result<QuickAppResult, String> {
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("Another project is being created. Wait for it to finish.".to_string());
    }
    let _guard = BusyGuard;
    create(&app, request).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_names_must_be_domain_labels() {
        for good in ["shop", "my-shop", "a1", "blog2026"] {
            assert!(validate_name(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "Shop",
            "1shop",
            "-shop",
            "shop-",
            "my_shop",
            "my shop",
            "../x",
            "phpmyadmin",
            "adminer",
        ] {
            assert!(validate_name(bad).is_err(), "{bad:?}");
        }
        assert!(validate_name(&"a".repeat(64)).is_err());
    }

    #[test]
    fn composer_package_names_follow_composer_rules() {
        for good in ["laravel/laravel", "symfony/skeleton", "my.vendor/my-app_2"] {
            assert!(valid_package(good), "{good}");
        }
        for bad in [
            "laravel",
            "Laravel/Laravel",
            "a/b/c",
            "vendor/",
            "/pkg",
            "vendor/pkg; rm -rf /",
            "vendor/-pkg",
            "vendor/pkg --dev",
            "../x/y",
        ] {
            assert!(!valid_package(bad), "{bad}");
        }
    }

    #[test]
    fn every_template_is_listed_once() {
        let list = templates();
        assert_eq!(list.len(), TEMPLATES.len());
        assert!(list
            .iter()
            .any(|t| t.id == "laravel" && t.package == Some("laravel/laravel")));
        assert!(list
            .iter()
            .any(|t| t.id == "wordpress" && !t.needs_composer));
        assert!(template("node").is_none());
    }

    #[test]
    fn composer_feed_and_checksum_are_parsed_strictly() {
        let feed = serde_json::json!({ "stable": [{ "path": "/download/2.11.3/composer.phar", "version": "2.11.3" }] });
        assert_eq!(
            composer_download_path(&feed).as_deref(),
            Some("/download/2.11.3/composer.phar")
        );
        let evil = serde_json::json!({ "stable": [{ "path": "//evil.example/composer.phar" }] });
        assert_eq!(composer_download_path(&evil), None);
        let hash = "04F8B003DA4E3A2459056591FBFEBD02B4DC3E5ADEB158616B90CF55A65113EC";
        assert_eq!(
            parse_sha256sum(&format!("{hash}  composer.phar\n")).as_deref(),
            Some(hash.to_ascii_lowercase().as_str())
        );
        assert_eq!(parse_sha256sum("<!DOCTYPE html>"), None);
    }

    #[test]
    fn wordpress_url_must_be_an_official_release_zip() {
        let ok = serde_json::json!({ "offers": [{ "download": "https://downloads.wordpress.org/release/wordpress-7.1.5.zip" }] });
        assert_eq!(
            wordpress_download_url(&ok).as_deref(),
            Some("https://downloads.wordpress.org/release/wordpress-7.1.5.zip")
        );
        for bad in [
            "https://example.com/wordpress-7.1.5.zip",
            "https://downloads.wordpress.org/release/wordpress-7.1.5-no-content.zip",
            "http://downloads.wordpress.org/release/wordpress-7.1.5.zip",
        ] {
            let answer = serde_json::json!({ "offers": [{ "download": bad }] });
            assert_eq!(wordpress_download_url(&answer), None, "{bad}");
        }
    }

    #[test]
    fn env_values_replace_commented_lines_and_append_missing_ones() {
        let content =
            "APP_NAME=Laravel\nDB_CONNECTION=sqlite\n# DB_HOST=127.0.0.1\n# DB_DATABASE=laravel\n";
        let out = set_env_values(
            content,
            &[
                ("DB_CONNECTION", "mysql".to_string()),
                ("DB_HOST", "127.0.0.1".to_string()),
                ("DB_DATABASE", "shop".to_string()),
                ("DB_PASSWORD", String::new()),
            ],
        );
        assert_eq!(
            out,
            "APP_NAME=Laravel\nDB_CONNECTION=mysql\nDB_HOST=127.0.0.1\nDB_DATABASE=shop\nDB_PASSWORD=\n"
        );
    }

    /// Network and an installed CHAMP PHP: downloads Composer into CHAMP's
    /// runtime folder (as the feature does), creates a Slim skeleton and a
    /// WordPress folder inside a temp directory.
    #[test]
    #[ignore]
    fn live_composer_and_wordpress_templates() {
        let temp = tempfile::tempdir().unwrap();
        let reporter = Reporter {
            app: None,
            log: temp.path().join("quick-app.log"),
        };
        let phar = tauri::async_runtime::block_on(ensure_composer(&reporter)).unwrap();
        composer_create(&reporter, &phar, temp.path(), "slim/slim-skeleton", "demo").unwrap();
        assert!(temp.path().join("demo/vendor/autoload.php").is_file());
        assert!(temp.path().join("demo/public/index.php").is_file());

        let wordpress = temp.path().join("blog");
        tauri::async_runtime::block_on(install_wordpress(&reporter, &wordpress)).unwrap();
        assert!(wordpress.join("wp-config-sample.php").is_file());
        assert!(wordpress.join("wp-includes").is_dir());
        // The unpack staging folder is gone.
        assert!(!temp.path().join(".quickapp-blog").exists());
    }

    #[test]
    fn wordpress_config_points_at_champ_mysql_with_fresh_salts() {
        let sample = "define( 'DB_NAME', 'database_name_here' );\n\
            define( 'DB_USER', 'username_here' );\n\
            define( 'DB_PASSWORD', 'password_here' );\n\
            define( 'DB_HOST', 'localhost' );\n\
            define( 'AUTH_KEY',         'put your unique phrase here' );\n\
            define( 'SECURE_AUTH_KEY',  'put your unique phrase here' );\n";
        let mut counter = 0;
        let config = wordpress_config(sample, "shop", 3307, &mut || {
            counter += 1;
            Ok(format!("salt{counter}"))
        })
        .unwrap();
        assert!(config.contains("'DB_NAME', 'shop'"));
        assert!(config.contains("'DB_USER', 'root'"));
        assert!(config.contains("'DB_PASSWORD', ''"));
        assert!(config.contains("'DB_HOST', '127.0.0.1:3307'"));
        assert!(config.contains("'salt1'") && config.contains("'salt2'"));
        assert!(!config.contains("put your unique phrase here"));
        let phrase = random_phrase().unwrap();
        assert_eq!(phrase.len(), 64);
        assert!(!phrase.contains(['\'', '\\']));
    }
}
