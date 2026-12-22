# AGENTS.md

Guidance for coding agents working in this repository.

## Project Overview

CHAMP is a Tauri desktop application for local web development. It manages a self-contained runtime stack without requiring administrator privileges.

Core stack:

- Caddy web server on port `8080`
- PHP-FPM on port `9000`
- MySQL on port `3306` (used with phpMyAdmin at `/phpmyadmin`)
- PostgreSQL on port `5432` (used with Adminer at `/adminer`)
- ngrok based HTTPS Preview (`ngrok` agent, authtoken saved in `config/ngrok-authtoken`)

Built-in features:

- Log Doctor: offline diagnosis of service failures (knowledge base + Model2Vec model downloaded in the background on first start; removing it opts out)
- AI agent connector: local MCP server for coding agents (off by default)
- Self-updater: signed updates from GitHub Releases via `tauri-plugin-updater`
- One copy at a time: `tauri-plugin-single-instance` must stay the first plugin, so a second copy exits before `setup` can stop the first one's services. The lock is per app identifier, so installed, portable, and `pnpm tauri dev` copies exclude each other whatever their data folder
- In-app bilingual guide (F1)
- Add-on services (optional, off by default): Redis, Mailpit, Meilisearch, Centrifugo (realtime), RustFS (S3 storage), plus user-registered custom add-ons. Managed in their own window (`Ctrl+E`), which also holds framework env profiles and project background tasks; a compact rail card appears only while one is in use
- Framework support beyond Laravel: project detection (`projects.rs`), env profiles for Laravel, Symfony, WordPress, CodeIgniter, CakePHP, generic DSN, and `CHAMP_*` getenv (`envprofile.rs`), Xdebug toggle (`xdebug.rs`)

- Quick app (`quickapp.rs`, New project tab): a project folder from a PHP-only template (Blank, a fixed Composer skeleton, a validated `vendor/package`, or WordPress), with an optional database written into Laravel `.env` / `wp-config.php`. Composer lives in `runtime/composer/` (SHA-256 checked, `composer` shims on the terminal `PATH`); WordPress zips are checked against WordPress.org's SHA-1. Nothing runs a shell or a user-typed command line.
- Database backups (`dbbackup.rs`, Database backups tab): `mysqldump` / `pg_dump` into `backups/` (manual, never pruned) and `backups/auto/` (schedule in `settings.database_backup`, pruned to `keep` per database); restore backs up an existing target first and is UI-only (PostgreSQL restores run in one transaction); errors of the last automatic run are kept below the stamp in `auto/.last-run` and shown in the tab

Optional Node.js / Python / Go / Ruby runtimes and their project templates were removed in 1.4.0. Do not reintroduce them; Quick app stays PHP-only.

All writable data is stored under the CHAMP user data directory or a configured portable directory.

## Development Commands

### Frontend

```bash
pnpm install
pnpm dev          # in a plain browser, src/dev/mockTauri.ts fakes the backend
pnpm build        # tsc (TypeScript 7) + vite build
pnpm test:run
pnpm lint         # oxlint (config: .oxlintrc.json)
pnpm format
```

### Tauri

```bash
pnpm tauri dev
pnpm tauri build   # needs TAURI_SIGNING_PRIVATE_KEY; without it add --config src-tauri/tauri.ci.conf.json
```

### Rust Backend

```bash
cd src-tauri
cargo fmt
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
```

## Architecture

### Frontend

- Entry point: `src/main.tsx` (font imports, dev-only IPC mock)
- Main app: `src/App.tsx`
- Dashboard: `src/components/Dashboard.tsx` + `src/components/dashboard/*` (request path, HTTPS Preview, add-ons card, side rail, update banner)
- Add-on services window: `src/components/AddonsModal.tsx` (tabs: services card grid, project configuration, background tasks; remembers the last tab) + `src/components/addons/*`, `src/hooks/useAddons.ts`, `src/types/addons.ts`; logic in `src/hooks/useDashboardShortcuts.ts`, `useDatabaseSwitch.ts`, `usePhpUpdate.ts`, `useStatusPolling.ts`
- Service cards: `src/components/ServiceCard.tsx`
- First-run setup: `src/components/FirstRunWizard.tsx` + `src/components/wizard/*`, `src/components/PackageSelector.tsx`, `src/hooks/useRuntimeInstall.ts`
- Settings drawer: `src/components/SettingsPanel.tsx` (category menu: general, ports, PHP, PHP extensions, database, add-ons, AI; one category at a time, remembered; `initialSection` opens one, e.g. Ports from Log Doctor) + `src/components/settings/*`
- Log Doctor: `src/components/LogDoctorModal.tsx`, `src/hooks/useLogDoctorModel.ts`
- Guide: `src/components/GuideModal.tsx`, content in `src/manual/content.ts`
- Stores: `src/stores/updateStore.ts`, `src/stores/preferencesStore.ts` (language and sound)
- Shortcuts table: `src/utils/shortcuts.ts`; modal Esc stack: `src/hooks/useEscape.ts`
- Translations: `src/i18n/translations.ts`
- Shared types: `src/types/services.ts`, `src/types/dashboard.ts`; shared timings: `src/constants.ts`
- Styles: `src/App.css` imports `src/styles/*.css` in cascade order (plain CSS design system; tokens on `:root`, dark mode via `prefers-color-scheme`)

