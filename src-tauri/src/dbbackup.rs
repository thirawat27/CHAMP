//! Database backups: plain SQL dumps of the running engine's user databases
//! made with the bundled `mysqldump` / `pg_dump`, restored with `mysql` / `psql`.
//!
//! Files live in `<data>/backups/` (made by the user, never pruned) and
//! `<data>/backups/auto/` (made on the schedule in Settings, pruned to the
//! newest `keep` per database). A file is named
//! `<engine>_<database>_<UTC yyyymmdd-hhmmss>.sql`, so the list needs no index
//! file and a copied-in dump shows up as long as its name follows the pattern.
//!
//! Restoring writes over the target database, so it is a UI-only action and
//! saves a copy of the current data first. Agents may list and make backups
//! but never restore or delete one.

use crate::agent::database as db;
use crate::config::{AppSettings, DatabaseBackupSettings};
use crate::logs::append_line;
use crate::process::runner::run_with_manager;
use crate::process::{ServiceMap, ServiceState, ServiceType};
use crate::runtime::locator::get_app_data_paths;
use serde::Serialize;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::AppHandle;

const AUTO_DIR: &str = "auto";
/// Touched after each automatic run; its age decides the next one.
const LAST_RUN_FILE: &str = ".last-run";
const EXTENSION: &str = "sql";
/// A dump or restore that runs longer than this is stopped.
const TOOL_TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// How often the scheduler checks whether an automatic run is due.
const SCHEDULER_TICK: Duration = Duration::from_secs(5 * 60);
/// The first check waits for the stack to come up after launch.
const SCHEDULER_FIRST_DELAY: Duration = Duration::from_secs(90);
pub const INTERVAL_HOURS_RANGE: (u32, u32) = (1, 168);
pub const KEEP_RANGE: (u32, u32) = (1, 100);

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct BackupEntry {
    /// File name only; with `auto` it names the file for restore and delete.
    pub file: String,
    pub path: PathBuf,
    /// `mysql` or `postgresql`.
    pub engine: String,
    pub database: String,
    pub size: u64,
    /// Last modified time, milliseconds since the Unix epoch.
    pub modified_ms: u64,
    pub auto: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct BackupsOverview {
    pub folder: PathBuf,
    pub entries: Vec<BackupEntry>,
    pub settings: DatabaseBackupSettings,
    /// The selected engine (`mysql` / `postgresql`).
    pub engine: String,
    pub running: bool,
    /// User databases of the running engine; empty while it is stopped.
    pub databases: Vec<String>,
    pub last_auto_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RestoreOutcome {
    pub database: String,
    /// The copy of the target's previous data, when it existed.
    pub safety_backup: Option<BackupEntry>,
}

// --- names and folders --------------------------------------------------------

fn engine_key(engine: ServiceType) -> &'static str {
    if engine == ServiceType::PostgreSQL {
        "postgresql"
    } else {
        "mysql"
    }
}

fn engine_from_key(key: &str) -> Option<ServiceType> {
    match key {
        "mysql" => Some(ServiceType::MySQL),
        "postgresql" => Some(ServiceType::PostgreSQL),
        _ => None,
    }
}

fn selected_engine() -> ServiceType {
    if AppSettings::load().package_selection.is_postgresql() {
        ServiceType::PostgreSQL
    } else {
        ServiceType::MySQL
    }
}

pub fn backups_dir() -> Result<PathBuf, String> {
    Ok(get_app_data_paths()?.base_dir.join("backups"))
}

fn folder(root: &Path, auto: bool) -> PathBuf {
    if auto {
        root.join(AUTO_DIR)
    } else {
        root.to_path_buf()
    }
}

/// Days since 1970-01-01 to a (year, month, day) civil date (proleptic
/// Gregorian; Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// `yyyymmdd-hhmmss` in UTC.
fn utc_stamp(secs: u64) -> String {
    let (year, month, day) = civil_from_days((secs / 86_400) as i64);
    let rem = secs % 86_400;
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        rem / 3_600,
        rem % 3_600 / 60,
        rem % 60
    )
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn file_name(engine: ServiceType, database: &str, stamp: &str) -> String {
    format!("{}_{database}_{stamp}.{EXTENSION}", engine_key(engine))
}

/// `(engine, database)` from a backup file name, or `None` when the name does
/// not follow the pattern (or could reach outside the folder).
fn parse_file_name(name: &str) -> Option<(ServiceType, String)> {
    if name.contains(['/', '\\']) || name.contains("..") {
        return None;
    }
    let stem = name.strip_suffix(&format!(".{EXTENSION}"))?;
    let (engine, rest) = stem.split_once('_')?;
    let (database, stamp) = rest.rsplit_once('_')?;
    let engine = engine_from_key(engine)?;
    let stamp_ok = !stamp.is_empty() && stamp.chars().all(|ch| ch.is_ascii_digit() || ch == '-');
    (stamp_ok && validate_name(database).is_ok()).then(|| (engine, database.to_string()))
}

/// Database names a backup can carry: wider than `create_database`'s rule,
/// because existing databases often have hyphens (`e-commerce`). Only
/// characters that need no quoting in a file name or inside backticks/double
/// quotes, and never a leading `-` (the tools would read it as an option).
pub fn validate_name(name: &str) -> Result<(), String> {
    let valid = !name.is_empty()
        && name.len() <= 63
        && !name.starts_with('-')
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '$'));
    if valid {
        Ok(())
    } else {
        Err(format!(
            "CHAMP can back up databases named with letters, digits, `_`, `-`, or `$` only (got `{name}`)."
        ))
    }
}

