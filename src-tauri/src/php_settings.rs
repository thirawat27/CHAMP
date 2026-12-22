//! PHP extensions and the user's own php.ini settings.
//!
//! `config/php.ini` is generated on every PHP start (paths, ports, Mailpit,
//! Xdebug depend on the moment), so it is never the place for user changes.
//! Those live in two places CHAMP never overwrites:
//!
//! - extensions: `settings.json` -> `php_extensions.<php id>.<name>` (overrides
//!   of [`DEFAULT_EXTENSIONS`], one map per PHP version);
//! - any other ini value: `config/php-user.ini`, copied to the end of the
//!   generated php.ini so its values win.
//!
//! Lines a user still adds to the generated php.ini are moved to those places
//! before it is rewritten ([`rescue_user_lines`]), so nothing typed is lost.
//! The same php.ini is also written next to `php.exe` (Windows PHP reads the
//! php.ini in its own folder), so `php`, `composer`, and workers load the same
//! extensions as the website.

use crate::config::AppSettings;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// Enabled unless the user turned them off. The first seven were always on;
/// the rest are what Laravel, WordPress, and Composer packages expect.
pub const DEFAULT_EXTENSIONS: &[&str] = &[
    "curl",
    "mbstring",
    "mysqli",
    "openssl",
    "pdo_mysql",
    "pgsql",
    "pdo_pgsql",
    "gd",
    "fileinfo",
    "zip",
    "intl",
    "exif",
];

/// Written on macOS/Linux too, as before: static PHP builds have no `ext`
/// folder to look in.
#[cfg(not(windows))]
const LEGACY_CORE_EXTENSIONS: &[&str] = &[
    "curl",
    "mbstring",
    "mysqli",
    "openssl",
    "pdo_mysql",
    "pgsql",
    "pdo_pgsql",
];

/// Not offered as switches: Xdebug and OPcache are Zend extensions with their
/// own handling, the others are PHP's own test modules.
const HIDDEN_EXTENSIONS: &[&str] = &["opcache", "dl_test", "zend_test"];

pub const USER_INI_NAME: &str = "php-user.ini";

pub const MANAGED_BEGIN: &str = "; >>> CHAMP managed";
pub const MANAGED_END: &str = "; <<< CHAMP managed";
pub const USER_BEGIN: &str = "; >>> php-user.ini";
pub const USER_END: &str = "; <<< php-user.ini";

/// Keys whose lines CHAMP writes from paths and ports. A differing value in an
/// old php.ini is CHAMP's own previous value, not a user edit.
const MANAGED_KEYS: &[&str] = &[
    "extension_dir",
    "auto_prepend_file",
    "error_log",
    "session.save_path",
    "upload_tmp_dir",
    "mysqli.default_host",
    "mysqli.default_port",
    "mysqli.default_socket",
    "pdo_mysql.default_socket",
    "pgsql.default_host",
    "pgsql.default_port",
    "smtp",
    "smtp_port",
    "sendmail_from",
    "sendmail_path",
    "zend_extension",
];

/// Keys `set_php_ini` may change. Paths, preloads, and commands
/// (`auto_prepend_file`, `sendmail_path`, `extension`, `opcache.preload`,
/// `ffi.preload`, ...) are left out on purpose: an agent must not be able to
/// make PHP run something. Users can still put any key in php-user.ini.
pub const SETTABLE_INI_KEYS: &[&str] = &[
    "memory_limit",
    "upload_max_filesize",
    "post_max_size",
    "max_execution_time",
    "max_input_time",
    "max_input_vars",
    "max_input_nesting_level",
    "max_file_uploads",
    "date.timezone",
    "display_errors",
    "display_startup_errors",
    "error_reporting",
    "log_errors",
    "html_errors",
    "short_open_tag",
    "output_buffering",
    "default_charset",
    "default_socket_timeout",
    "allow_url_fopen",
    "precision",
    "serialize_precision",
    "zend.assertions",
    "session.gc_maxlifetime",
    "session.cookie_lifetime",
    "session.cookie_samesite",
    "session.cookie_secure",
    "session.name",
    "realpath_cache_size",
    "realpath_cache_ttl",
    "pcre.backtrack_limit",
    "pcre.recursion_limit",
    "pcre.jit",
    "intl.default_locale",
];

