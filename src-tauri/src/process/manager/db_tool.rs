//! Database admin tool provisioning (phpMyAdmin/Adminer) helpers.

use crate::runtime::locator::RuntimePaths;
use std::fs;
use std::path::{Path, PathBuf};

pub(super) fn ensure_database_tool(
    paths: &RuntimePaths,
    web_port: u16,
    mysql_port: u16,
    postgresql_port: u16,
    database_tool_id: &str,
    postgresql: bool,
) -> Result<(), String> {
    let is_adminer = crate::runtime::packages::is_adminer_id(database_tool_id);
    // The generated login wrapper depends on the engine and its port, so it is
    // rewritten on every start, like the phpMyAdmin config.
    let write_tool_config = || -> Result<(), String> {
        if is_adminer {
            let port = if postgresql {
                postgresql_port
            } else {
                mysql_port
            };
            write_adminer_wrapper(&paths.adminer, postgresql, port)
        } else {
            write_phpmyadmin_config(&paths.adminer, web_port, mysql_port)
        }
    };

    // R-09: Reinstalling the tool (phpMyAdmin is thousands of files) on every
    // Caddy start wastes time and wipes user edits. A marker file records which
    // tool id was installed; if it matches, skip the wipe+copy. Installs from
    // before the Adminer wrapper kept Adminer itself in index.php, so those
    // have no adminer.php and are reinstalled once.
    let marker_path = paths.adminer.join(".champ-db-tool");
    if paths.adminer.exists() {
        if let Ok(existing) = fs::read_to_string(&marker_path) {
            let layout_current = !is_adminer || paths.adminer.join(ADMINER_FILE).is_file();
            if existing.trim() == database_tool_id && layout_current {
                write_tool_config()?;
                return Ok(());
            }
        }
    }

    if paths.adminer.exists() {
        fs::remove_dir_all(&paths.adminer)
            .map_err(|e| format!("Failed to reset database tool directory: {}", e))?;
    }
    fs::create_dir_all(&paths.adminer)
        .map_err(|e| format!("Failed to create database tool directory: {}", e))?;

    let index_path = paths.adminer.join("index.php");
    if let Some(source) = find_database_tool_source(paths, database_tool_id) {
        if source.is_file() {
            // Adminer is a single file; it sits behind the generated index.php.
            let target = if is_adminer {
                paths.adminer.join(ADMINER_FILE)
            } else {
                index_path.clone()
            };
            fs::copy(&source, &target).map_err(|e| {
                format!(
                    "Failed to install database tool from {}: {}",
                    source.display(),
                    e
                )
            })?;
        } else {
            copy_dir_contents(&source, &paths.adminer)?;
        }
        write_tool_config()?;
        // Only record the marker for a real install so placeholder installs are
        // retried on the next start until the real tool source exists.
        fs::write(&marker_path, database_tool_id)
            .map_err(|e| format!("Failed to write database tool marker: {}", e))?;
        return Ok(());
    }

    let tool_name = if crate::runtime::packages::is_adminer_id(database_tool_id) {
        "Adminer"
    } else {
        "phpMyAdmin"
    };
    let tool_path = if crate::runtime::packages::is_adminer_id(database_tool_id) {
        "/adminer"
    } else {
        "/phpmyadmin"
    };
    let default_connection = if postgresql {
        format!(
            "Default PostgreSQL connection: server <code>127.0.0.1:{}</code>, user <code>postgres</code>, empty password.",
            postgresql_port
        )
    } else {
        format!(
            "Default MySQL connection: server <code>127.0.0.1:{}</code>, user <code>root</code>, empty password.",
            mysql_port
        )
    };

    let placeholder = format!(
        r#"<?php
http_response_code(503);
header('Content-Type: text/html; charset=utf-8');
?>
<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>{tool_name} is not installed</title>
  <style>
    body {{ font-family: system-ui, -apple-system, Segoe UI, sans-serif; margin: 48px; line-height: 1.5; }}
    code {{ background: #f3f4f6; padding: 2px 6px; border-radius: 4px; }}
  </style>
</head>
<body>
  <h1>{tool_name} is not installed</h1>
  <p>Run the CHAMP runtime installer to install {tool_name}. After installation, open <code>{tool_path}</code> again.</p>
  <p>{default_connection}</p>
</body>
</html>
"#,
        default_connection = default_connection,
        tool_name = tool_name,
        tool_path = tool_path
    );

    fs::write(&index_path, placeholder)
        .map_err(|e| format!("Failed to create database tool placeholder: {}", e))?;

    Ok(())
}

pub(super) fn find_database_tool_source(
    paths: &RuntimePaths,
    database_tool_id: &str,
) -> Option<PathBuf> {
    let mut roots = Vec::new();

    if let Some(base_dir) = paths.config_dir.parent() {
        roots.push(base_dir.join("runtime"));
    }

    if let Some(caddy_dir) = paths.caddy.parent() {
        roots.push(caddy_dir.to_path_buf());
        if let Some(parent) = caddy_dir.parent() {
            roots.push(parent.to_path_buf());
        }
    }

    for root in roots {
        if !root.exists() {
            continue;
        }

        let direct_candidates = if crate::runtime::packages::is_adminer_id(database_tool_id) {
            vec![
                root.join("adminer").join("index.php"),
                root.join("adminer.php"),
            ]
        } else {
            vec![root.join("phpmyadmin")]
        };

        for candidate in direct_candidates {
            if candidate.is_file() || candidate.join("index.php").exists() {
                return Some(candidate);
            }
        }

        if let Ok(entries) = fs::read_dir(&root) {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = path
                    .file_name()
                    .and_then(|value| value.to_str())
                    .unwrap_or_default()
                    .to_ascii_lowercase();

                if crate::runtime::packages::is_adminer_id(database_tool_id)
                    && path.is_file()
                    && name.starts_with("adminer")
                    && name.ends_with(".php")
                {
                    return Some(path);
                }

                if crate::runtime::packages::is_phpmyadmin_id(database_tool_id)
                    && path.is_dir()
                    && name.starts_with("phpmyadmin")
                    && path.join("index.php").exists()
                {
                    return Some(path);
                }
            }
        }
    }

    None
}

pub(super) fn copy_dir_contents(source: &PathBuf, target: &PathBuf) -> Result<(), String> {
    fs::create_dir_all(target).map_err(|e| {
        format!(
            "Failed to create database tool target {}: {}",
            target.display(),
            e
        )
    })?;

    for entry in fs::read_dir(source).map_err(|e| {
        format!(
            "Failed to read database tool source {}: {}",
            source.display(),
            e
        )
    })? {
        let entry = entry.map_err(|e| format!("Failed to read database tool entry: {}", e))?;
        let source_path = entry.path();
        let target_path = target.join(entry.file_name());

        if source_path.is_dir() {
            copy_dir_contents(&source_path, &target_path)?;
        } else {
            fs::copy(&source_path, &target_path).map_err(|e| {
                format!(
                    "Failed to copy database tool file {} to {}: {}",
                    source_path.display(),
                    target_path.display(),
                    e
                )
            })?;
        }
    }

    Ok(())
}

/// Length of the phpMyAdmin blowfish secret. phpMyAdmin expects a 32-byte key.
pub(super) const BLOWFISH_SECRET_LEN: usize = 32;

/// Generate `len` cryptographically random characters drawn from [A-Za-z0-9].
///
/// The charset excludes the single quote so the value is always safe to embed
/// in a PHP single-quoted string literal.
pub(super) fn random_alphanumeric(len: usize) -> Result<String, String> {
    const CHARSET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    // Bytes at or above the largest multiple of the charset size are rejected,
    // so every character stays equally likely.
    const REJECT_FROM: u8 = (256 / CHARSET.len() * CHARSET.len()) as u8;

    let mut out = String::with_capacity(len);
    let mut bytes = [0_u8; 64];
    while out.len() < len {
        getrandom::fill(&mut bytes).map_err(|e| format!("Failed to generate secret: {}", e))?;
        out.extend(
            bytes
                .iter()
                .filter(|byte| **byte < REJECT_FROM)
                .map(|byte| CHARSET[*byte as usize % CHARSET.len()] as char)
                .take(len - out.len()),
        );
    }
    Ok(out)
}

/// Return the per-install phpMyAdmin blowfish secret, generating and persisting
/// it on first use.
///
/// The secret is stored in the CHAMP config directory at
/// `phpmyadmin-blowfish.secret`. If that file already holds exactly
/// `BLOWFISH_SECRET_LEN` characters (after trimming) it is reused; otherwise a
/// fresh random secret is generated and written back. If the file cannot be
/// written, the secret still works for this run. (S-04)
pub(super) fn champ_blowfish_secret() -> Result<String, String> {
    let config_dir = match crate::runtime::locator::get_app_data_paths() {
        Ok(paths) => paths.config_dir,
        Err(_) => return random_alphanumeric(BLOWFISH_SECRET_LEN),
    };

    let secret_path = config_dir.join("phpmyadmin-blowfish.secret");

    if let Ok(existing) = fs::read_to_string(&secret_path) {
        let trimmed = existing.trim();
        if trimmed.len() == BLOWFISH_SECRET_LEN {
            return Ok(trimmed.to_string());
        }
    }

    let secret = random_alphanumeric(BLOWFISH_SECRET_LEN)?;

    // Best-effort persistence. If we can't write it, still return the freshly
    // generated secret so phpMyAdmin gets a non-constant key this run.
    let _ = fs::create_dir_all(&config_dir);
    let _ = crate::fs_util::write_private(&secret_path, &secret);

    Ok(secret)
}

/// PHP defining `champ_request_is_local()`: true only for a browser on this
/// computer. Shared by the Adminer wrapper and the phpMyAdmin config so both
/// tools draw the same line.
///
/// Caddy 403s any database-tool request that arrives with X-Forwarded-For
/// (HTTPS Preview) or a non-local Host, and then adds its own
/// X-Forwarded-For/-Host/-Proto to every request it hands to PHP. So those
/// headers are checked for local values, never for presence: a presence check
/// refuses every local visit.
const LOCAL_REQUEST_CHECK_PHP: &str = r#"if (!function_exists('champ_request_is_local')) {
    function champ_request_is_local()
    {
        $value = function ($key) {
            return isset($_SERVER[$key]) ? (string) $_SERVER[$key] : '';
        };
        $loopback = function ($ip) {
            return in_array(trim($ip), array('127.0.0.1', '::1'), true);
        };
        $localHost = function ($host) {
            $host = preg_replace('~:\d+$~', '', strtolower(trim($host)));
            return in_array($host, array('localhost', '127.0.0.1', '[::1]'), true);
        };
        // Every entry of a comma-separated header passes $test.
        $each = function ($list, $test) {
            foreach (explode(',', $list) as $part) {
                if (!$test($part)) {
                    return false;
                }
            }
            return true;
        };

        if (!$loopback($value('REMOTE_ADDR'))) {
            return false;
        }
        foreach (array('HTTP_FORWARDED', 'HTTP_CF_CONNECTING_IP', 'HTTP_CF_RAY', 'HTTP_X_REAL_IP') as $header) {
            if ($value($header) !== '') {
                return false;
            }
        }
        $forwardedFor = $value('HTTP_X_FORWARDED_FOR');
        if ($forwardedFor !== '' && !$each($forwardedFor, $loopback)) {
            return false;
        }
        $forwardedHost = $value('HTTP_X_FORWARDED_HOST');
        if ($forwardedHost !== '' && !$each($forwardedHost, $localHost)) {
            return false;
        }
        return $localHost($value('HTTP_HOST'));
    }
}
"#;