fn entry_for(path: &Path, auto: bool) -> Option<BackupEntry> {
    let file = path.file_name()?.to_str()?.to_string();
    let (engine, database) = parse_file_name(&file)?;
    let meta = fs::metadata(path).ok().filter(|meta| meta.is_file())?;
    let modified_ms = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    Some(BackupEntry {
        file,
        path: path.to_path_buf(),
        engine: engine_key(engine).to_string(),
        database,
        size: meta.len(),
        modified_ms,
        auto,
    })
}

/// Every backup in `root` and `root/auto`, newest first.
pub fn list_in(root: &Path) -> Vec<BackupEntry> {
    let mut entries: Vec<BackupEntry> = [false, true]
        .into_iter()
        .flat_map(|auto| {
            fs::read_dir(folder(root, auto))
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(move |item| entry_for(&item.path(), auto))
        })
        .collect();
    entries.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms).then(b.file.cmp(&a.file)));
    entries
}

/// The existing backup named `file` (a bare file name from the list).
fn resolve(root: &Path, file: &str, auto: bool) -> Result<BackupEntry, String> {
    if parse_file_name(file).is_none() {
        return Err(format!("`{file}` is not a CHAMP backup file name."));
    }
    entry_for(&folder(root, auto).join(file), auto)
        .ok_or_else(|| format!("The backup `{file}` no longer exists."))
}

/// A path for a new dump that no other file uses yet.
fn new_backup_path(dir: &Path, engine: ServiceType, database: &str) -> PathBuf {
    let stamp = utc_stamp(now_secs());
    let mut path = dir.join(file_name(engine, database, &stamp));
    let mut counter = 2;
    while path.exists() {
        path = dir.join(file_name(engine, database, &format!("{stamp}-{counter}")));
        counter += 1;
    }
    path
}

/// Delete the oldest automatic dumps beyond `keep` for each database.
/// Returns how many were deleted.
pub fn prune_auto(root: &Path, keep: u32) -> usize {
    let mut auto: Vec<BackupEntry> = list_in(root).into_iter().filter(|e| e.auto).collect();
    // Newest first already; count per (engine, database).
    let mut seen: std::collections::HashMap<(String, String), u32> = Default::default();
    let mut removed = 0;
    for entry in auto.drain(..) {
        let count = seen
            .entry((entry.engine.clone(), entry.database.clone()))
            .or_insert(0);
        *count += 1;
        if *count > keep && fs::remove_file(&entry.path).is_ok() {
            removed += 1;
        }
    }
    removed
}

// --- running the tools --------------------------------------------------------

