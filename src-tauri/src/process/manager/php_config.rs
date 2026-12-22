//! PHP configuration generation (php.ini, php-fpm.conf, env, extensions).

use super::platform::mysql_socket_path;
use crate::constants::PHP_ERROR_LOG_MAX_BYTES;
use crate::runtime::locator::RuntimePaths;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Generate php.ini: CHAMP's managed part, then a copy of php-user.ini.
///
/// The file is rewritten on every PHP start. Lines a user added to the old
/// file are moved to php-user.ini / extension switches first (see
/// `php_settings::rescue_user_lines`), and the result is also written next to
/// the PHP binaries so the command line (`php`, Composer) loads the same
/// extensions as PHP-FPM.
pub(crate) fn generate_php_ini(
    path: &PathBuf,
    paths: &RuntimePaths,
    web_port: u16,
    mysql_port: u16,
    postgresql_port: u16,
) -> Result<(), String> {
    // Get the PHP directory (parent of php_cgi binary) to find the ext folder
    let php_dir = paths
        .php_cgi
        .parent()
        .ok_or("Cannot determine PHP directory")?;

    // On Windows, extensions are in the ext/ subdirectory relative to PHP binary
    // Use absolute path with forward slashes (PHP accepts forward slashes on Windows)
    let ext_dir = php_dir.join("ext");
    let ext_dir_str = ext_dir.to_string_lossy().replace('\\', "/");

    // Get error log and session paths
    let error_log = paths
        .logs_dir
        .join("php-errors.log")
        .to_string_lossy()
        .replace('\\', "/");
    rotate_php_error_log(
        &paths.logs_dir.join("php-errors.log"),
        PHP_ERROR_LOG_MAX_BYTES,
    );
    let session_dir = paths.logs_dir.join("php-sessions");
    fs::create_dir_all(&session_dir).map_err(|e| {
        format!(
            "Failed to create PHP session directory {}: {}",
            session_dir.display(),
            e
        )
    })?;
    let session_path = session_dir.to_string_lossy().replace('\\', "/");

    let env_file = generate_php_env_file(paths, web_port, mysql_port, postgresql_port)?;
    let mail_lines = php_mail_lines(crate::addons::php_mail_route().as_ref());
    let env_file_path = env_file.to_string_lossy().replace('\\', "/");

    let template = format!(
        r#"[PHP]
; Error reporting - tuned for local development
error_reporting = E_ALL & ~E_DEPRECATED & ~E_WARNING
display_errors = On
display_startup_errors = Off
log_errors = On
error_log = "{}"

; Maximum execution time
max_execution_time = 300
max_input_time = 300

; Memory limit
memory_limit = 256M

; POST data limit
post_max_size = 100M
upload_max_filesize = 100M
max_input_vars = 5000

; Date timezone
date.timezone = UTC

; Extensions - use absolute path for reliability
; Note: PDO, zlib, and session are built-in to bundled PHP builds.
; Switch extensions in CHAMP Settings -> PHP -> Extensions (saved per PHP version).
extension_dir = "{}"
{}

; CHAMP database defaults for projects that do not specify a MySQL port.
auto_prepend_file = "{}"
mysqli.default_host = 127.0.0.1
mysqli.default_port = {}
pgsql.default_host = 127.0.0.1
pgsql.default_port = {}
{}
{}
; Session settings - use absolute path for Windows compatibility
session.save_path = "{}"
session.cookie_httponly = 1
session.use_strict_mode = 1
session.use_cookies = 1
session.use_trans_sid = 0

; File uploads
upload_tmp_dir = "{}"

; CGI settings
cgi.force_redirect = 0
cgi.fix_pathinfo = 1

; Security settings
expose_php = Off

; OPcache/JIT is disabled for FastCGI runtime stability.
opcache.enable=0
opcache.enable_cli=0
opcache.jit=off
opcache.jit_buffer_size=0

; Realpath cache for better file path resolution (doubled)
realpath_cache_size=8192K
realpath_cache_ttl=300
"#,
        error_log,
        ext_dir_str,
        EXTENSIONS_PLACEHOLDER,
        env_file_path,
        mysql_port,
        postgresql_port,
        php_mysql_socket_lines(paths),
        mail_lines,
        session_path,
        session_path
    );
    let _ini_guard = crate::php_settings::ini_lock();
    let user_ini_path = crate::php_settings::user_ini_path(&paths.config_dir);
    let mut user_ini = crate::php_settings::read_user_ini_lossy(&user_ini_path)?;
    let mut settings = crate::config::AppSettings::load();
    let user_ini_display = user_ini_path.to_string_lossy().replace('\\', "/");
    let build = |settings: &crate::config::AppSettings, user_ini: &str| {
        let user_extensions = crate::php_settings::user_declared_extensions(user_ini);
        let extension_lines = crate::php_settings::enabled_extensions(
            &ext_dir,
            settings.php_extensions.get(&settings.package_selection.php),
        )
        .into_iter()
        // php-user.ini loads these itself; loading twice only warns.
        .filter(|name| !user_extensions.contains(name))
        .map(|name| format!("extension={name}"))
        .collect::<Vec<_>>()
        .join("\n");
        let managed = template.replace(EXTENSIONS_PLACEHOLDER, &extension_lines)
            + &crate::xdebug::ini_lines(
                crate::xdebug::find_extension(&ext_dir).as_deref(),
                settings.xdebug.enabled,
                settings.xdebug.client_port,
            );
        php_ini_document(&managed, user_ini, &user_ini_display)
    };
    let mut content = build(&settings, &user_ini);

    // Keep what the user typed into the previous php.ini: extension lines
    // become switches, other lines move to php-user.ini.
    if let Ok(old) = fs::read_to_string(path) {
        let rescued = crate::php_settings::rescue_user_lines(&old, &content);
        if !rescued.extensions.is_empty() || !rescued.lines.is_empty() {
            let available = crate::php_settings::available_extensions(&ext_dir);
            let (known, unknown): (Vec<String>, Vec<String>) = rescued
                .extensions
                .into_iter()
                .partition(|name| available.contains_key(name));
            if !known.is_empty() {
                let php = settings.package_selection.php.clone();
                settings = crate::config::AppSettings::update(|stored| {
                    let map = stored.php_extensions.entry(php).or_default();
                    for name in known {
                        if crate::php_settings::DEFAULT_EXTENSIONS.contains(&name.as_str()) {
                            map.remove(&name);
                        } else {
                            map.insert(name, true);
                        }
                    }
                    stored.php_extensions.retain(|_, map| !map.is_empty());
                })?;
            }
            let mut moved: Vec<String> = rescued.lines;
            moved.extend(
                unknown
                    .iter()
                    .map(|name| format!("; extension={name} (no file for it in {ext_dir_str})")),
            );
            if !moved.is_empty() {
                let added = format!(
                    "\n\n; Moved here from php.ini by CHAMP, which rewrites php.ini on every start:\n{}\n",
                    moved.join("\n")
                );
                crate::php_settings::append_user_ini(&user_ini_path, &added)?;
                user_ini.push_str(&added);
            }
            content = build(&settings, &user_ini);
        }
    }

    crate::php_settings::write_text(path, &content)
        .map_err(|e| format!("Failed to write php.ini: {e}"))?;
    // Windows PHP reads the php.ini in its own folder, so `php` and Composer
    // started anywhere use the same settings and extensions as the website.
    if let Some(cli_ini) = crate::php_settings::cli_ini_path(&paths.php_cgi) {
        if cli_ini != *path {
            if let Err(error) = crate::php_settings::write_text(&cli_ini, &content) {
                eprintln!("Could not write the PHP command-line php.ini: {error}");
            }
        }
    }
    Ok(())
}