Frontend communicates with Rust using Tauri `invoke()` from `@tauri-apps/api/core`. Use `listenIfTauri` from `src/utils/tauri.ts` for events.

### Backend

```text
src-tauri/src/
  lib.rs              Tauri builder, plugins, tray, invoke handler
  constants.rs        shared timeouts and limits
  fs_util.rs          atomic and owner-only file writes (Unix mode 600, Windows protected owner+SYSTEM ACL), replace_dir
  download.rs         one verified single-file download (add-ons, Log Doctor model, ngrok): .part, size, SHA-256
  logs.rs             log tail reading, line append
  metrics.rs          status bar system metrics
  commands/           IPC handlers: services, settings, runtime, php, database, folders
  tunnel/             HTTPS Preview: mod.rs (ngrok process), install.rs (find/download ngrok:
                      the newest release, its URL and SHA-256 read from ngrok's archive page at
                      install time; nothing pinned)
  upstream.rs         newest stable GitHub release asset with its SHA-256 digest (add-ons, Caddy)
  addons/             mod.rs (generic status/IPC/env), spec.rs (one table: ports, launch args,
                      stop method per built-in), catalog.rs (pinned URLs + SHA-256), install.rs,
                      runtime.rs (id-keyed processes, no add-on knowledge), custom.rs (user add-ons),
                      workers.rs (project PHP background tasks on the same runtime)
  envprofile.rs       framework env profiles (single source for UI and agents)
  projects.rs         <folder>.localhost domains, framework detection, Composer PHP constraints
  xdebug.rs           Xdebug detection and php.ini lines
  php_settings.rs     PHP extension switches (per PHP version) and config/php-user.ini
  doctor/             Log Doctor: knowledge, rank, download, model (doctor-knowledge.json)
  agent/              MCP server (hyper, 127.0.0.1, bearer token): http, token, tools, handlers, database
  process/
    mod.rs            ServiceType, ServiceState, ServiceInfo
    runner.rs         run_with_manager (process work runs on the blocking pool)
    command.rs        hide_console, own_process_group, kill_tree
    terminal.rs       spawn_terminal
    job.rs            Windows job object
    manager/          ProcessManager: caddy, php, mysql, postgresql, database (shared), logs,
                      platform, ports, caddyfile, htaccess, php_config, db_tool, welcome
  config/             settings (write through AppSettings::update) and port helpers
  runtime/
    downloader/       component, fetch, verify, extract, install
    packages/         mod.rs (catalog types, loading), catalog.rs (upstream refresh)
    php_catalog.rs    PHP feeds
    locator.rs        data folders, binary detection
    layout.rs         runtime folder layout, markers
    platform.rs       Platform enum
    deps.rs           system dependency check
```

## Important IPC Commands