/// Run a prepared command (stdin/stdout already set) with the shared timeout,
/// returning its error output on failure.
fn run_tool(mut command: Command, label: &str) -> Result<(), String> {
    command.stderr(Stdio::piped());
    crate::process::command::hide_console(&mut command);
    let mut child = command
        .spawn()
        .map_err(|e| format!("Failed to run {label}: {e}"))?;
    let stderr = child.stderr.take();
    let reader = thread::spawn(move || {
        let mut text = String::new();
        if let Some(mut pipe) = stderr {
            let _ = pipe.read_to_string(&mut text);
        }
        text
    });
    let deadline = Instant::now() + TOOL_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "{label} took longer than {} minutes and was stopped.",
                    TOOL_TIMEOUT.as_secs() / 60
                ));
            }
            Ok(None) => thread::sleep(Duration::from_millis(200)),
            Err(e) => return Err(format!("Failed to wait for {label}: {e}")),
        }
    };
    let errors = reader.join().unwrap_or_default();
    if status.success() {
        return Ok(());
    }
    // The clients warn about a password on the command line even when it is empty.
    let message: Vec<&str> = errors
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.contains("Using a password"))
        .collect();
    Err(if message.is_empty() {
        format!("{label} failed ({status}).")
    } else {
        format!("{label} failed: {}", message.join(" "))
    })
}

fn mysql_connection_args(port: u16) -> Vec<String> {
    vec![
        "--protocol=TCP".into(),
        "-h".into(),
        "127.0.0.1".into(),
        "-P".into(),
        port.to_string(),
        "-u".into(),
        "root".into(),
        "--password=".into(),
    ]
}

fn postgresql_connection_args(port: u16) -> Vec<String> {
    vec![
        "-h".into(),
        "127.0.0.1".into(),
        "-p".into(),
        port.to_string(),
        "-U".into(),
        "postgres".into(),
        "-w".into(),
    ]
}

/// Dump one database into `dest` (written as `<dest>.part`, then renamed).
fn dump(engine: ServiceType, port: u16, database: &str, dest: &Path) -> Result<(), String> {
    validate_name(database)?;
    let partial = crate::download::partial_path(dest);
    let label = format!("Backing up `{database}`");
    let mut command;
    if engine == ServiceType::PostgreSQL {
        command = Command::new(db::client_binary(engine, Some("pg_dump"))?);
        command
            .args(postgresql_connection_args(port))
            .args([
                "--no-owner",
                "--no-privileges",
                "--clean",
                "--if-exists",
                "--encoding=UTF8",
                "-f",
            ])
            .arg(&partial)
            .arg(database)
            .env("PGCONNECT_TIMEOUT", "5")
            .stdout(Stdio::null());
    } else {
        command = Command::new(db::client_binary(engine, Some("mysqldump"))?);
        command
            .args(mysql_connection_args(port))
            // No --connect-timeout: only the `mysql` client knows it.
            .args([
                // A GTID line cannot be replayed on the server it came from.
                "--set-gtid-purged=OFF",
                "--single-transaction",
                "--routines",
                "--triggers",
                "--events",
                "--hex-blob",
                "--no-tablespaces",
                "--default-character-set=utf8mb4",
            ])
            .arg(format!("--result-file={}", partial.display()))
            .arg(database)
            .stdout(Stdio::null());
    }
    command.stdin(Stdio::null());
    let outcome = run_tool(command, &label).and_then(|()| {
        fs::rename(&partial, dest).map_err(|e| format!("Failed to save the backup: {e}"))
    });
    if outcome.is_err() {
        let _ = fs::remove_file(&partial);
    }
    outcome
}

/// Back up one database into the manual or automatic folder.
pub fn backup_one(
    root: &Path,
    engine: ServiceType,
    port: u16,
    database: &str,
    auto: bool,
) -> Result<BackupEntry, String> {
    validate_name(database)?;
    let dir = folder(root, auto);
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create {}: {e}", dir.display()))?;
    let dest = new_backup_path(&dir, engine, database);
    dump(engine, port, database, &dest)?;
    entry_for(&dest, auto).ok_or_else(|| "The backup file was not written.".to_string())
}