const EXTENSIONS_PLACEHOLDER: &str = "; @@CHAMP_EXTENSIONS@@";

/// The whole php.ini: a header, CHAMP's part, and a copy of php-user.ini last
/// so its values win.
pub(super) fn php_ini_document(managed: &str, user_ini: &str, user_ini_display: &str) -> String {
    use crate::php_settings::{MANAGED_BEGIN, MANAGED_END, USER_BEGIN, USER_END};
    format!(
        "; Generated by CHAMP on every PHP start. Changes made here are replaced.\n\
         ; Put your own settings in {user_ini_display} (never overwritten, loaded last),\n\
         ; and switch extensions in CHAMP Settings -> PHP -> Extensions.\n\n\
         {MANAGED_BEGIN} (regenerated)\n{managed}{MANAGED_END}\n\n\
         {USER_BEGIN} (copy of {user_ini_display}; edit that file)\n{}\n{USER_END}\n",
        user_ini.trim_end()
    )
}

/// `putenv` and `$_SERVER` lines for the enabled add-ons. Values are ports,
/// hosts, and URLs CHAMP builds itself; they are still escaped for PHP.
pub(super) fn php_env_pairs_block(pairs: &[(String, String)]) -> String {
    let mut block = String::new();
    for (key, value) in pairs {
        let value = value.replace('\\', "\\\\").replace('\'', "\\'");
        block.push_str(&format!(
            "putenv('{key}={value}');\n$_SERVER['{key}'] = '{value}';\n"
        ));
    }
    block
}