/// Serializes php.ini / php-user.ini writes (a PHP start and a settings
/// change can happen at the same time).
static INI_LOCK: Mutex<()> = Mutex::new(());

pub fn ini_lock() -> std::sync::MutexGuard<'static, ()> {
    INI_LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

// --- extension names ---------------------------------------------------------

/// `php_gd.dll` -> `gd` (Windows), `gd.so` -> `gd` (elsewhere).
pub fn extension_name(file_name: &str) -> Option<String> {
    let lower = file_name.to_ascii_lowercase();
    let name = if let Some(stem) = lower.strip_suffix(".dll") {
        stem.strip_prefix("php_")?
    } else {
        lower.strip_suffix(".so")?
    };
    valid_extension_name(name).then(|| name.to_string())
}

pub fn valid_extension_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn hidden(name: &str) -> bool {
    HIDDEN_EXTENSIONS.contains(&name) || name.starts_with("xdebug")
}

/// Extension files in `ext_dir`, by name and sorted.
pub fn available_extensions(ext_dir: &Path) -> BTreeMap<String, PathBuf> {
    std::fs::read_dir(ext_dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.is_file())
                .filter_map(|path| {
                    let name = extension_name(&path.file_name()?.to_string_lossy())?;
                    (!hidden(&name)).then_some((name, path))
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn is_enabled(overrides: Option<&BTreeMap<String, bool>>, name: &str) -> bool {
    overrides
        .and_then(|map| map.get(name).copied())
        .unwrap_or_else(|| DEFAULT_EXTENSIONS.contains(&name))
}

/// Names to write as `extension=` lines: defaults first in their order
/// (curl/openssl/mbstring before the ones that may use them), then the rest
/// alphabetically. Only files that exist, so PHP never warns about a missing
/// library.
pub fn enabled_extensions(
    ext_dir: &Path,
    overrides: Option<&BTreeMap<String, bool>>,
) -> Vec<String> {
    #[allow(unused_mut)]
    let mut candidates: Vec<String> = available_extensions(ext_dir).into_keys().collect();
    #[cfg(not(windows))]
    for core in LEGACY_CORE_EXTENSIONS {
        if !candidates.iter().any(|name| name == core) {
            candidates.push(core.to_string());
        }
    }
    let mut enabled: Vec<String> = candidates
        .into_iter()
        .filter(|name| is_enabled(overrides, name))
        .collect();
    let rank = |name: &String| {
        DEFAULT_EXTENSIONS
            .iter()
            .position(|default| default == name)
            .unwrap_or(DEFAULT_EXTENSIONS.len())
    };
    enabled.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| a.cmp(b)));
    enabled
}

// --- ini text ----------------------------------------------------------------

/// The key of a `key = value` line, or `None` for blanks, comments, sections.
pub fn ini_key(line: &str) -> Option<&str> {
    let line = line.trim();
    if line.is_empty() || line.starts_with(';') || line.starts_with('#') || line.starts_with('[') {
        return None;
    }
    let (key, _) = line.split_once('=')?;
    let key = key.trim();
    (!key.is_empty()).then_some(key)
}

fn ini_value(line: &str) -> &str {
    line.split_once('=')
        .map(|(_, value)| value.trim())
        .unwrap_or_default()
}

/// `extension=gd`, `extension="php_gd.dll"`, `extension=C:/php/ext/php_gd.dll` -> `gd`.
pub fn extension_from_line(line: &str) -> Option<String> {
    if !ini_key(line)?.eq_ignore_ascii_case("extension") {
        return None;
    }
    let value = ini_value(line).trim_matches(|c| c == '"' || c == '\'');
    let file = value.rsplit(['/', '\\']).next().unwrap_or(value);
    extension_name(file).or_else(|| {
        valid_extension_name(&file.to_ascii_lowercase()).then(|| file.to_ascii_lowercase())
    })
}

fn normalized(line: &str) -> String {
    match line.split_once('=') {
        Some((key, value)) => format!("{}={}", key.trim().to_ascii_lowercase(), value.trim()),
        None => line.trim().to_string(),
    }
}

/// What a user added to (or changed in) an old generated php.ini.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Rescued {
    pub extensions: Vec<String>,
    pub lines: Vec<String>,
}

