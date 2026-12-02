# Changelog

All notable changes to CHAMP. Versions follow [Semantic Versioning](https://semver.org/);
the format follows [Keep a Changelog](https://keepachangelog.com/).

## [2.3.0] - 2026-12-02

phpMyAdmin and Adminer open already signed in, Adminer gets a royal purple theme,
installs always fetch the newest upstream release on LTS or mature lines, and
a broad reliability and security pass across the stack.

### Added

- **A new look for Adminer: CHAMP Royal** (designed by Thirawat
  Sinlapasomsak). The side panel opens with a violet header card with large
  rounded bottom corners, floating on a soft violet shadow, holding a white
  pill to pick the database and glassy SQL command,
  Import, Export, and Create table buttons; below it the table list shows a
  "Select" pill on hover and a gold bar on the open table. Corners are
  rounded throughout. A page's views and actions (Select data, Show
  structure, Alter table, New item, Database schema, Privileges ...) are
  rounded buttons, each with its own icon. The main action has the violet
  gradient, Delete/Drop/Truncate are red, data tables are compact like a
  spreadsheet so more rows fit, with a sticky header and monospace values,
  NULL is greyed out,
  collapsed sections (Select, Search, Sort) show as "+" toggles, a green dot
  shows who is signed in, and the login page is a centered card. Light and
  dark mode follow the system, and CHAMP's own fonts (IBM Plex Sans Thai,
  Bai Jamjuree, IBM Plex Mono) ship with it, so it works offline. It is a
  plain stylesheet Adminer loads by itself (`adminer.css`), so Adminer
  updates keep working; anything a new Adminer renames falls back to
  Adminer's own look.
- **phpMyAdmin signs in on its own.** On this computer phpMyAdmin opens
  straight to the databases as `root`, with no login form. Requests from
  anywhere else (HTTPS Preview, another machine, a proxy) still get the
  normal login form, and Caddy keeps refusing them before that (403).
- **Always the newest release, on safe lines.** Caddy, PHP, MySQL,
  PostgreSQL, phpMyAdmin, Adminer, ngrok, and the add-ons resolve the newest
  upstream release before every install, with SHA-256 where upstream
  publishes one; a failed lookup keeps the last known entry. MySQL offers
  only supported LTS lines and defaults to the newest one. PHP, PostgreSQL,
  and Caddy, which publish no LTS, default to the newest line that has had a
  patch release, so a brand-new x.y.0 waits.
- **`.htaccess` deny rules beyond "Deny from all".** `<Files>` /
  `<FilesMatch>` denies and unconditional `RewriteRule … [F]/[G]` become
  case-insensitive 403s on both the path site and project domains, front
  controllers keep `$N` captures and `[QSA]`, and Caddy reloads by itself
  when `.htaccess` files or `public/` roots change.

### Fixed

- **Adminer signs in on its own again.** Opening Adminer showed "Adminer
  does not support accessing a database without a password." Caddy adds
  `X-Forwarded-*` headers to every request it hands to PHP, and CHAMP's
  Adminer wrapper read their mere presence as HTTPS Preview, so it never
  applied the passwordless local sign-in. Adminer and phpMyAdmin now share
  one check that those headers carry local values. The prefill and
  auto-submit step aside if a future Adminer renames a helper they use, so
  an Adminer update cannot break the sign-in. New tests run both tools'
  generated PHP.
- phpMyAdmin never downloaded on a database-tool switch.
- 22 edge cases found by new tests: `.htaccess` translation, tar symlink
  chains, php.ini quoting, logfmt parsing, byte formatting, argument
  splitting, bucket names, and settings validation. On Linux and macOS a
  backslash in a folder name is kept instead of becoming a path separator.
- Every exit request (including Cmd+Q) runs the normal shutdown; a stale
  PHP-FPM port is reclaimed; adopted PIDs are verified before they are
  stopped; services come back after a failed update install.
- Settings: a read error no longer resets every setting; merged settings are
  validated on save and keep the ngrok domain and HTTPS port; agent
  connector changes apply one at a time.
- Runtime installs run one at a time, use a read timeout instead of a
  15-minute total cap, clean up partial files, and restart an add-on after a
  failed reinstall. PHP markers track the branch actually installed; MySQL
  reinstalls on a release-line change.
- Background tasks stop together with their child processes and never start
  a second copy after a failed stop. PostgreSQL initdb has a timeout. PHP
  errors go to the rotated `php-errors.log` on every platform.