/// php.ini lines that hand `mail()` to Mailpit, so no message leaves the
/// machine. Windows PHP talks SMTP itself; elsewhere PHP pipes the message to
/// a sendmail program, which Mailpit provides as `mailpit sendmail`.
pub(super) fn php_mail_lines(route: Option<&crate::addons::PhpMailRoute>) -> String {
    let Some(route) = route else {
        return String::new();
    };
    let mut lines = format!(
        "; Mail is caught by Mailpit (CHAMP add-on) and never delivered.\nSMTP = 127.0.0.1\nsmtp_port = {}\nsendmail_from = \"champ@localhost\"\n",
        route.smtp_port
    );
    if let Some(sendmail) = route.sendmail_path.as_deref() {
        lines.push_str(&format!("sendmail_path = \"{}\"\n", sendmail));
    }
    lines
}

pub(super) fn generate_php_env_file(
    paths: &RuntimePaths,
    web_port: u16,
    mysql_port: u16,
    postgresql_port: u16,
) -> Result<PathBuf, String> {
    let env_file = paths.config_dir.join("champ-env.php");
    let content = format!(
        r#"<?php
// Generated by CHAMP. This file is loaded before project PHP scripts.
$champMysqlHost = '127.0.0.1';
$champMysqlPort = '{}';
$champPostgresHost = '127.0.0.1';
$champPostgresPort = '{}';
$champWebPort = '{}';

putenv('CHAMP_MYSQL_HOST=' . $champMysqlHost);
putenv('CHAMP_MYSQL_PORT=' . $champMysqlPort);
putenv('CHAMP_MYSQL_USER=root');
putenv('CHAMP_MYSQL_PASSWORD=');
putenv('CHAMP_POSTGRES_HOST=' . $champPostgresHost);
putenv('CHAMP_POSTGRES_PORT=' . $champPostgresPort);
putenv('CHAMP_POSTGRES_USER=postgres');
putenv('CHAMP_POSTGRES_PASSWORD=');
putenv('CHAMP_WEB_PORT=' . $champWebPort);
putenv('MYSQL_TCP_PORT=' . $champMysqlPort);
putenv('PGHOST=' . $champPostgresHost);
putenv('PGPORT=' . $champPostgresPort);
putenv('PGUSER=postgres');
putenv('PGPASSWORD=');

$_SERVER['CHAMP_MYSQL_HOST'] = $champMysqlHost;
$_SERVER['CHAMP_MYSQL_PORT'] = $champMysqlPort;
$_SERVER['CHAMP_MYSQL_USER'] = 'root';
$_SERVER['CHAMP_MYSQL_PASSWORD'] = '';
$_SERVER['CHAMP_POSTGRES_HOST'] = $champPostgresHost;
$_SERVER['CHAMP_POSTGRES_PORT'] = $champPostgresPort;
$_SERVER['CHAMP_POSTGRES_USER'] = 'postgres';
$_SERVER['CHAMP_POSTGRES_PASSWORD'] = '';
$_SERVER['CHAMP_WEB_PORT'] = $champWebPort;

defined('CHAMP_MYSQL_HOST') || define('CHAMP_MYSQL_HOST', $champMysqlHost);
defined('CHAMP_MYSQL_PORT') || define('CHAMP_MYSQL_PORT', (int) $champMysqlPort);
defined('CHAMP_MYSQL_USER') || define('CHAMP_MYSQL_USER', 'root');
defined('CHAMP_MYSQL_PASSWORD') || define('CHAMP_MYSQL_PASSWORD', '');
defined('CHAMP_POSTGRES_HOST') || define('CHAMP_POSTGRES_HOST', $champPostgresHost);
defined('CHAMP_POSTGRES_PORT') || define('CHAMP_POSTGRES_PORT', (int) $champPostgresPort);
defined('CHAMP_POSTGRES_USER') || define('CHAMP_POSTGRES_USER', 'postgres');
defined('CHAMP_POSTGRES_PASSWORD') || define('CHAMP_POSTGRES_PASSWORD', '');
defined('CHAMP_WEB_PORT') || define('CHAMP_WEB_PORT', (int) $champWebPort);
{}"#,
        mysql_port,
        postgresql_port,
        web_port,
        php_env_pairs_block(&crate::addons::env_pairs(
            &crate::config::AppSettings::load().addons
        ))
    );

    fs::write(&env_file, content).map_err(|e| {
        format!(
            "Failed to write CHAMP PHP environment file {}: {}",
            env_file.display(),
            e
        )
    })?;

    Ok(env_file)
}