/// Write phpMyAdmin's `config.inc.php`.
///
/// A browser on this computer (`LOCAL_REQUEST_CHECK_PHP`) is signed in as
/// `root` with `auth_type = config`, so no login form is shown. Every other
/// request gets the normal cookie login form. `auth_type` is a long-standing
/// phpMyAdmin setting, so this needs nothing from phpMyAdmin's internals.
pub(super) fn write_phpmyadmin_config(
    target: &Path,
    web_port: u16,
    mysql_port: u16,
) -> Result<(), String> {
    // S-04: Use a per-install random secret instead of a shared hardcoded
    // constant. The charset is restricted to [A-Za-z0-9] so the value can never
    // contain a single quote that would break the PHP string literal below.
    let blowfish_secret = champ_blowfish_secret()?;
    let config = phpmyadmin_config(&blowfish_secret, web_port, mysql_port);

    fs::create_dir_all(target.join("tmp")).map_err(|e| {
        format!(
            "Failed to create phpMyAdmin temp directory {}: {}",
            target.join("tmp").display(),
            e
        )
    })?;
    fs::write(target.join("config.inc.php"), config)
        .map_err(|e| format!("Failed to write phpMyAdmin config: {}", e))
}

fn phpmyadmin_config(blowfish_secret: &str, web_port: u16, mysql_port: u16) -> String {
    PHPMYADMIN_CONFIG_TEMPLATE
        .replace("{{LOCAL_CHECK}}", LOCAL_REQUEST_CHECK_PHP)
        .replace("{{SECRET}}", blowfish_secret)
        .replace("{{WEB_PORT}}", &web_port.to_string())
        .replace("{{MYSQL_PORT}}", &mysql_port.to_string())
}