- The dashboard refreshes settings and add-ons after agent actions, the
  latest status response wins, Ctrl+, cannot close Settings mid-save, and
  update checks wait for settings.

### Security

- Secrets (agent token, ngrok authtoken) get an owner+SYSTEM-only ACL on
  Windows.
- Archives: tar symlinks and hard links that point outside the destination
  are refused.
- The checksum lookup resolves the same version as the download URL.
- Data-folder paths Caddy would misread (`{`, `}`, `"`) are refused.
- Centrifugo accepts local origins only.
- MCP connector: protocol-version header check, batch and notification
  handling, a 45 s tool deadline, a header read timeout, a connection cap,
  and a case-insensitive bearer scheme.

### Changed

- One verified download path for add-ons, the Log Doctor model, and ngrok;
  Caddyfile generation split up and deduplicated; MySQL detection unified;
  dead code and unused translation keys removed.

## [2.2.1] - 2026-12-01

Bug-fix release: agent setup that works on Qwen Code Desktop, a clear
explanation when the static ngrok domain belongs to another account,
and dependency updates.

### Fixed

- **Qwen Code setup works on Qwen Code Desktop.** The snippet was a
  `qwen mcp add` terminal command, but Desktop ships no `qwen` command on
  PATH. The snippet is now the `mcpServers` key to merge into
  `~/.qwen/settings.json`, which CLI and Desktop both read, with a
  bilingual warning to merge rather than replace the file.
- **HTTPS Preview explains a static domain from another account.** ngrok
  ERR_NGROK_313 (free plans may only use their own reserved domain) now
  shows a tailored message: the static domain must belong to the same
  ngrok account as the authtoken, or clear it for a random URL.

### Added

- The guide explains how to verify each client connection (per-CLI
  `mcp list`, `/mcp` in Qwen Code, the IDE's MCP panel) and what 401 vs
  403 responses mean.

### Changed

- Dependencies: Tauri 2.13 (Rust and JS), Vite 8.4, Vitest 5.1.2,
  lucide-react 1.84; Rust sysinfo 0.40 (status-bar metrics now degrade
  gracefully instead of failing), getrandom 0.4, windows-sys 0.101,
  tokio 1.54, zip 9.9 and the rest of the lockfile refreshed.

## [2.2.0] - 2026-12-01

Project domains open without a port, HTTPS Preview no longer jumps back to
localhost, and the agent connector covers many more AI coding tools.

### Added

- **More AI coding clients in Settings → AI agent connector.** Qwen Code,
  Gemini CLI, iFlow CLI, CodeBuddy, Trae, Windsurf (Devin), Cline, and Zed
  join Claude Code, Codex, Cursor, VS Code, and Claude Desktop, plus a
  Generic JSON entry for any other MCP client. Every setup snippet follows
  the vendor's documented configuration format. The picker is now a grouped
  dropdown (CLI / IDE / Desktop / other), so the panel stays compact no
  matter how many clients are listed.
- **Project domains without a port.** When port 80 is free at web-server
  start, `http://<folder>.localhost/` opens with no `:8080` suffix. The
  port-80 listener is loopback-only and serves the same project domains;
  the path site keeps its configured port. When port 80 is taken (or on
  Linux without low-port rights), everything stays at `:<web port>` as
  before, and a port grabbed between the check and the bind makes CHAMP
  retry without it instead of failing the stack.
- **Reserved ngrok domain for HTTPS Preview.** Save a static domain from
  your ngrok account in the Static domain field on the HTTPS Preview card;
  CHAMP starts the tunnel on it (`ngrok http … --url=https://<domain>`) so
  the public link stays the same on every start, with no separate ngrok
  command to run. Leave it empty for a random domain per start.

### Fixed

- **HTTPS Preview sent visitors back to localhost.** The project links on
  the CHAMP start page were absolute `http://<folder>.localhost:<port>/`
  URLs, so clicking one through the ngrok domain left the tunnel. Links are
  now relative paths that work on any host; on this machine the page
  upgrades them to each project's own domain. Through the tunnel, PHP sees
  the ngrok host, so app redirects built from the request host stay on the
  ngrok domain too. An app whose APP_URL (or framework base URL) is pinned
  to localhost still needs that value changed; the guide explains this.
- **Cramped dashboard at default and narrow window sizes.** The static-domain
  form stays collapsed to a single row behind a button, so the HTTPS Preview
  card keeps its height and no longer pushes the shortcuts card below the
  fold at the default window size.

## [2.1.3] - 2026-11-30

PHP settings now survive restarts, and PHP extensions can be switched on and off
from Settings and from AI agents.

### Fixed

- **Changes to `php.ini` disappeared after a restart.** CHAMP rewrites
  `config/php.ini` every time PHP starts, so lines added to it (for example
  `extension=gd`) were lost and the extension never loaded. Your own values now
  live in `config/php-user.ini`, which CHAMP never overwrites and loads last, so
  its values win. Lines still added to `php.ini` are moved there (extensions
  become switches) on the next start instead of being lost, including lines
  added before this update.
- **`php` and Composer in a terminal loaded fewer extensions than the website.**
  The PHP command line now reads the same php.ini as PHP-FPM: it is written next
  to `php.exe`, and CHAMP's terminal (`Ctrl/Cmd + T`) sets `PHPRC`. Composer no
  longer reports a missing `ext-gd` when the website has it.
- **Narrow windows cut the dashboard off on the right.** Below about 850px wide
  the status bar pushed the whole window wider than the screen, hiding the EN
  button, the database node, and half the service cards. The data path in the
  status bar now shortens with "…" instead, and the network figure and credit
  hide at narrow widths. Side cards no longer stretch to the tallest card when
  they move under the services, and maximized windows on large screens use more
  of the width with the three services on one row.

### Added

- **Settings → PHP Extensions.** Every extension file of the active PHP, each with
  a switch. Switches are saved per PHP version and PHP restarts by itself.
- **More extensions on by default:** gd, fileinfo, zip, intl, and exif, which
  Laravel, WordPress, and Composer packages expect.
- **AI agent tools:** `list_php_extensions` (which extensions have a file, are on,
  and are loaded), `set_php_extension`, and `set_php_ini` for common values such
  as `memory_limit` and `upload_max_filesize` (paths and commands cannot be set).
  The two tools that change things are hidden in read-only mode.
- `get_php_info` now reports the php.ini PHP actually loaded, which ini files are
  regenerated on restart, and whether a plain `php` in a terminal loads the same
  extensions. `get_settings` includes the saved extension switches.

### Changed

- **Simpler release page.** Each release now starts with a "Which file do I
  download?" table, and the signature files nobody downloads are gone (19 files
  down to 12). The Mac downloads are named `macOS_Apple-Silicon.dmg` and
  `macOS_Intel.dmg`, with step-by-step instructions for the first open.