/// Lines from `old` (the php.ini about to be replaced) that the user wrote.
///
/// A file from CHAMP 2.1.2 or older has no markers: every line that differs
/// from the new file and is not a CHAMP-managed path/port key counts. A file
/// with markers is CHAMP's own between them (a copy of php-user.ini, or the
/// generated part where extension switches live), so only lines outside them
/// count. `extension=` lines become extension switches.
pub fn rescue_user_lines(old: &str, new: &str) -> Rescued {
    let new_lines: std::collections::HashSet<String> = new.lines().map(normalized).collect();
    let legacy = !old.contains(MANAGED_BEGIN);
    let mut rescued = Rescued::default();
    let mut block: Option<&str> = None;
    for line in old.lines() {
        let trimmed = line.trim();
        if !legacy {
            if trimmed.starts_with(MANAGED_BEGIN) || trimmed.starts_with(USER_BEGIN) {
                block = Some(if trimmed.starts_with(MANAGED_BEGIN) {
                    MANAGED_END
                } else {
                    USER_END
                });
                continue;
            }
            if let Some(end) = block {
                if trimmed.starts_with(end) {
                    block = None;
                }
                continue;
            }
        }
        let Some(key) = ini_key(trimmed) else {
            continue;
        };
        if legacy
            && (new_lines.contains(&normalized(trimmed))
                || MANAGED_KEYS
                    .iter()
                    .any(|managed| managed.eq_ignore_ascii_case(key))
                || key.to_ascii_lowercase().starts_with("xdebug."))
        {
            continue;
        }
        if let Some(extension) = extension_from_line(trimmed) {
            if !rescued.extensions.contains(&extension) {
                rescued.extensions.push(extension);
            }
        } else if !rescued.lines.iter().any(|kept| kept == trimmed) {
            rescued.lines.push(trimmed.to_string());
        }
    }
    rescued
}

/// Names that php-user.ini loads itself, so CHAMP does not load them twice.
pub fn user_declared_extensions(user_ini: &str) -> Vec<String> {
    user_ini.lines().filter_map(extension_from_line).collect()
}

pub fn user_ini_path(config_dir: &Path) -> PathBuf {
    config_dir.join(USER_INI_NAME)
}

const USER_INI_HEADER: &str = "; Your own PHP settings. CHAMP never overwrites this file.\n\
; It is added to the end of CHAMP's generated php.ini, so values here win.\n\
; Turn extensions on and off in CHAMP Settings -> PHP -> Extensions.\n\
; Restart PHP (or the stack) after editing.\n\
;\n\
; Example:\n\
; memory_limit = 512M\n\
; upload_max_filesize = 256M\n\n";

/// Read php-user.ini, creating it with a short header when missing.
pub fn read_or_create_user_ini(path: &Path) -> Result<String, String> {
    match std::fs::read_to_string(path) {
        Ok(content) => Ok(content),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            write_text(path, USER_INI_HEADER)?;
            Ok(USER_INI_HEADER.to_string())
        }
        Err(error) => Err(format!("Failed to read {}: {error}", path.display())),
    }
}

/// CHAMP's PHP command line and the php.ini it should load.
pub(crate) fn php_cli() -> Result<(PathBuf, Option<PathBuf>), String> {
    let paths = crate::runtime::locator::locate_runtime_binaries()?;
    let php = crate::runtime::locator::sibling_binary(&paths.php_cgi, "php");
    if !php.is_file() {
        return Err(format!(
            "CHAMP's PHP command line was not found at {}. Install PHP in Settings.",
            php.display()
        ));
    }
    Ok((php, paths.php_ini.is_file().then_some(paths.php_ini)))
}

/// php-user.ini for building php.ini. A file saved in another encoding (an old
/// editor's Thai or Latin code page) is still used: refusing it kept PHP from
/// starting. Never write this text back; it may have lost characters.
pub fn read_user_ini_lossy(path: &Path) -> Result<String, String> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
        Err(_) => read_or_create_user_ini(path),
    }
}

/// Add lines at the end of php-user.ini, leaving its bytes as they are.
pub fn append_user_ini(path: &Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| file.write_all(text.as_bytes()))
        .map_err(|e| format!("Failed to write {}: {e}", path.display()))
}