/// Back up `database`, or every user database when `None`. Returns the new
/// files and the failures (one message per database).
pub fn backup_many(
    root: &Path,
    engine: ServiceType,
    port: u16,
    database: Option<&str>,
    auto: bool,
) -> Result<(Vec<BackupEntry>, Vec<String>), String> {
    let names = match database {
        Some(name) => vec![name.to_string()],
        None => db::list(engine, port)?,
    };
    let mut made = Vec::new();
    let mut failed = Vec::new();
    for name in names {
        match backup_one(root, engine, port, &name, auto) {
            Ok(entry) => made.push(entry),
            Err(error) => failed.push(error),
        }
    }
    Ok((made, failed))
}

fn database_exists(engine: ServiceType, port: u16, name: &str) -> Result<bool, String> {
    let ignore_case = engine == ServiceType::MySQL && !cfg!(target_os = "linux");
    Ok(db::list(engine, port)?.iter().any(|existing| {
        if ignore_case {
            existing.eq_ignore_ascii_case(name)
        } else {
            existing == name
        }
    }))
}

/// Load `entry` into `database` (created when missing). An existing target is
/// backed up first.
pub fn restore(
    root: &Path,
    entry: &BackupEntry,
    engine: ServiceType,
    port: u16,
    database: &str,
) -> Result<RestoreOutcome, String> {
    validate_name(database)?;
    if entry.engine != engine_key(engine) {
        return Err(format!(
            "This backup was made with {}, but CHAMP is running {}. Switch the database engine in Settings first.",
            if entry.engine == "postgresql" { "PostgreSQL" } else { "MySQL" },
            engine.display_name()
        ));
    }
    let safety_backup = if database_exists(engine, port, database)? {
        Some(backup_one(root, engine, port, database, false)?)
    } else {
        // `validate_name` leaves no character that needs escaping inside the quotes.
        let sql = if engine == ServiceType::PostgreSQL {
            format!("CREATE DATABASE \"{database}\"")
        } else {
            format!(
                "CREATE DATABASE IF NOT EXISTS `{database}` CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci"
            )
        };
        db::execute(engine, port, &sql)?;
        None
    };

    let label = format!("Restoring into `{database}`");
    let mut command;
    if engine == ServiceType::PostgreSQL {
        command = Command::new(db::client_binary(engine, None)?);
        command
            .args(postgresql_connection_args(port))
            .args(["-d", database, "-q", "-v", "ON_ERROR_STOP=1", "-f"])
            .arg(&entry.path)
            .env("PGCONNECT_TIMEOUT", "5")
            .stdin(Stdio::null());
    } else {
        let input = File::open(&entry.path)
            .map_err(|e| format!("Failed to open {}: {e}", entry.path.display()))?;
        command = Command::new(db::client_binary(engine, None)?);
        command
            .args(mysql_connection_args(port))
            .args(["--connect-timeout=5", "--default-character-set=utf8mb4"])
            .arg(database)
            .stdin(Stdio::from(input));
    }
    command.stdout(Stdio::null());
    run_tool(command, &label)?;
    Ok(RestoreOutcome {
        database: database.to_string(),
        safety_backup,
    })
}

// --- settings and schedule ----------------------------------------------------

pub fn validate_settings(settings: &DatabaseBackupSettings) -> Result<(), String> {
    let (min_hours, max_hours) = INTERVAL_HOURS_RANGE;
    let (min_keep, max_keep) = KEEP_RANGE;
    if !(min_hours..=max_hours).contains(&settings.interval_hours) {
        return Err(format!(
            "Backup interval must be {min_hours}-{max_hours} hours."
        ));
    }
    if !(min_keep..=max_keep).contains(&settings.keep) {
        return Err(format!(
            "Keep between {min_keep} and {max_keep} automatic backups per database."
        ));
    }
    Ok(())
}

fn last_auto_run(root: &Path) -> Option<SystemTime> {
    fs::metadata(folder(root, true).join(LAST_RUN_FILE))
        .and_then(|meta| meta.modified())
        .ok()
}

fn to_ms(time: SystemTime) -> Option<u64> {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_millis() as u64)
}

/// An automatic run is due when none ran yet or the last one is older than
/// the interval (a clock moved backwards counts as due).
pub fn auto_due(last: Option<SystemTime>, interval_hours: u32, now: SystemTime) -> bool {
    match last {
        None => true,
        Some(last) => now
            .duration_since(last)
            .map(|age| age >= Duration::from_secs(u64::from(interval_hours) * 3_600))
            .unwrap_or(true),
    }
}