## [2.1.2] - 2026-11-24

Reliability fixes for the web server configuration, service control, and add-on
installs, plus dependency security updates.

### Fixed

- **Caddyfile broke on some `.htaccess` paths and rules.** Quoted values gained an
  extra backslash, and values starting with `#`, `<<`, a quote or backtick, a lone
  `{` or `}`, or ending in `\` were misread by Caddy (a trailing `\` could stop the
  web server from starting). These values are now quoted the way Caddy reads them.
- **Start and stop could stop working until a restart.** After one internal error,
  starting or stopping services, ngrok tunnels, and the shutdown that stops MySQL,
  PHP, Caddy, and ngrok could fail every time. CHAMP now recovers and carries on.
- **Add-on file permissions.** Installing an add-on no longer marks every file as
  executable (for example phpMyAdmin's `.php` files). Executable files are now set
  the same way for `.tar.gz` and `.tar.xz` downloads, and a failed install (for
  example a full disk) is reported instead of leaving a broken add-on.
- **Busy or hidden window.** The add-on and background task lists no longer send
  overlapping requests while CHAMP is busy, and they pause while the window is
  hidden.
- **AI agent connector under load.** When the connector could not accept new
  connections (for example when the system ran out of file handles), it retried
  non-stop and kept a CPU core busy. It now waits briefly between tries.
- The "Copied" notice no longer stays stuck after copying twice or closing a page.

### Security

- Updated frontend and Rust dependencies, including fixes for RUSTSEC-2026-0592
  (`url`) and RUSTSEC-2026-0594 (`cookie`).

## [2.1.1] - 2026-11-23

Fixes for project domains (`http://<folder>.localhost`) and the start page at
`http://localhost:8080/`.

### Fixed