pub fn write_text(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
    }
    crate::fs_util::atomic_write(path, content)
        .map_err(|e| format!("Failed to write {}: {e}", path.display()))
}

/// php-user.ini with `key` set to `value` (every earlier line for the key is
/// replaced by one line in the place of the first), or removed when `None`.
pub fn with_ini_value(content: &str, key: &str, value: Option<&str>) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut placed = false;
    for line in content.lines() {
        if ini_key(line).is_some_and(|existing| existing.eq_ignore_ascii_case(key)) {
            if let (Some(value), false) = (value, placed) {
                out.push(format!("{key} = {value}"));
                placed = true;
            }
            continue;
        }
        out.push(line.to_string());
    }
    if let (Some(value), false) = (value, placed) {
        while out.last().is_some_and(|line| line.trim().is_empty()) {
            out.pop();
        }
        out.push(format!("{key} = {value}"));
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}

/// Check a `set_php_ini` request and return the value as it goes in the file.
pub fn validate_ini_value(key: &str, value: &str) -> Result<String, String> {
    if !SETTABLE_INI_KEYS.contains(&key) {
        return Err(format!(
            "`{key}` cannot be changed here. Allowed keys: {}. Other keys can be added by the user in config/{USER_INI_NAME}.",
            SETTABLE_INI_KEYS.join(", ")
        ));
    }
    let value = value.trim();
    if value.len() > 200
        || value
            .chars()
            .any(|c| c.is_control() || c == '"' || c == ';')
    {
        return Err(
            "The value must be one line of at most 200 characters, without quotes or `;`."
                .to_string(),
        );
    }
    // Constants and operators (error_reporting = E_ALL & ~E_DEPRECATED) only
    // work unquoted, but a malformed expression there (`(`, `E_ALL &`) is a
    // php.ini syntax error that makes PHP drop every later line, the user's
    // php-user.ini included. Only a well-formed expression stays bare; any
    // other value is quoted, which PHP always parses.
    // Empty means "remove the line" to `set_ini`, so it stays empty.
    Ok(if value.is_empty() || is_ini_expression(value) {
        value.to_string()
    } else {
        format!("\"{value}\"")
    })
}

/// Whether `value` is a plain word (`512M`, `On`, `-1`) or a well-formed
/// php.ini constant expression: words joined by `|`, `&`, `^`, optionally
/// negated with `~` or `!`, with balanced parentheses.
fn is_ini_expression(value: &str) -> bool {
    let is_word_char = |c: char| c.is_ascii_alphanumeric() || "_.+-".contains(c);
    let mut chars = value.chars().peekable();
    let mut expect_operand = true;
    let mut depth = 0_usize;
    let mut saw_word = false;
    while let Some(c) = chars.next() {
        match c {
            ' ' => {}
            c if is_word_char(c) => {
                if !expect_operand {
                    return false; // two words in a row: `1G x`
                }
                while chars.peek().is_some_and(|&next| is_word_char(next)) {
                    chars.next();
                }
                expect_operand = false;
                saw_word = true;
            }
            '~' | '!' | '(' if expect_operand => {
                if c == '(' {
                    depth += 1;
                }
            }
            '|' | '&' | '^' if !expect_operand => expect_operand = true,
            ')' if !expect_operand && depth > 0 => depth -= 1,
            _ => return false,
        }
    }
    saw_word && !expect_operand && depth == 0
}

// --- status and changes --------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct PhpExtension {
    pub name: String,
    pub file: PathBuf,
    pub enabled: bool,
    pub default_enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PhpExtensionsStatus {
    /// Selected PHP package id (`php-8.5`), the key in `php_extensions`.
    pub php: String,
    pub ext_dir: Option<PathBuf>,
    pub extensions: Vec<PhpExtension>,
    /// Generated on every PHP start; do not edit.
    pub php_ini: PathBuf,
    /// The user's own settings, never overwritten.
    pub user_ini: PathBuf,
    /// Copy next to the PHP binary that the command line reads by itself.
    pub cli_ini: Option<PathBuf>,
}

/// php.ini written next to the PHP binaries.
pub fn cli_ini_path(php_cgi: &Path) -> Option<PathBuf> {
    php_cgi.parent().map(|dir| dir.join("php.ini"))
}