fn running_engine(statuses: &ServiceMap) -> Option<(ServiceType, u16)> {
    let engine = selected_engine();
    statuses
        .get(&engine)
        .filter(|info| info.state == ServiceState::Running)
        .map(|info| (engine, info.port))
}

/// The selected database engine and its port, while it is running.
pub async fn running_database(app: &AppHandle) -> Option<(ServiceType, u16)> {
    statuses(app)
        .await
        .ok()
        .and_then(|map| running_engine(&map))
}

async fn statuses(app: &AppHandle) -> Result<ServiceMap, String> {
    run_with_manager(app, |manager| {
        manager.update_health();
        manager.get_all_statuses()
    })
    .await
}

fn log_path() -> Option<PathBuf> {
    get_app_data_paths()
        .ok()
        .map(|paths| paths.logs_dir.join("database-backup.log"))
}

fn log(line: &str) {
    if let Some(path) = log_path() {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        append_line(&path, &format!("[{}Z] {line}", utc_stamp(now_secs())));
    }
}

/// One automatic run when it is due and the database is running.
fn run_auto_if_due(engine: ServiceType, port: u16) -> Result<(), String> {
    let settings = AppSettings::load().database_backup;
    let root = backups_dir()?;
    if !settings.auto
        || !auto_due(
            last_auto_run(&root),
            settings.interval_hours,
            SystemTime::now(),
        )
    {
        return Ok(());
    }
    let (made, failed) = backup_many(&root, engine, port, None, true)?;
    let removed = prune_auto(&root, settings.keep);
    // Stamp even after failures, so a broken database is retried on the next
    // interval rather than every few minutes.
    let stamp = folder(&root, true).join(LAST_RUN_FILE);
    fs::create_dir_all(folder(&root, true)).map_err(|e| e.to_string())?;
    fs::write(&stamp, utc_stamp(now_secs())).map_err(|e| e.to_string())?;
    log(&format!(
        "Automatic backup: {} database(s) saved, {} old file(s) removed.",
        made.len(),
        removed
    ));
    for error in &failed {
        log(error);
    }
    Ok(())
}

/// Background loop: every few minutes, back up all databases when the
/// schedule in Settings says a run is due and the database is running.
pub fn spawn_scheduler(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SCHEDULER_FIRST_DELAY).await;
        loop {
            if AppSettings::load().database_backup.auto {
                if let Ok(map) = statuses(&app).await {
                    if let Some((engine, port)) = running_engine(&map) {
                        let outcome = tauri::async_runtime::spawn_blocking(move || {
                            run_auto_if_due(engine, port)
                        })
                        .await;
                        if let Ok(Err(error)) = outcome {
                            log(&format!("Automatic backup failed: {error}"));
                        }
                    }
                }
            }
            tokio::time::sleep(SCHEDULER_TICK).await;
        }
    });
}

// --- IPC ----------------------------------------------------------------------

async fn blocking<T: Send + 'static>(
    task: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|e| format!("Backup task failed: {e}"))?
}

/// The running engine and its port, or a message for the user.
async fn require_running(app: &AppHandle) -> Result<(ServiceType, u16), String> {
    let map = statuses(app).await?;
    running_engine(&map).ok_or_else(|| {
        format!(
            "{} is not running. Start the stack first.",
            selected_engine().display_name()
        )
    })
}

pub async fn overview(app: &AppHandle) -> Result<BackupsOverview, String> {
    let running = statuses(app)
        .await
        .ok()
        .and_then(|map| running_engine(&map));
    blocking(move || {
        let root = backups_dir()?;
        let databases = match running {
            Some((engine, port)) => db::list(engine, port).unwrap_or_default(),
            None => Vec::new(),
        };
        Ok(BackupsOverview {
            entries: list_in(&root),
            last_auto_ms: last_auto_run(&root).and_then(to_ms),
            folder: root,
            settings: AppSettings::load().database_backup,
            engine: engine_key(selected_engine()).to_string(),
            running: running.is_some(),
            databases,
        })
    })
    .await
}