const PHPMYADMIN_CONFIG_TEMPLATE: &str = r#"<?php
// Generated by CHAMP on every web server start. Edits are overwritten.
// Signs this computer in to the local database; see write_phpmyadmin_config.

{{LOCAL_CHECK}}
$cfg['blowfish_secret'] = '{{SECRET}}';
$cfg['PmaAbsoluteUri'] = 'http://localhost:{{WEB_PORT}}/phpmyadmin/';
$i = 0;
$i++;
$cfg['Servers'][$i]['host'] = '127.0.0.1';
$cfg['Servers'][$i]['port'] = '{{MYSQL_PORT}}';
$cfg['Servers'][$i]['AllowNoPassword'] = true;
if (champ_request_is_local()) {
    $cfg['Servers'][$i]['auth_type'] = 'config';
    $cfg['Servers'][$i]['user'] = 'root';
    $cfg['Servers'][$i]['password'] = '';
} else {
    $cfg['Servers'][$i]['auth_type'] = 'cookie';
}
$cfg['CheckConfigurationPermissions'] = false;
$cfg['TempDir'] = __DIR__ . '/tmp';
"#;

/// Where the real Adminer file lives inside the tool directory. `index.php` is
/// the generated wrapper from `write_adminer_wrapper`.
pub(super) const ADMINER_FILE: &str = "adminer.php";