pub fn status() -> Result<PhpExtensionsStatus, String> {
    let paths = crate::runtime::locator::locate_runtime_binaries()?;
    let settings = AppSettings::load();
    let php = settings.package_selection.php.clone();
    let overrides = settings.php_extensions.get(&php);
    let ext_dir = paths.php_cgi.parent().map(|dir| dir.join("ext"));
    let extensions = ext_dir
        .as_deref()
        .map(available_extensions)
        .unwrap_or_default()
        .into_iter()
        .map(|(name, file)| PhpExtension {
            enabled: is_enabled(overrides, &name),
            default_enabled: DEFAULT_EXTENSIONS.contains(&name.as_str()),
            name,
            file,
        })
        .collect();
    Ok(PhpExtensionsStatus {
        php,
        ext_dir: ext_dir.filter(|dir| dir.is_dir()),
        extensions,
        user_ini: user_ini_path(&paths.config_dir),
        cli_ini: cli_ini_path(&paths.php_cgi),
        php_ini: paths.php_ini,
    })
}

/// Rewrite php.ini (and its CLI copy) from the settings, without PHP running.
/// Uses the saved ports; a PHP start rewrites it with the ports in use.
pub fn refresh_ini() -> Result<(), String> {
    let paths = crate::runtime::locator::locate_runtime_binaries()?;
    let settings = AppSettings::load();
    crate::process::manager::generate_php_ini(
        &paths.php_ini,
        &paths,
        settings.web_port,
        settings.mysql_port,
        settings.postgresql_port,
    )
}

/// Write php.ini when its command-line copy is missing (PHP not started since
/// a CHAMP update or a PHP install). Best effort: no PHP installed is fine.
pub fn ensure_cli_ini() {
    let Ok(paths) = crate::runtime::locator::locate_runtime_binaries() else {
        return;
    };
    let missing =
        cli_ini_path(&paths.php_cgi).is_some_and(|ini| !ini.is_file()) || !paths.php_ini.is_file();
    if missing {
        if let Err(error) = refresh_ini() {
            eprintln!("Could not write php.ini for the PHP command line: {error}");
        }
    }
}

/// Make a settings change take effect: restart PHP when it runs (the start
/// rewrites php.ini), otherwise rewrite php.ini for the command line.
pub async fn apply(app: &tauri::AppHandle) -> Result<(), String> {
    let restarted = crate::process::runner::run_with_manager(app, |manager| {
        manager.update_health();
        if manager
            .status(crate::process::ServiceType::PhpFpm)
            .is_running()
        {
            Some(manager.restart(crate::process::ServiceType::PhpFpm))
        } else {
            None
        }
    })
    .await?;
    match restarted {
        Some(result) => result.map(|_| ()),
        None => blocking(refresh_ini).await,
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| format!("PHP settings task failed: {e}"))?
}

/// Save one extension switch for the selected PHP and apply it.
pub async fn set_extension(
    app: &tauri::AppHandle,
    name: String,
    enabled: bool,
) -> Result<PhpExtensionsStatus, String> {
    let name = name.trim().to_ascii_lowercase();
    let name = name.strip_prefix("php_").unwrap_or(&name).to_string();
    let current = blocking(status).await?;
    if !current
        .extensions
        .iter()
        .any(|extension| extension.name == name)
    {
        let folder = current
            .ext_dir
            .as_ref()
            .map(|dir| dir.display().to_string())
            .unwrap_or_else(|| "the PHP ext folder".to_string());
        return Err(format!(
            "There is no `{name}` extension file in {folder}. Call list_php_extensions for the names this PHP has."
        ));
    }
    let php = current.php.clone();
    AppSettings::update(|settings| {
        let map = settings.php_extensions.entry(php).or_default();
        if DEFAULT_EXTENSIONS.contains(&name.as_str()) == enabled {
            // Back to the default: keep only real overrides on disk.
            map.remove(&name);
        } else {
            map.insert(name, enabled);
        }
        settings.php_extensions.retain(|_, map| !map.is_empty());
    })?;
    apply(app).await?;
    blocking(status).await
}