/// Back up one database (or all of them) now, into the manual folder.
pub async fn backup_now(
    app: &AppHandle,
    database: Option<String>,
) -> Result<Vec<BackupEntry>, String> {
    let database = database
        .map(|name| name.trim().to_string())
        .filter(|n| !n.is_empty());
    if let Some(name) = &database {
        validate_name(name)?;
    }
    let (engine, port) = require_running(app).await?;
    blocking(move || {
        let root = backups_dir()?;
        let (made, failed) = backup_many(&root, engine, port, database.as_deref(), false)?;
        if !failed.is_empty() {
            return Err(failed.join("\n"));
        }
        if made.is_empty() {
            return Err("There are no databases to back up yet.".to_string());
        }
        Ok(made)
    })
    .await
}

#[tauri::command]
pub async fn get_backups(app: AppHandle) -> Result<BackupsOverview, String> {
    overview(&app).await
}

#[tauri::command]
pub async fn backup_database(
    app: AppHandle,
    database: Option<String>,
) -> Result<Vec<BackupEntry>, String> {
    backup_now(&app, database).await
}

/// Load a backup into `database` (default: the database it was made from).
#[tauri::command]
pub async fn restore_backup(
    app: AppHandle,
    file: String,
    auto: bool,
    database: Option<String>,
) -> Result<RestoreOutcome, String> {
    let (engine, port) = require_running(&app).await?;
    blocking(move || {
        let root = backups_dir()?;
        let entry = resolve(&root, &file, auto)?;
        let target = database
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| entry.database.clone());
        restore(&root, &entry, engine, port, &target)
    })
    .await
}

/// Delete one backup file (the UI asks first).
#[tauri::command]
pub async fn delete_backup(file: String, auto: bool) -> Result<(), String> {
    blocking(move || {
        let root = backups_dir()?;
        let entry = resolve(&root, &file, auto)?;
        fs::remove_file(&entry.path).map_err(|e| format!("Failed to delete {file}: {e}"))
    })
    .await
}