- Services: `start_service`, `stop_service`, `restart_service`
- Stack: `start_all_services`, `stop_all_services`, `restart_all_services`
- Status: `get_all_statuses`, `get_system_metrics`
- Settings: `get_settings`, `save_settings`, `validate_settings`, `check_ports`
- Runtime: `get_available_packages_cmd`, `refresh_runtime_catalog`, `refresh_php_catalog`, `download_runtime_with_packages`, `download_runtime_with_skip`, `switch_database_engine`, `switch_database_tool`
- PHP: `get_installed_php_versions`, `switch_php_version`, `download_php_version` (installs/updates to the newest patch, does not switch)
- Folders/terminal: `open_folder`, `open_project_terminal` (restricted to the CHAMP data folder)
- HTTPS Preview: `start_https_tunnel`, `stop_https_tunnel`, `get_https_tunnel_status`
- Add-ons: `get_addons_status`, `install_addon`, `start_addon`, `stop_addon`, `configure_addon` (enable/ports; restarts PHP when the mail route or env changes), `save_custom_addon`, `remove_custom_addon`, `get_mailpit_message_count`
- Projects and frameworks: `get_project_info`, `get_env_profiles`
- Background tasks: `get_workers`, `save_worker`, `remove_worker`, `start_worker`, `stop_worker`
- Quick app: `get_quick_app_templates`, `create_quick_app` (emits `quick-app-progress`)
- Backups: `get_backups`, `backup_database`, `restore_backup`, `delete_backup`, `set_backup_settings` (dedicated command; `save_settings` keeps `database_backup`)
- Xdebug: `get_xdebug_status`, `set_xdebug`
- PHP extensions: `get_php_extensions`, `set_php_extension` (saved at once, PHP restarts)
- Log Doctor: `diagnose_service`, `get_log_doctor_status`, `download_log_doctor_model`, `remove_log_doctor_model`
- Updates: `prepare_for_update` (the update itself uses the updater plugin from the frontend)
- Agent connector: `get_agent_connector_status`, `configure_agent_connector`, `regenerate_agent_token`, `test_agent_connector` (self-test over HTTP like a real client)

## Agent Connector (MCP) Tools

Defined in `src-tauri/src/agent/tools.rs` and `agent/handlers.rs` (database helpers in `agent/database.rs`, add-on/mail/project/PHP/worker tools in `agent/extended.rs`, resources and prompts in `agent/resources.rs`); client setup snippets in `src/utils/agentSnippets.ts`. Protocol versions up to `2025-11-25`; capabilities: tools, resources (`champ://...`), prompts. JSON responses only, so nothing is announced as `listChanged`.

- Read: `get_status`, `get_environment`, `list_projects`, `get_project`, `get_env_profiles`, `read_logs`, `diagnose_service`, `list_databases`, `list_backups`, `list_tables`, `describe_table`, `get_https_preview`, `get_addons`, `read_addon_log`, `list_mail`, `read_mail`, `get_php_info`, `list_php_extensions`, `list_workers`, `get_settings`, `check_ports`, `list_php_versions`, `get_system_info`
- Write (listed in `WRITE_TOOLS`, hidden and refused in read-only mode): `start_stack`, `stop_stack`, `restart_stack`, `start_service`, `stop_service`, `restart_service`, `create_database`, `backup_database`, `start_https_preview`, `stop_https_preview`, `start_addon`, `stop_addon`, `set_addon_enabled`, `switch_php_version`, `set_xdebug`, `start_worker`, `stop_worker`, `update_settings`, `install_php_version`, `switch_database_engine`, `switch_database_tool`, `install_addon`, `set_addon_port`, `set_php_extension`, `set_php_ini` (control tools in `agent/control.rs`; agents can do everything the Settings window does except define custom add-ons, background tasks, the ngrok authtoken, or connector settings)
- Write tools emit `agent-activity` so the dashboard shows a notification. Never add a tool that drops data or runs arbitrary SQL/shell commands. Schema tools run fixed catalog queries with validated identifiers. Agents may start/stop custom add-ons and workers but never create or edit them.

## Runtime Catalog

Runtime metadata lives in `src-tauri/runtime-config.json` (embedded last-resort fallback) and `config/runtime-config.json` in the data folder (written by every refresh). The catalog covers Caddy, PHP, MySQL, PostgreSQL, phpMyAdmin, and Adminer. No version is pinned in code: every install path (`install_downloader` in `commands/runtime.rs`: first-run install, engine/tool switch, PHP install/update) first refreshes the components it will download (`refresh_for_install` in `runtime/packages/catalog.rs`), so installs get the newest upstream release. A failed lookup keeps that component's last known entry and is logged; it never fails an install. A successful refresh is reused for 5 minutes (GitHub's unauthenticated limit is 60 requests/hour, shared with the add-on lookups in `upstream.rs`).