/// PHP appends to its error log forever and CHAMP does not reset it per start
/// like the service logs, so cap it here (PHP is not running at this point).
pub(super) fn rotate_php_error_log(log_path: &Path, max_bytes: u64) {
    let oversized = fs::metadata(log_path).is_ok_and(|metadata| metadata.len() > max_bytes);
    if oversized {
        let _ = fs::rename(log_path, log_path.with_extension("log.1"));
    }
}

/// A project connecting to host `localhost` uses the Unix socket, so PHP must
/// know where CHAMP's server keeps it.
fn php_mysql_socket_lines(paths: &RuntimePaths) -> String {
    mysql_socket_path(paths)
        .map(|socket| {
            let socket = socket.to_string_lossy();
            format!(
                "mysqli.default_socket = \"{socket}\"\npdo_mysql.default_socket = \"{socket}\"\n"
            )
        })
        .unwrap_or_default()
}

pub(super) fn apply_php_database_env(
    command: &mut Command,
    web_port: u16,
    mysql_port: u16,
    postgresql_port: u16,
) {
    let mysql_port = mysql_port.to_string();
    let postgresql_port = postgresql_port.to_string();
    command
        // php-cgi otherwise exits after 500 requests, and nothing would respawn it.
        .env("PHP_FCGI_MAX_REQUESTS", "0")
        .env("CHAMP_MYSQL_HOST", "127.0.0.1")
        .env("CHAMP_MYSQL_PORT", &mysql_port)
        .env("CHAMP_MYSQL_USER", "root")
        .env("CHAMP_MYSQL_PASSWORD", "")
        .env("CHAMP_POSTGRES_HOST", "127.0.0.1")
        .env("CHAMP_POSTGRES_PORT", &postgresql_port)
        .env("CHAMP_POSTGRES_USER", "postgres")
        .env("CHAMP_POSTGRES_PASSWORD", "")
        .env("CHAMP_WEB_PORT", web_port.to_string())
        .env("MYSQL_TCP_PORT", mysql_port)
        .env("PGHOST", "127.0.0.1")
        .env("PGPORT", postgresql_port)
        .env("PGUSER", "postgres")
        .env("PGPASSWORD", "");
}

/// Generate php-fpm.conf for static-php builds
pub(super) fn generate_php_fpm_conf(
    path: &PathBuf,
    paths: &RuntimePaths,
    php_port: u16,
) -> Result<(), String> {
    // Get current username from environment
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "nobody".to_string());

    let fpm_conf_content = format!(
        r#"; CHAMP PHP-FPM Configuration
; Optimized for local PHP development

[global]
error_log = {logs_dir}/php-fpm.log
log_level = warning

[www]
user = {user}
group = {user}
listen = 127.0.0.1:{php_port}
listen.owner = {user}
listen.group = {user}
listen.mode = 0660

; Process manager - static for better performance (no spawning delays)
pm = static
pm.max_children = 10

; Worker recycling to prevent memory leaks
pm.max_requests = 1000

; No request_terminate_timeout and no php_value[memory_limit] here: both would
; override php.ini, and with it the user's php-user.ini.
; Script errors follow php.ini (logs/php-errors.log, rotated by size). Keep
; php-fpm.log for the master only: it is truncated on every PHP start.
php_value[session.save_path] = {logs_dir}/php-sessions
"#,
        logs_dir = paths.logs_dir.display().to_string().replace('\\', "/"),
        user = user,
        php_port = php_port,
    );

    let mut file =
        File::create(path).map_err(|e| format!("Failed to create php-fpm.conf: {}", e))?;
    file.write_all(fpm_conf_content.as_bytes())
        .map_err(|e| format!("Failed to write php-fpm.conf: {}", e))?;

    Ok(())
}