#[tauri::command]
pub async fn set_backup_settings(
    settings: DatabaseBackupSettings,
) -> Result<DatabaseBackupSettings, String> {
    validate_settings(&settings)?;
    blocking(move || {
        let saved = AppSettings::update(|stored| stored.database_backup = settings)?;
        Ok(saved.database_backup)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_stamps_follow_the_calendar() {
        assert_eq!(utc_stamp(0), "19700101-000000");
        // 2000-02-29, a leap day in a century leap year.
        assert_eq!(utc_stamp(951_782_400 + 3_661), "20000229-010101");
        assert_eq!(utc_stamp(1_798_761_599), "20261231-235959");
    }

    /// Needs CHAMP's MySQL running on 3306: dumps every user database into a
    /// temp folder, restores one into a scratch database, compares the table
    /// lists, and drops the scratch database again.
    #[test]
    #[ignore]
    fn live_mysql_backup_and_restore_round_trip() {
        let temp = tempfile::tempdir().unwrap();
        let (engine, port) = (ServiceType::MySQL, 3306);
        let (made, failed) = backup_many(temp.path(), engine, port, None, false).unwrap();
        assert!(failed.is_empty(), "{failed:?}");
        assert!(!made.is_empty(), "no user databases to test with");
        for entry in &made {
            let text = fs::read_to_string(&entry.path).unwrap();
            assert!(text.contains("-- MySQL dump"), "{}", entry.file);
        }

        let source = &made[0];
        let scratch = "champ_selftest_restore";
        let _ = db::execute(
            engine,
            port,
            &format!("DROP DATABASE IF EXISTS `{scratch}`"),
        );
        let outcome = restore(temp.path(), source, engine, port, scratch);
        let tables = |name: &str| {
            db::execute(
                engine,
                port,
                &format!("SELECT table_name FROM information_schema.tables WHERE table_schema = '{name}' ORDER BY table_name"),
            )
            .unwrap()
        };
        let restored = tables(scratch);
        let original = tables(&source.database);
        db::execute(engine, port, &format!("DROP DATABASE `{scratch}`")).unwrap();
        let outcome = outcome.unwrap();
        assert!(outcome.safety_backup.is_none());
        assert_eq!(restored, original);
    }

    #[test]
    fn file_names_round_trip_and_reject_paths() {
        let name = file_name(ServiceType::MySQL, "my_app", "20261202-101500");
        assert_eq!(name, "mysql_my_app_20261202-101500.sql");
        assert_eq!(
            parse_file_name(&name),
            Some((ServiceType::MySQL, "my_app".to_string()))
        );
        assert_eq!(
            parse_file_name("postgresql_shop_20261202-101500-2.sql"),
            Some((ServiceType::PostgreSQL, "shop".to_string()))
        );
        // Existing databases often carry hyphens.
        assert_eq!(
            parse_file_name("mysql_e-commerce_20261202-101500.sql"),
            Some((ServiceType::MySQL, "e-commerce".to_string()))
        );
        for bad in [
            "mysql_app.sql",
            "redis_app_20261202-101500.sql",
            "mysql_app_20261202-101500.txt",
            "../mysql_app_20261202-101500.sql",
            "auto/mysql_app_20261202-101500.sql",
            "mysql_-opt_20261202-101500.sql",
            "mysql_bad name_20261202-101500.sql",
            "mysql_bad`name_20261202-101500.sql",
        ] {
            assert_eq!(parse_file_name(bad), None, "{bad}");
        }
    }

    #[test]
    fn listing_reads_both_folders_and_skips_other_files() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::create_dir_all(root.join(AUTO_DIR)).unwrap();
        fs::write(root.join("mysql_app_20260101-000000.sql"), "-- dump").unwrap();
        fs::write(
            root.join(AUTO_DIR).join("mysql_app_20260102-000000.sql"),
            "",
        )
        .unwrap();
        fs::write(root.join("notes.txt"), "x").unwrap();
        fs::write(root.join(AUTO_DIR).join(LAST_RUN_FILE), "x").unwrap();

        let entries = list_in(root);
        assert_eq!(entries.len(), 2);
        assert!(entries.iter().any(|e| e.auto && e.database == "app"));
        assert!(entries.iter().any(|e| !e.auto && e.size == 7));
        assert!(resolve(root, "mysql_app_20260101-000000.sql", false).is_ok());
        assert!(resolve(root, "mysql_app_20260101-000000.sql", true).is_err());
        assert!(resolve(root, "../settings.json", false).is_err());
    }

    #[test]
    fn pruning_keeps_the_newest_automatic_dumps_per_database() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let auto = root.join(AUTO_DIR);
        fs::create_dir_all(&auto).unwrap();
        for (index, db) in ["a", "a", "a", "b"].iter().enumerate() {
            let path = auto.join(format!("mysql_{db}_2026010{}-000000.sql", index + 1));
            fs::write(&path, "").unwrap();
            let time = UNIX_EPOCH + Duration::from_secs(1_000 + index as u64 * 60);
            File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(time)
                .unwrap();
        }
        // A manual backup is never pruned.
        fs::write(root.join("mysql_a_20250101-000000.sql"), "").unwrap();

        assert_eq!(prune_auto(root, 2), 1);
        let left: Vec<String> = list_in(root).into_iter().map(|e| e.file).collect();
        assert!(!left.contains(&"mysql_a_20260101-000000.sql".to_string()));
        assert!(left.contains(&"mysql_a_20260103-000000.sql".to_string()));
        assert!(left.contains(&"mysql_b_20260104-000000.sql".to_string()));
        assert!(left.contains(&"mysql_a_20250101-000000.sql".to_string()));
    }

    #[test]
    fn automatic_runs_follow_the_interval() {
        let now = UNIX_EPOCH + Duration::from_secs(100 * 3_600);
        assert!(auto_due(None, 24, now));
        let recent = now - Duration::from_secs(23 * 3_600);
        assert!(!auto_due(Some(recent), 24, now));
        let old = now - Duration::from_secs(24 * 3_600);
        assert!(auto_due(Some(old), 24, now));
        let future = now + Duration::from_secs(60);
        assert!(auto_due(Some(future), 24, now));
    }

    #[test]
    fn settings_ranges_are_enforced() {
        let mut settings = DatabaseBackupSettings::default();
        assert!(validate_settings(&settings).is_ok());
        settings.interval_hours = 0;
        assert!(validate_settings(&settings).is_err());
        settings.interval_hours = 24;
        settings.keep = 101;
        assert!(validate_settings(&settings).is_err());
    }
}