Sources: Caddy and Adminer from GitHub releases with the asset SHA-256 digest (Adminer falls back to adminer.org, unverified). PHP from the official feeds (`php.net/releases/states.php`, `windows.php.net/.../releases.json` with SHA-256, the static-php-cli listing); never guess PHP URLs, Windows builds can carry rebuild suffixes such as `8.5.12-1`. MySQL from the `mysql/mysql-server` release tags plus endoflife.date for LTS status (dev.mysql.com refuses automated clients), each version confirmed with a HEAD request on cdn.mysql.com. PostgreSQL from postgresql.org `versions.json`, confirmed on EDB (Windows/macOS) and Percona (Linux). phpMyAdmin from `version.json` plus its `<zip>.sha256`. MySQL publishes no SHA-256, nor do PostgreSQL on macOS/Linux or static PHP builds; those install on TLS alone. Offered lines: only the supported MySQL LTS lines (from endoflife.date `isLts`; innovation lines are never offered, and without that answer the lines the catalog already marks LTS are kept); the 3 newest supported PostgreSQL majors; every supported PHP branch. A saved selection's line is never removed. Defaults for new installs: the newest MySQL LTS line; for PHP, PostgreSQL, and Caddy (which publish no LTS) the newest line that has had a patch release (`is_first_release`: PHP 8.5.13 over a brand-new 8.6.0, PostgreSQL 18.7 over 19.0, Caddy skips x.y.0). ngrok and the add-ons follow the same rule (latest release, checksum required); see `tunnel/` under Architecture and Add-on Services below.

Release builds (`.github/workflows/release.yml`): Windows x64, macOS Apple Silicon/Intel, and Linux x64 (Ubuntu 22.04 runner for an older glibc). No Windows ARM64 or Linux ARM64 builds: third-party software CHAMP connects to does not support ARM there. The release job keeps its own Rust cache (`prefix-key: v1-rust-release`); sharing the ubuntu-latest cache from push.yml breaks linking. Release notes come from the version section of `CHANGELOG.md`. After all platforms upload, the `tidy` job (`.github/scripts/tidy-release.sh`) deletes the `*.sig` assets (signatures are embedded in `latest.json`; the updater never downloads them), renames the macOS `.dmg` files to `CHAMP_<version>_macOS_Apple-Silicon.dmg` / `_macOS_Intel.dmg` (the updater uses `.app.tar.gz` on macOS, so this is safe), and puts a "Which file do I download?" table with macOS install steps above the notes. Every other asset, including MSI, rpm, deb, and `.app.tar.gz`, is an updater target for that install type: do not drop one without a migration plan. The Windows job also uploads `CHAMP_<version>_x64_portable.zip` (`champ.exe` as `CHAMP.exe`, `runtime-config.json`, an empty `champ-portable` marker, a README); it is not an updater target. A copy with a marker beside its executable (`runs_from_portable_package`, `portable_package` in `get_app_paths`) never runs the updater's installer: the update button opens the release page instead.

## App Data Layout

```text
CHAMP/
  addons/        add-on data (redis/, mailpit/mailpit.db, meilisearch/, centrifugo/config.json, rustfs/data/, custom/<id>/)
  backups/       <engine>_<db>_<UTC stamp>.sql dumps; auto/ holds scheduled ones and .last-run
  composer/      COMPOSER_HOME for Quick app
  config/        settings.json, agent-token, runtime-config.json override,
                 php.ini (generated on every PHP start), php-user.ini (the user's, never overwritten)
  logs/
  models/        Log Doctor model (auto-downloaded)
  mysql/data/
  postgresql/data/
  projects/
  runtime/       (add-on binaries in runtime/addons/<name>/)
```

## Add-on Services