/// Write the `index.php` that loads Adminer with a CHAMP customization.
///
/// Adminer calls a global `adminer_object()` when one exists, so the wrapper
/// returns a subclass of `Adminer\Adminer` that:
/// - pre-fills the login form with the stack's engine, `127.0.0.1:<port>` and
///   the default user (`postgres` or `root`),
/// - accepts the empty password, which stock Adminer refuses,
/// - submits the form once on page load.
///
/// All three apply only to requests made on this computer
/// (`LOCAL_REQUEST_CHECK_PHP`); anything else gets stock Adminer. Covered by
/// `local_login_tests`, which run the wrapper in PHP.
pub(super) fn write_adminer_wrapper(
    target: &Path,
    postgresql: bool,
    port: u16,
) -> Result<(), String> {
    let (driver, username) = if postgresql {
        ("pgsql", "postgres")
    } else {
        ("server", "root")
    };
    let wrapper = ADMINER_WRAPPER_TEMPLATE
        .replace("{{LOCAL_CHECK}}", LOCAL_REQUEST_CHECK_PHP)
        .replace("{{DRIVER}}", driver)
        .replace("{{SERVER}}", &format!("127.0.0.1:{}", port))
        .replace("{{USERNAME}}", username);

    fs::write(target.join("index.php"), wrapper)
        .map_err(|e| format!("Failed to write Adminer login wrapper: {}", e))?;
    write_adminer_theme(target)
}

/// Adminer links `adminer.css` from its own folder after its built-in styles,
/// so this file restyles Adminer (royal purple and gold, light and dark)
/// without touching Adminer itself. Its fonts are CHAMP's own, served from
/// `fonts/` beside it, so the theme works offline. Rewritten on every start,
/// like the wrapper.
pub(super) const ADMINER_THEME_FILE: &str = "adminer.css";
const ADMINER_THEME_CSS: &str = include_str!("adminer-theme/adminer.css");