- **Redirect loop on project domains** (`ERR_TOO_MANY_REDIRECTS`). A project served
  from its folder root whose `index.php` redirects to a relative address (for example
  `Location: view/index`) looped forever (`/view/view/view/...`). The cause: the domain
  site did not map extensionless URLs to `.php`, and it sent every unknown path to the
  root `index.php`.
  - Extensionless URLs (`/view/index` → `view/index.php`) now work on domains, as
    they already did at `localhost:8080/<folder>/`.
  - Unknown paths now return 404, as on Apache. The exception is projects served
    from `public/` (Laravel, Symfony), whose convention is to send unknown paths to
    `public/index.php`.
  - `.htaccess` front controllers (`RewriteRule . index.php`) now apply on each
    project's domain too, so WordPress permalinks and similar routers keep working.
- **Start page missed project folders.** The project list at `http://localhost:8080/`
  was written only when the web server started. A folder added or made reachable
  later (after an update, or a link to another drive) stayed missing until CHAMP
  restarted. The list now updates within a few seconds while CHAMP is open, and the
  browser no longer shows an old copy.

### Added

- **Project domains switch** in Settings → General (and `update_settings` for
  agents). It is on by default. When off, CHAMP stops serving
  `http://<folder>.localhost` and projects open only at `http://localhost:8080/<folder>/`.
  The start page, agent tools, and project configuration lines then use that address.

## [2.1.0] - 2026-11-23

Add-on services, support for any PHP framework, and an AI agent connector that can
drive the whole app.

### Added

- **Add-on services** (`Ctrl/Cmd + E`), optional and off by default. Each one is a
  pinned download, checked against its SHA-256 before install, listens on 127.0.0.1
  only, and starts and stops with the stack:
  - **Redis**: cache, queues, and sessions. Downloaded on Windows; on macOS/Linux
    CHAMP uses a system install (`brew install redis`, `apt install redis-server`).
  - **Mailpit**: catches every email your app sends, so nothing is really delivered.
    PHP's `mail()` is routed to it automatically. The web inbox shows a message
    count (`Ctrl/Cmd + M`).
  - **Meilisearch**: fast, typo-tolerant search, with a search preview in the browser.
  - **Centrifugo**: realtime messaging over WebSocket, with an admin UI.
  - **RustFS**: S3-compatible storage for file uploads, with a web console. There is
    no Intel Mac build.
- **Your own services**: register any program (for example Valkey or another Redis
  version) with a port and arguments. CHAMP starts and stops it with the stack and
  waits for its port, but never downloads or verifies it, so it is labeled
  user-managed.
- **Project background tasks**: long-running PHP commands such as
  `artisan queue:work` or `bin/console messenger:consume`. They run with CHAMP's PHP
  in the project folder, can start with the stack, and always stop with it.
- **Project domains**: every project folder is also served at
  `http://<folder>.localhost:8080/`, from `public/` when it has one. This needs no
  hosts file, no administrator rights, and no restart for new folders.
- **Support for any PHP framework**: CHAMP detects the framework and the required
  PHP version from `composer.json`, and gives ready-to-paste configuration for
  Laravel, Symfony, WordPress, CodeIgniter 4, CakePHP, a generic DSN form (Slim, Yii,
  Laminas, plain PHP), or the `CHAMP_*` variables every PHP request already receives.
- **Xdebug** on/off in Settings → PHP, in trigger mode so pages stay fast. You add
  the Xdebug file that matches your PHP. Windows only: CHAMP's static PHP on
  macOS/Linux cannot load extensions.
- **AI agent connector**: agents can now do everything the Settings window does.
  - New read tools: `get_project`, `get_env_profiles`, `list_tables`,
    `describe_table`, `get_addons`, `read_addon_log`, `list_mail`, `read_mail` (with
    the links inside the email), `get_php_info`, `list_workers`, `get_settings`,
    `check_ports`, `list_php_versions`, `get_system_info`.
  - New write tools: `start_addon`, `stop_addon`, `set_addon_enabled`,
    `set_addon_port`, `install_addon`, `switch_php_version`, `install_php_version`,
    `set_xdebug`, `switch_database_engine`, `switch_database_tool`,
    `update_settings`, `start_worker`, `stop_worker`.
  - MCP resources (`champ://status`, `champ://logs/{service}`,
    `champ://projects/{name}`, …) and prompts: connect a project, diagnose a
    problem, test an email flow.
  - Supports MCP protocol version `2025-11-25`.