- Always the newest release, never pinned: `src-tauri/src/addons/catalog.rs` names no versions, URLs, or checksums. Per platform it holds the GitHub owner/repo, an exact asset-name template (`{version}` = release version), the archive format, and the binary's file name (found after unpacking). Install resolves the newest stable release with that asset through `upstream::github_release_asset` and verifies GitHub's SHA-256 digest; an asset without a digest is never offered. Never install an add-on unverified. The marker records the installed version and binary path. The update check runs once per session in the background for installed add-ons only (GitHub allows 60 anonymous requests an hour); a failed lookup never touches an installed add-on.
- Redis has no official Windows build: CHAMP uses `redis-windows/redis-windows` (msys2). On macOS/Linux it uses a system Redis (`brew`/`apt`) and never kills a system copy.
- Meilisearch ships official single-file binaries for every platform (about 350 MB, `ArchiveFormat::Binary`); only community-edition assets match (never `meilisearch-enterprise-*`), and a release missing a platform's build is skipped for the newest one that has it. It runs with `--env development` (no master key) and serves its search preview on its API port.
- Add-ons bind `127.0.0.1` only and never move to a fallback port; a busy port is an error the user fixes.
- With Mailpit enabled, `php.ini` routes `mail()` to it (`SMTP`/`smtp_port` on Windows, `sendmail_path = mailpit sendmail` elsewhere).
- Add-on failures never fail a stack command; they are reported through the add-on status and the `addon-errors` event.
- To add a built-in: a `spec.rs` entry (ports, web role, stop method, args, optional `prepare`/env), a `catalog.rs` entry (repo, exact asset-name template per platform, format, binary name), an `AddonEndpoints` field, env pairs/profiles, the frontend kind, and bilingual strings. Settings need no new fields: `addons.services.<key>` is a map (flat pre-1.5 keys migrate on load).
- Centrifugo runs from a generated `config.json` (insecure dev mode, 127.0.0.1; client `allowed_origins` limited to `localhost`, `127.0.0.1`, and `*.localhost` on any port, since no token is checked). RustFS runs with local-only keys `rustfsadmin`/`rustfsadmin` and `RUSTFS_CHECK_UPDATE=false`; no Intel Mac build.
- Custom add-ons are user-managed: absolute program path, `{port}`/`{data_dir}` placeholders, never downloaded, verified, or killed as leftovers. Workers run CHAMP's PHP CLI with a script inside the project as the first argument.
- php.ini: `config/php.ini` is regenerated on every PHP start (`php_config::generate_php_ini`): a CHAMP-managed block, then a copy of `config/php-user.ini` last so user values win. Never put user state in the generated file. Extension switches live in `settings.json` -> `php_extensions.<php id>` (only overrides of `php_settings::DEFAULT_EXTENSIONS`); `save_settings` keeps them. Lines a user adds to php.ini are moved to php-user.ini / switches before it is rewritten (`rescue_user_lines`). The same file is written beside the PHP binaries (Windows `php.exe` reads it) and the terminal gets `PHPRC`, so CLI/Composer match PHP-FPM. Keep limits such as `memory_limit` out of `php-fpm.conf`: a `php_value` there beats php-user.ini. `set_php_ini` accepts only `SETTABLE_INI_KEYS` (no paths, preloads, or commands).
- Xdebug is never downloaded; it is enabled only when an Xdebug file sits in the selected PHP's `ext` folder (static macOS/Linux PHP cannot load it).

Portable mode can be controlled with `CHAMP_DATA_DIR`, `CHAMP_PORTABLE_DIR`, `CHAMP_PORTABLE`, or portable marker files.

## UX Conventions

- Keep Dashboard actions practical and compact. Do not add duplicate quick actions when an equivalent primary action already exists.
- Use existing bilingual translation keys. Add Thai and English text together.
- All common workflows must work from keyboard shortcuts or visible buttons.
- Use lucide-react icons.
- Do not expose HTTPS Preview Open/Copy until the generated URL is confirmed ready.
- When a feature changes, update `src/manual/content.ts` (the in-app guide) in both languages.
- Settings fields that have dedicated commands (language, sound, agent connector) are preserved by `save_settings`; follow that pattern for new ones.
- `save_settings` returns `string | null`: the settings are saved either way, and a string is the reason a running service did not come back. Only an error means nothing was saved.

## Keyboard Shortcuts

- `Ctrl/Cmd + S`: start the selected stack.
- `Ctrl/Cmd + R`: restart the web server and PHP; a running database keeps running (`ProcessManager::restart_all`). Settings saves still stop and start everything.
- `Ctrl/Cmd + X`: stop the selected stack.
- `Ctrl/Cmd + W`: open the local website.
- `Ctrl/Cmd + D`: open phpMyAdmin or Adminer.
- `Ctrl/Cmd + O`: open the projects folder.
- `Ctrl/Cmd + L`: open the logs folder.
- `Ctrl/Cmd + T`: open a terminal with CHAMP runtimes on `PATH`.
- `Ctrl/Cmd + ,`: toggle Settings.
- `Ctrl/Cmd + E`: open Add-on services.
- `Ctrl/Cmd + M`: open the Mailpit inbox (when running).
- `F1`: open the guide.
- `?`: show shortcut help.
- `Esc`: dismiss a toast or close the active modal.

## Security