/// Font files the theme's `@font-face` rules load, with their SIL OFL 1.1
/// licenses, which must travel with the fonts.
const ADMINER_THEME_FONTS: &[(&str, &[u8])] = &[
    (
        "ibm-plex-sans-thai-thai-400-normal.woff2",
        include_bytes!("adminer-theme/fonts/ibm-plex-sans-thai-thai-400-normal.woff2"),
    ),
    (
        "ibm-plex-sans-thai-latin-400-normal.woff2",
        include_bytes!("adminer-theme/fonts/ibm-plex-sans-thai-latin-400-normal.woff2"),
    ),
    (
        "ibm-plex-sans-thai-thai-600-normal.woff2",
        include_bytes!("adminer-theme/fonts/ibm-plex-sans-thai-thai-600-normal.woff2"),
    ),
    (
        "ibm-plex-sans-thai-latin-600-normal.woff2",
        include_bytes!("adminer-theme/fonts/ibm-plex-sans-thai-latin-600-normal.woff2"),
    ),
    (
        "bai-jamjuree-thai-600-normal.woff2",
        include_bytes!("adminer-theme/fonts/bai-jamjuree-thai-600-normal.woff2"),
    ),
    (
        "bai-jamjuree-latin-600-normal.woff2",
        include_bytes!("adminer-theme/fonts/bai-jamjuree-latin-600-normal.woff2"),
    ),
    (
        "ibm-plex-mono-latin-400-normal.woff2",
        include_bytes!("adminer-theme/fonts/ibm-plex-mono-latin-400-normal.woff2"),
    ),
    (
        "ibm-plex-mono-latin-500-normal.woff2",
        include_bytes!("adminer-theme/fonts/ibm-plex-mono-latin-500-normal.woff2"),
    ),
    (
        "OFL-IBM-Plex-Sans-Thai.txt",
        include_bytes!("adminer-theme/fonts/OFL-IBM-Plex-Sans-Thai.txt"),
    ),
    (
        "OFL-IBM-Plex-Mono.txt",
        include_bytes!("adminer-theme/fonts/OFL-IBM-Plex-Mono.txt"),
    ),
    (
        "OFL-Bai-Jamjuree.txt",
        include_bytes!("adminer-theme/fonts/OFL-Bai-Jamjuree.txt"),
    ),
];

fn write_adminer_theme(target: &Path) -> Result<(), String> {
    fs::write(target.join(ADMINER_THEME_FILE), ADMINER_THEME_CSS)
        .map_err(|e| format!("Failed to write Adminer theme: {}", e))?;
    let fonts = target.join("fonts");
    fs::create_dir_all(&fonts)
        .map_err(|e| format!("Failed to create Adminer theme fonts folder: {}", e))?;
    for (name, bytes) in ADMINER_THEME_FONTS {
        fs::write(fonts.join(name), bytes)
            .map_err(|e| format!("Failed to write Adminer theme font {}: {}", name, e))?;
    }
    Ok(())
}

const ADMINER_WRAPPER_TEMPLATE: &str = r#"<?php
// Generated by CHAMP on every web server start. Edits are overwritten.
// Signs this computer in to the local database; see write_adminer_wrapper.

{{LOCAL_CHECK}}
function adminer_object()
{
    if (!class_exists('ChampAdminer', false)) {
        class ChampAdminer extends \Adminer\Adminer
        {
            const CHAMP_DRIVER = '{{DRIVER}}';
            const CHAMP_SERVER = '{{SERVER}}';
            const CHAMP_USERNAME = '{{USERNAME}}';

            private function champLocal()
            {
                return champ_request_is_local();
            }

            // A fresh visit, not a form Adminer is showing for a server or user
            // already in the URL (an expired session, or a login that failed).
            private function champFresh()
            {
                $server = defined('Adminer\SERVER') ? constant('Adminer\SERVER') : (isset($_GET['server']) ? $_GET['server'] : '');
                return $server == '' && (!isset($_GET['username']) || $_GET['username'] == '');
            }

            // The sign-in itself uses only the login() hook, which every Adminer
            // since 4.x has. The prefill and auto-submit below are extras: each
            // checks the Adminer helpers it needs and steps aside when a newer
            // Adminer renamed one, so an update can never break the page.
            function login($login, $password)
            {
                if ($this->champLocal()) {
                    return true;
                }
                return parent::login($login, $password);
            }

            function loginFormField($name, $heading, $value)
            {
                if (!$this->champLocal() || !$this->champFresh()) {
                    return parent::loginFormField($name, $heading, $value);
                }
                if ($name == 'driver') {
                    if (function_exists('Adminer\html_select') && function_exists('Adminer\on') && class_exists('Adminer\SqlDriver', false) && isset(\Adminer\SqlDriver::$drivers[self::CHAMP_DRIVER])) {
                        $value = \Adminer\html_select('auth[driver]', \Adminer\SqlDriver::$drivers, self::CHAMP_DRIVER, \Adminer\on('change', 'loginDriver'));
                    }
                } elseif ($name == 'server') {
                    $value = str_replace("value=''", "value='" . htmlspecialchars(self::CHAMP_SERVER, ENT_QUOTES) . "'", $value);
                } elseif ($name == 'username') {
                    $value = str_replace('value=""', 'value="' . htmlspecialchars(self::CHAMP_USERNAME, ENT_QUOTES) . '"', $value);
                }
                return parent::loginFormField($name, $heading, $value);
            }

            function loginForm()
            {
                parent::loginForm();
                // script() adds the nonce Adminer's Content-Security-Policy needs.
                if (!function_exists('Adminer\script') || !$this->champLocal() || !$this->champFresh()) {
                    return;
                }
                // Submit once. Skip it when Adminer shows an error or a notice
                // such as "Logout successful", and when the last automatic try
                // came back to this form a moment ago.
                echo \Adminer\script("(function () {
  var field = document.getElementById('username');
  if (!field || !field.form || document.querySelector('.error, .message')) return;
  var key = 'champ-adminer-auto-login';
  var last = Number(sessionStorage.getItem(key)) || 0;
  if (Date.now() - last < 15000) return;
  sessionStorage.setItem(key, String(Date.now()));
  field.form.submit();
})();");
            }
        }
    }
    return new ChampAdminer();
}