/// Set (or with an empty value, remove) one key in php-user.ini and apply it.
pub async fn set_ini(app: &tauri::AppHandle, key: String, value: String) -> Result<Value, String> {
    let key = key.trim().to_string();
    let value = value.trim().to_string();
    // Validated either way, so removing is limited to the same keys.
    let checked = validate_ini_value(&key, &value)?;
    let line_value = (!value.is_empty()).then_some(checked);
    let path = blocking(move || {
        let paths = crate::runtime::locator::get_app_data_paths()?;
        let path = user_ini_path(&paths.config_dir);
        let _guard = ini_lock();
        let content = read_or_create_user_ini(&path)?;
        write_text(
            &path,
            &with_ini_value(&content, &key, line_value.as_deref()),
        )?;
        Ok(path)
    })
    .await?;
    apply(app).await?;
    Ok(json!({ "user_ini": path }))
}

#[tauri::command]
pub async fn get_php_extensions() -> Result<PhpExtensionsStatus, String> {
    blocking(status).await
}

#[tauri::command]
pub async fn set_php_extension(
    name: String,
    enabled: bool,
    app: tauri::AppHandle,
) -> Result<PhpExtensionsStatus, String> {
    set_extension(&app, name, enabled).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_user_ini_in_another_encoding_is_used_and_never_rewritten() {
        let temp = tempfile::tempdir().unwrap();
        let path = user_ini_path(temp.path());
        let original = b"; \xe4\xb7\xc2\nmemory_limit = 1G\n".to_vec();
        std::fs::write(&path, &original).unwrap();
        assert!(read_user_ini_lossy(&path)
            .unwrap()
            .contains("memory_limit = 1G"));
        // Editing one key rewrites the file, which would lose characters.
        assert!(read_or_create_user_ini(&path).is_err());
        append_user_ini(&path, "foo = 1\n").unwrap();
        let mut expected = original;
        expected.extend_from_slice(b"foo = 1\n");
        assert_eq!(std::fs::read(&path).unwrap(), expected);
    }

    #[test]
    fn extension_names_come_from_file_names() {
        assert_eq!(extension_name("php_gd.dll").as_deref(), Some("gd"));
        assert_eq!(
            extension_name("PHP_PDO_MYSQL.DLL").as_deref(),
            Some("pdo_mysql")
        );
        assert_eq!(extension_name("intl.so").as_deref(), Some("intl"));
        assert_eq!(extension_name("libpq.dll"), None);
        assert_eq!(extension_name("php_xdebug-3.4-8.4.dll"), None);
    }

    #[test]
    fn lists_files_but_hides_test_and_zend_modules() {
        let dir = tempfile::tempdir().unwrap();
        for file in [
            "php_gd.dll",
            "php_zend_test.dll",
            "php_opcache.dll",
            "php_xdebug.dll",
            "gmp.so",
        ] {
            std::fs::write(dir.path().join(file), b"x").unwrap();
        }
        let names: Vec<String> = available_extensions(dir.path()).into_keys().collect();
        assert_eq!(names, vec!["gd".to_string(), "gmp".to_string()]);
    }

    #[test]
    fn defaults_apply_until_overridden() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str| {
            if cfg!(windows) {
                format!("php_{name}.dll")
            } else {
                format!("{name}.so")
            }
        };
        for name in ["gd", "gmp", "zip", "curl"] {
            std::fs::write(dir.path().join(file(name)), b"x").unwrap();
        }
        let enabled = enabled_extensions(dir.path(), None);
        assert!(enabled.contains(&"gd".to_string()));
        assert!(enabled.contains(&"zip".to_string()));
        assert!(!enabled.contains(&"gmp".to_string()));
        // Defaults keep their order ahead of the rest.
        assert!(enabled.iter().position(|n| n == "curl") < enabled.iter().position(|n| n == "gd"));

        let overrides = BTreeMap::from([("gmp".to_string(), true), ("gd".to_string(), false)]);
        let enabled = enabled_extensions(dir.path(), Some(&overrides));
        assert!(enabled.contains(&"gmp".to_string()));
        assert!(!enabled.contains(&"gd".to_string()));
    }

    #[test]
    fn extension_lines_parse_every_spelling() {
        assert_eq!(extension_from_line("extension=gd").as_deref(), Some("gd"));
        assert_eq!(
            extension_from_line("extension = \"php_gmp.dll\"").as_deref(),
            Some("gmp")
        );
        assert_eq!(
            extension_from_line("extension=C:\\php\\ext\\php_fileinfo.dll").as_deref(),
            Some("fileinfo")
        );
        assert_eq!(extension_from_line(";extension=gd"), None);
        assert_eq!(extension_from_line("zend_extension=opcache"), None);
    }

    #[test]
    fn rescues_lines_appended_to_an_old_php_ini() {
        // The bug report: lines added at the end of a 2.1.2 php.ini.
        let new = format!("{MANAGED_BEGIN}\nmemory_limit = 256M\nextension=curl\nmysqli.default_port = 3307\n{MANAGED_END}\n");
        let old = "memory_limit = 256M\nextension=curl\nmysqli.default_port = 3306\nrealpath_cache_ttl=300\nextension=gd\nextension=fileinfo\nextension=gmp\nmax_input_vars = 9000\n";
        let rescued = rescue_user_lines(old, &new);
        assert_eq!(rescued.extensions, vec!["gd", "fileinfo", "gmp"]);
        // The port line is CHAMP's own old value; the others are not in the new file.
        assert_eq!(
            rescued.lines,
            vec!["realpath_cache_ttl=300", "max_input_vars = 9000"]
        );
    }

    #[test]
    fn marked_files_rescue_only_lines_outside_the_blocks() {
        // A switch turned off removes `extension=gd` from the managed block;
        // that must not come back as a "user" line.
        let old = format!(
            "; header\n{MANAGED_BEGIN}\nextension=gd\nmemory_limit = 1G\n{MANAGED_END}\n{USER_BEGIN}\nupload_max_filesize = 1G\n{USER_END}\nextension=gmp\ndate.timezone = Asia/Bangkok\n"
        );
        let rescued = rescue_user_lines(&old, "");
        assert_eq!(rescued.extensions, vec!["gmp"]);
        assert_eq!(rescued.lines, vec!["date.timezone = Asia/Bangkok"]);
    }

    #[test]
    fn ini_values_replace_or_append_or_remove() {
        let content = "; mine\nmemory_limit = 128M\nfoo = 1\nmemory_limit=64M\n";
        let set = with_ini_value(content, "memory_limit", Some("512M"));
        assert_eq!(set, "; mine\nmemory_limit = 512M\nfoo = 1\n");
        let added = with_ini_value("; mine\n\n", "post_max_size", Some("64M"));
        assert_eq!(added, "; mine\npost_max_size = 64M\n");
        let removed = with_ini_value(content, "memory_limit", None);
        assert_eq!(removed, "; mine\nfoo = 1\n");
    }

    #[test]
    fn only_safe_keys_and_values_are_accepted() {
        assert_eq!(validate_ini_value("memory_limit", "512M").unwrap(), "512M");
        assert_eq!(
            validate_ini_value("error_reporting", "E_ALL & ~E_DEPRECATED").unwrap(),
            "E_ALL & ~E_DEPRECATED"
        );
        assert_eq!(
            validate_ini_value("date.timezone", "Asia/Bangkok").unwrap(),
            "\"Asia/Bangkok\""
        );
        assert!(validate_ini_value("auto_prepend_file", "/tmp/x.php").is_err());
        assert!(validate_ini_value("sendmail_path", "calc.exe").is_err());
        assert!(validate_ini_value("extension", "gd").is_err());
        assert!(validate_ini_value("memory_limit", "1G\nauto_prepend_file=x").is_err());
        assert!(validate_ini_value("memory_limit", "1G\" ; x").is_err());
    }

    /// Writes php.ini for the PHP under `CHAMP_DATA_DIR`, which must point at
    /// a scratch copy of a data folder (it moves lines out of its php.ini).
    /// Check the result with `php -m` in that copy's PHP folder.
    #[test]
    #[ignore]
    fn live_refresh_under_scratch_data_dir() {
        if std::env::var_os("CHAMP_DATA_DIR").is_none() {
            eprintln!("Set CHAMP_DATA_DIR to a scratch data folder to run this.");
            return;
        }
        refresh_ini().unwrap();
        let enabled: Vec<String> = status()
            .unwrap()
            .extensions
            .into_iter()
            .filter(|extension| extension.enabled)
            .map(|extension| extension.name)
            .collect();
        println!("enabled: {enabled:?}");
    }
}