- Capabilities live in `src-tauri/capabilities/default.json`; keep them least-privilege.
- The CSP in `tauri.conf.json` disallows inline scripts in production.
- Caddy binds to `127.0.0.1` only. phpMyAdmin/Adminer answer only local Hosts and refuse forwarded (tunnel) requests; dotfiles are never served.
- Project domains (`src-tauri/src/projects.rs`, `append_project_domains_site` in `caddyfile.rs`): one `http://*.localhost:<port>` site maps the host label to the folder per request through `vars_regexp` (`{re.project.1}`), so new folders need no restart and the regexp is what keeps the name from carrying a path. `public/` is the web root when it has an index. `.htaccess` deny rules (whole-directory "Deny from all", plus per-file `<Files>`/`<FilesMatch>` denies and unconditional `RewriteRule … [F]/[G]`, as case-insensitive `path_regexp` 403s; patterns Caddy cannot read, such as `{n}` counts or look-arounds, are skipped) and front controllers (`$N` captured through `path_regexp`, `[QSA]` appends `{query}`) are re-emitted host-scoped there; projects-root deny patterns are matched on the domain site against `/{host label}{path}` (`vars_regexp`), so they keep their folder meaning; `<Files>` allow exceptions (`Require all granted`) become `not path_regexp` lines; patterns Go's RE2 would refuse never reach the Caddyfile (`caddy_regexp_usable`); one `serves_public` (index.php/index.html in `public/`) decides the web root everywhere; the status poll re-scans `.htaccess` files and `public/` roots every `SITE_RULES_RECHECK_INTERVAL` and restarts Caddy when they changed (`ProcessManager::reload_web_server_if_rules_changed`); extensionless URLs map to `.php` like on the path site. Only a `public/` web root falls back to `index.php` for unknown paths: a blind fallback at the folder root made apps that redirect relatively (`Location: view/index`) loop forever. The site exists only while `project_domains` (Settings → General, default on) is true, and every URL CHAMP reports (welcome page, agent tools, env profiles) follows that switch through `projects::site_url` / `enabled_domain_url`. Links take both ports from `process::manager::web_ports` (the running web port, which can be a fallback, and the domain port, which can be 80); a `localhost/<folder>` URL never uses the domain port. A folder linked (symlink, junction) directly into the projects folder has its `.htaccess` files read too; deeper links are not followed. The welcome page is rewritten on every status poll when the folder list changes (`ProcessManager::refresh_welcome_page`) and served with `Cache-Control: no-store`. Never edit the hosts file or require elevation for this.
- The agent connector must stay localhost-only, token-protected, and reject requests with an `Origin` header.
- The updater public key is in `tauri.conf.json`; the private key is a GitHub secret (`TAURI_SIGNING_PRIVATE_KEY`) and must never be committed.
- The Linux AppImage is GPG-signed only when the `APPIMAGE_GPG_PRIVATE_KEY` secret (armored private key, optional `APPIMAGE_GPG_PASSPHRASE`) exists; release.yml then fails the build if an AppImage carries no signature. Without the secret the AppImage ships unsigned.
- Package managers: `packages.yml` (called by release.yml after `tidy`, or run by hand with a version) publishes to winget (`WINGET_TOKEN`, MSI installer) and Chocolatey (`CHOCOLATEY_API_KEY`, `packaging/chocolatey/`); each job skips without its secret, and winget also skips with a warning until winget-pkgs has the first `thirawat27.CHAMP` version. The Scoop bucket (`thirawat27/scoop-bucket`, portable zip, `persist: data`) and Homebrew tap (`thirawat27/homebrew-tap`, `Casks/champ.rb`) follow releases by themselves, so keep the asset names (`_x64_portable.zip`, `_x64_en-US.msi`, `_macOS_Apple-Silicon.dmg`, `_macOS_Intel.dmg`) stable. Both repositories are shared by all of thirawat27's apps (CHAMP is one entry in each), so changes there must not be CHAMP-specific.

## Testing Expectations

For frontend/UI changes:

```bash
pnpm lint
pnpm build
pnpm test:run
```

For Rust/backend changes:

```bash
cd src-tauri
cargo fmt
cargo test
cargo clippy --all-targets -- -D warnings
```

Live/network tests are `#[ignore]`d (`cargo test -- --ignored`). On Windows, `cargo test` can fail if `src-tauri/target/debug/champ.exe` is still running. Stop only that debug process before retrying; do not reset the working tree.