require __DIR__ . '/adminer.php';
"#;

#[cfg(test)]
mod local_login_tests {
    //! Runs the generated Adminer wrapper and phpMyAdmin config under a real
    //! PHP (Adminer against stand-ins), so the local sign-in is checked as PHP
    //! actually executes it.

    use super::write_adminer_wrapper;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// Like Adminer 5/6: namespaced, and `login()` refuses an empty password.
    const STUB_ADMINER: &str = r#"<?php
namespace Adminer;
const SERVER = '';
class SqlDriver { static $drivers = array('server' => 'MySQL', 'pgsql' => 'PostgreSQL'); }
function html_select($name, $options, $value = '', $attrs = '') { return "<select name='$name' data-selected='$value'></select>"; }
function on($event, $function) { return ''; }
function h($string) { return htmlspecialchars($string, ENT_QUOTES); }
function script($source) { return "<script>$source</script>"; }
class Adminer {
    function login($login, $password) { return $password == '' ? 'Adminer does not support accessing a database without a password.' : true; }
    function loginFormField($name, $heading, $value) { return $heading . $value . "\n"; }
    function loginForm() {
        echo $this->loginFormField('driver', '', "<select name='auth[driver]'></select>");
        echo $this->loginFormField('server', '', "<input name='auth[server]' value=''>");
        echo $this->loginFormField('username', '', '<input name="auth[username]" id="username" value="">');
    }
}
champ_report(adminer_object());
"#;

    /// A future Adminer that dropped the helper functions the prefill uses.
    /// The wrapper must still load and still accept the empty password.
    const STUB_ADMINER_WITHOUT_HELPERS: &str = r#"<?php
namespace Adminer;
class Adminer {
    function login($login, $password) { return $password == '' ? 'refused' : true; }
    function loginFormField($name, $heading, $value) { return $heading . $value . "\n"; }
    function loginForm() {
        echo $this->loginFormField('server', '', "<input name='auth[server]' value=''>");
        echo $this->loginFormField('username', '', '<input id="username" value="">');
    }
}
champ_report(adminer_object());
"#;

    const RUNNER: &str = r#"<?php
$_SERVER = array_merge($_SERVER, json_decode(getenv('CHAMP_TEST_SERVER'), true));
$_GET = array();
function champ_report($adminer) {
    $result = $adminer->login('root', '');
    echo 'LOGIN=', $result === true ? 'accepted' : 'refused', "\n";
    ob_start();
    $adminer->loginForm();
    $form = ob_get_clean();
    echo 'PREFILL=', strpos($form, '127.0.0.1:3306') !== false ? 'yes' : 'no', "\n";
}
require __DIR__ . '/index.php';
"#;