### Changed

- The Add-on services window has three tabs: Services (a grid of cards),
  Project configuration, and Background tasks. It remembers the last tab and no
  longer needs long scrolling.
- Settings is wider and has a category menu: General, Ports, PHP, Database, Add-on
  services, and AI and Log Doctor. One category shows at a time, the last one is
  remembered, and **Open Settings** in Log Doctor goes straight to Ports.
- `get_environment` and `list_projects` now report project domains and frameworks.
- The in-app guide (F1), README, and AGENTS.md cover every new feature in Thai and
  English.

### Fixed

- macOS builds: a missing import in the terminal launcher stopped CHAMP 2.0.0 from
  compiling on macOS, so 2.0.0 shipped no macOS installers. 2.1.0 builds again for
  Apple Silicon and Intel.
- Release builds: the Linux release build no longer reuses a build cache made on a
  newer Ubuntu, which failed to link (`__isoc23_sscanf`).

### Security

- Agents can start and stop custom add-ons and background tasks, but only you can
  create or edit them. The ngrok authtoken and the connector's own settings also stay
  with you.
- Schema tools run fixed catalog queries with validated names. No agent tool deletes
  data or runs arbitrary SQL or shell commands.
- A background task's first argument must be a script inside the project; no shell
  is involved.

## [2.0.0] - 2026-11-07

A redesigned CHAMP with offline diagnosis, an AI agent connector, and signed
self-updates.

### Added

- **Log Doctor**: explains why a service failed, using 28 known failure patterns
  (busy ports, missing VC++ runtime, corrupted data, locks, permissions, …). It gives
  fix steps, the matching log line, and one-click actions. An offline AI model
  (potion-base-8M, about 30 MB) downloads on first start and recognises reworded
  errors; you can remove it.
- **AI agent connector (MCP)**: a local server for Claude Code, Codex, Cursor,
  VS Code, and Claude Desktop, with tools for status, environment, logs, Log Doctor,
  databases, HTTPS Preview, and service control. It accepts connections from
  127.0.0.1 only, requires a token, refuses browser requests, and has an optional
  read-only mode.
- **Signed self-updates** from GitHub Releases, with a daily check.
- **HTTPS Preview**: a public HTTPS link to your local site through ngrok.
- **Independent database choices**: MySQL or PostgreSQL, and phpMyAdmin or Adminer,
  in any combination.
- **Bilingual in-app guide** (Thai and English, F1) and keyboard shortcuts for every
  common task.
- Parallel downloads with combined progress in the setup wizard.

### Changed

- New interface: request path view, service cards, settings drawer, and icons.
- PHP always installs the newest patch from the official php.net and
  windows.php.net feeds; Windows downloads are checked against SHA-256.
- Databases shut down gracefully instead of being killed. PHP updates and database
  setup are staged, so a failure leaves the working install in place.
- PHP on Windows stays up past 500 requests.
- Package choices apply at once, and your configured ports are kept when CHAMP has
  to use a fallback port.

### Removed

- The optional Node.js, Python, Go, and Ruby runtimes and project templates.

### Security

- Caddy listens on 127.0.0.1 only. Database tools refuse non-local hosts and
  forwarded (tunnel) requests, and dotfiles are never served.
- `.htaccess` deny rules also stop PHP from running.
- Cached downloads are verified, and the download cache moved out of shared temp.
- CHAMP no longer trusts runtime config or portable markers placed beside the
  executable.
- Folder commands are scoped to CHAMP's data folder, with least-privilege
  capabilities and a stricter CSP.

### Fixed

- Language and sound settings no longer reset when you save Settings.
- Database tool installs are now verified.
- Fixed shortcuts that did nothing, and shortcuts no longer fire while you type.
- The stack stays up when an update fails.
- Log Doctor no longer raises false alarms on warnings and bare exit lines.

### Known issues

- 2.0.0 has no macOS installers (the macOS build failed). Fixed in 2.1.0.

[2.1.2]: https://github.com/thirawat27/CHAMP/compare/v2.1.1...v2.1.2
[2.1.1]: https://github.com/thirawat27/CHAMP/compare/v2.1.0...v2.1.1
[2.1.0]: https://github.com/thirawat27/CHAMP/compare/v2.0.0...v2.1.0
[2.0.0]: https://github.com/thirawat27/CHAMP/compare/v1.3.0...v2.0.0