    fn php_cli() -> Option<PathBuf> {
        if let Some(path) = std::env::var_os("CHAMP_TEST_PHP") {
            return Some(PathBuf::from(path));
        }
        if Command::new("php").arg("-v").output().is_ok() {
            return Some(PathBuf::from("php"));
        }
        let runtime = crate::runtime::locator::get_app_data_paths()
            .ok()?
            .config_dir
            .parent()?
            .join("runtime")
            .join("php_versions");
        let exe = if cfg!(windows) { "php.exe" } else { "php" };
        std::fs::read_dir(runtime)
            .ok()?
            .flatten()
            .map(|entry| entry.path().join(exe))
            .find(|path| path.is_file())
    }

    fn run(php: &Path, stub: &str, server: &[(&str, &str)]) -> String {
        let dir = tempfile::tempdir().unwrap();
        write_adminer_wrapper(dir.path(), false, 3306).unwrap();
        std::fs::write(dir.path().join(super::ADMINER_FILE), stub).unwrap();
        std::fs::write(dir.path().join("runner.php"), RUNNER).unwrap();
        run_runner(php, dir.path(), server)
    }

    /// Loads config.inc.php the way phpMyAdmin does (into `$cfg`), twice, as
    /// phpMyAdmin may, and reports the first server's sign-in settings.
    const PHPMYADMIN_RUNNER: &str = r#"<?php
$_SERVER = array_merge($_SERVER, json_decode(getenv('CHAMP_TEST_SERVER'), true));
for ($load = 0; $load < 2; $load++) {
    $cfg = array();
    require __DIR__ . '/config.inc.php';
}
$server = $cfg['Servers'][1];
echo 'AUTH=', $server['auth_type'], "\n";
echo 'USER=', isset($server['user']) ? $server['user'] : '', "\n";
echo 'NOPASS=', !empty($server['AllowNoPassword']) ? 'yes' : 'no', "\n";
"#;

    fn run_phpmyadmin(php: &Path, server: &[(&str, &str)]) -> String {
        let dir = tempfile::tempdir().unwrap();
        let config = super::phpmyadmin_config("0123456789abcdef0123456789abcdef", 8080, 3306);
        std::fs::write(dir.path().join("config.inc.php"), config).unwrap();
        std::fs::write(dir.path().join("runner.php"), PHPMYADMIN_RUNNER).unwrap();
        run_runner(php, dir.path(), server)
    }

    fn run_runner(php: &Path, dir: &Path, server: &[(&str, &str)]) -> String {
        let server: serde_json::Map<String, serde_json::Value> = server
            .iter()
            .map(|(k, v)| (k.to_string(), serde_json::Value::from(*v)))
            .collect();
        let output = Command::new(php)
            .args(["-n", "-d", "display_errors=stderr"])
            .arg(dir.join("runner.php"))
            .env(
                "CHAMP_TEST_SERVER",
                serde_json::Value::Object(server).to_string(),
            )
            .output()
            .expect("failed to run PHP");
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        assert!(
            output.status.success(),
            "PHP failed: {}\n{}",
            stdout,
            String::from_utf8_lossy(&output.stderr)
        );
        stdout
    }

    /// What PHP-FPM receives for a browser on this computer: Caddy's
    /// php_fastcgi adds X-Forwarded-* to every request it passes on.
    const LOCAL_THROUGH_CADDY: &[(&str, &str)] = &[
        ("REMOTE_ADDR", "127.0.0.1"),
        ("HTTP_HOST", "localhost:8080"),
        ("HTTP_X_FORWARDED_HOST", "localhost:8080"),
        ("HTTP_X_FORWARDED_PROTO", "http"),
        ("HTTP_X_FORWARDED_FOR", "127.0.0.1"),
    ];

    #[test]
    fn local_browser_through_caddy_signs_in_without_password() {
        let Some(php) = php_cli() else {
            eprintln!("skipped: no PHP CLI (set CHAMP_TEST_PHP)");
            return;
        };
        let out = run(&php, STUB_ADMINER, LOCAL_THROUGH_CADDY);
        assert!(out.contains("LOGIN=accepted"), "{out}");
        assert!(out.contains("PREFILL=yes"), "{out}");

        let ipv6 = [
            ("REMOTE_ADDR", "::1"),
            ("HTTP_HOST", "127.0.0.1:8080"),
            ("HTTP_X_FORWARDED_HOST", "127.0.0.1:8080"),
            ("HTTP_X_FORWARDED_PROTO", "http"),
            ("HTTP_X_FORWARDED_FOR", "::1"),
        ];
        assert!(run(&php, STUB_ADMINER, &ipv6).contains("LOGIN=accepted"));
    }

    #[test]
    fn non_local_requests_keep_the_password_requirement() {
        let Some(php) = php_cli() else {
            eprintln!("skipped: no PHP CLI (set CHAMP_TEST_PHP)");
            return;
        };
        for server in non_local_requests() {
            let out = run(&php, STUB_ADMINER, &server);
            assert!(out.contains("LOGIN=refused"), "{server:?}: {out}");
            assert!(out.contains("PREFILL=no"), "{server:?}: {out}");
        }
    }

    /// The local request with one value swapped for something that is not
    /// this computer: HTTPS Preview, another machine, or a proxy.
    fn non_local_requests() -> Vec<Vec<(&'static str, &'static str)>> {
        let with = |key: &'static str, value: &'static str| {
            let mut server: Vec<(&str, &str)> = LOCAL_THROUGH_CADDY
                .iter()
                .copied()
                .filter(|(k, _)| *k != key)
                .collect();
            server.push((key, value));
            server
        };
        vec![
            with("HTTP_HOST", "example.ngrok-free.app"),
            with("HTTP_X_FORWARDED_HOST", "example.ngrok-free.app"),
            with("HTTP_X_FORWARDED_FOR", "203.0.113.9"),
            with("REMOTE_ADDR", "192.168.1.20"),
            with("HTTP_CF_CONNECTING_IP", "203.0.113.9"),
            with("HTTP_X_REAL_IP", "203.0.113.9"),
        ]
    }

    #[test]
    fn wrapper_survives_an_adminer_without_the_prefill_helpers() {
        let Some(php) = php_cli() else {
            eprintln!("skipped: no PHP CLI (set CHAMP_TEST_PHP)");
            return;
        };
        let out = run(&php, STUB_ADMINER_WITHOUT_HELPERS, LOCAL_THROUGH_CADDY);
        assert!(out.contains("LOGIN=accepted"), "{out}");
    }

    #[test]
    fn adminer_gets_the_champ_theme_next_to_it() {
        let dir = tempfile::tempdir().unwrap();
        write_adminer_wrapper(dir.path(), false, 3306).unwrap();
        let css = std::fs::read_to_string(dir.path().join(super::ADMINER_THEME_FILE)).unwrap();
        assert_eq!(css, super::ADMINER_THEME_CSS);
        // Adminer offers dark mode for a custom stylesheet only when it has a
        // dark media query.
        assert!(css.contains("prefers-color-scheme: dark"));
    }

    #[test]
    fn every_theme_font_the_css_loads_is_installed() {
        let dir = tempfile::tempdir().unwrap();
        write_adminer_wrapper(dir.path(), false, 3306).unwrap();
        let css = super::ADMINER_THEME_CSS;
        let mut loaded = 0;
        for part in css.split("url(\"fonts/").skip(1) {
            let name = &part[..part.find('"').unwrap()];
            assert!(
                dir.path().join("fonts").join(name).is_file(),
                "adminer.css loads fonts/{name}, which is not installed"
            );
            loaded += 1;
        }
        assert_eq!(loaded, 8, "expected the eight @font-face files");
        for license in [
            "OFL-IBM-Plex-Sans-Thai.txt",
            "OFL-IBM-Plex-Mono.txt",
            "OFL-Bai-Jamjuree.txt",
        ] {
            assert!(dir.path().join("fonts").join(license).is_file());
        }
    }

    #[test]
    fn phpmyadmin_signs_in_a_local_browser_as_root() {
        let Some(php) = php_cli() else {
            eprintln!("skipped: no PHP CLI (set CHAMP_TEST_PHP)");
            return;
        };
        let out = run_phpmyadmin(&php, LOCAL_THROUGH_CADDY);
        assert!(out.contains("AUTH=config"), "{out}");
        assert!(out.contains("USER=root"), "{out}");
    }

    #[test]
    fn phpmyadmin_shows_the_login_form_to_non_local_requests() {
        let Some(php) = php_cli() else {
            eprintln!("skipped: no PHP CLI (set CHAMP_TEST_PHP)");
            return;
        };
        for server in non_local_requests() {
            let out = run_phpmyadmin(&php, &server);
            assert!(out.contains("AUTH=cookie"), "{server:?}: {out}");
            assert!(out.contains("USER=\n"), "{server:?}: {out}");
        }
    }
}
