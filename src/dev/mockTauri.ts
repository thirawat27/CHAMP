/**
 * Development-only IPC mock so the UI can be opened in a regular browser
 * (`pnpm dev`, http://localhost:1420) for layout work. Loaded only when
 * `import.meta.env.DEV` is true and the page is not running inside Tauri, so
 * it never ships in a production build.
 */

import { mockIPC } from "@tauri-apps/api/mocks";

const services = {
  caddy: { service_type: "caddy", state: "running", port: 8080 },
  "php-fpm": { service_type: "php-fpm", state: "running", port: 9000 },
  mysql: {
    service_type: "mysql",
    state: "error",
    port: 3306,
    error_message: "Can't start server: Bind on TCP/IP port: Address already in use",
  },
  postgresql: { service_type: "postgresql", state: "stopped", port: 5432 },
};

const backupsFolder = "C:\\Users\\dev\\AppData\\Local\\CHAMP\\backups";
const backups = {
  folder: backupsFolder,
  engine: "mysql",
  running: true,
  databases: ["blog", "shop"],
  last_auto_ms: Date.now() - 3 * 3_600_000,
  settings: { auto: true, interval_hours: 24, keep: 7 },
  entries: [
    {
      file: "mysql_shop_20261202-091500.sql",
      path: `${backupsFolder}\\mysql_shop_20261202-091500.sql`,
      engine: "mysql",
      database: "shop",
      size: 2_480_000,
      modified_ms: Date.now() - 3_600_000,
      auto: false,
    },
    {
      file: "mysql_blog_20261202-060000.sql",
      path: `${backupsFolder}\\auto\\mysql_blog_20261202-060000.sql`,
      engine: "mysql",
      database: "blog",
      size: 512_000,
      modified_ms: Date.now() - 3 * 3_600_000,
      auto: true,
    },
  ],
};

const paths = {
  base_dir: "C:\\Users\\dev\\AppData\\Local\\CHAMP",
  portable: false,
  portable_package: false,
  runtime_dir: "C:\\Users\\dev\\AppData\\Local\\CHAMP\\runtime",
  config_dir: "C:\\Users\\dev\\AppData\\Local\\CHAMP\\config",
  mysql_data_dir: "C:\\Users\\dev\\AppData\\Local\\CHAMP\\mysql\\data",
  postgresql_data_dir: "C:\\Users\\dev\\AppData\\Local\\CHAMP\\postgresql\\data",
  logs_dir: "C:\\Users\\dev\\AppData\\Local\\CHAMP\\logs",
  projects_dir: "C:\\Users\\dev\\AppData\\Local\\CHAMP\\projects",
};

const addon = (kind: string, name: string, port: number, extra: Record<string, unknown>) => ({
  kind,
  name,
  category: "cache",
  custom: false,
  ports: [{ role: "main", label: name, port }],
  definition: null,
  version: "1.0.0",
  installed_version: null,
  installed: false,
  source: null,
  downloadable: true,
  install_hint: null,
  update_available: false,
  installing: false,
  enabled: false,
  state: "stopped",
  port,
  web_port: null,
  web_url: null,
  error: null,
  log_path: null,
  ...extra,
});

const addons = [
  addon("redis", "Redis", 6379, {
    version: "8.10.3",
    installed_version: "8.10.3",
    installed: true,
    source: "champ",
    enabled: true,
    state: "running",
  }),
  addon("mailpit", "Mailpit", 1025, {
    version: "1.34.0",
    installed_version: "1.34.0",
    installed: true,
    source: "champ",
    enabled: true,
    state: "running",
    web_port: 8025,
    web_url: "http://127.0.0.1:8025/",
  }),
  addon("meilisearch", "Meilisearch", 7700, { version: "1.56.1", category: "search" }),
  addon("centrifugo", "Centrifugo", 8000, { version: "6.10.3", category: "realtime" }),
  addon("rustfs", "RustFS (S3)", 9100, {
    version: "1.0.4",
    category: "storage",
    ports: [
      { role: "main", label: "RustFS S3 API", port: 9100 },
      { role: "console", label: "RustFS console", port: 9101 },
    ],
  }),
  addon("valkey", "Valkey", 6380, {
    version: "",
    category: "custom",
    custom: true,
    installed: true,
    source: "custom",
    downloadable: false,
    definition: {
      id: "valkey",
      name: "Valkey",
      command: "C:\\tools\\valkey\\valkey-server.exe",
      args: ["--port", "{port}", "--bind", "127.0.0.1"],
      port: 6380,
      web: false,
      enabled: false,
    },
  }),
];

const projects = [
  {
    name: "shop",
    path: "C:\\Users\\dev\\AppData\\Local\\CHAMP\\projects\\shop",
    framework: "laravel",
    framework_name: "Laravel",
    web_root: "public",
    php_requirement: "^8.2",
    has_composer: true,
    has_vendor: true,
    has_env: true,
    has_env_example: true,
    url: "http://shop.localhost/",
  },
  {
    name: "blog",
    path: "C:\\Users\\dev\\AppData\\Local\\CHAMP\\projects\\blog",
    framework: "wordpress",
    framework_name: "WordPress",
    web_root: "",
    php_requirement: null,
    has_composer: false,
    has_vendor: false,
    has_env: false,
    has_env_example: false,
    url: "http://blog.localhost/",
  },
];

const envProfiles = {
  project: null,
  framework: null,
  recommended: "champ",
  profiles: [
    {
      id: "laravel",
      label: "Laravel",
      target: ".env",
      format: "dotenv",
      content:
        "APP_URL=http://localhost:8080\nDB_CONNECTION=mysql\nDB_HOST=127.0.0.1\nDB_PORT=3306\nDB_DATABASE=app\nDB_USERNAME=root\nDB_PASSWORD=\nMAIL_MAILER=smtp\nMAIL_HOST=127.0.0.1\nMAIL_PORT=1025",
      notes: [],
    },
    {
      id: "symfony",
      label: "Symfony",
      target: ".env.local",
      format: "dotenv",
      content:
        'DEFAULT_URI=http://localhost:8080/\nDATABASE_URL="mysql://root:@127.0.0.1:3306/app?charset=utf8mb4"\nMAILER_DSN=smtp://127.0.0.1:1025',
      notes: [],
    },
    {
      id: "champ",
      label: "CHAMP variables (getenv)",
      target: "any PHP file",
      format: "php",
      content: "<?php\n// CHAMP sets these for every PHP request; no .env file is needed.",
      notes: [],
    },
  ],
};

const phpExtensionsDir =
  "C:\\Users\\dev\\AppData\\Local\\CHAMP\\runtime\\php_versions\\php-8.5\\ext";
const phpExtensions = {
  php: "php-8.5",
  ext_dir: phpExtensionsDir,
  extensions: ["curl", "exif", "fileinfo", "gd", "gmp", "intl", "mbstring", "sodium", "zip"].map(
    (name) => ({
      name,
      file: `${phpExtensionsDir}\\php_${name}.dll`,
      enabled: !["gmp", "sodium"].includes(name),
      default_enabled: !["gmp", "sodium"].includes(name),
    })
  ),
  php_ini: "C:\\Users\\dev\\AppData\\Local\\CHAMP\\config\\php.ini",
  user_ini: "C:\\Users\\dev\\AppData\\Local\\CHAMP\\config\\php-user.ini",
  cli_ini: "C:\\Users\\dev\\AppData\\Local\\CHAMP\\runtime\\php_versions\\php-8.5\\php.ini",
};

const workers = [
  {
    id: "queue",
    project: "shop",
    name: "shop queue",
    args: ["artisan", "queue:work"],
    enabled: true,
    state: "running",
    error: null,
    command_line: "php artisan queue:work",
    log_path: null,
  },
];

// `?setup` in the URL: a new machine, to look at the first-run wizard.
const firstRun = new URLSearchParams(window.location.search).has("setup");

const catalogPackage = (id: string, version: string, display_name: string, lts = false) => ({
  id,
  version,
  display_name,
  windowsX64: "https://example.test/package.zip",
  url: "https://example.test/package.zip",
  eol: false,
  lts,
  recommended: true,
});
const catalog = firstRun
  ? {
      php: [catalogPackage("php-8.4", "8.4.14", "PHP 8.4")],
      mysql: [catalogPackage("mysql-8.4", "8.4.7", "MySQL 8.4", true)],
      postgresql: [catalogPackage("postgresql-17", "17.7", "PostgreSQL 17")],
      phpmyadmin: [catalogPackage("phpmyadmin-5.2", "5.2.3", "phpMyAdmin 5.2")],
    }
  : { php: [], mysql: [], postgresql: [], phpmyadmin: [] };

const responses: Record<string, unknown> = {
  check_runtime_installed: !firstRun,
  check_existing_components: {},
  check_system_dependencies: { all_satisfied: true, dependencies: [], platform_notes: "" },
  get_language_settings: { language: "th", sound_enabled: false },
  get_all_statuses: services,
  get_https_tunnel_status: {
    running: false,
    url: null,
    ready: false,
    local_url: "http://127.0.0.1:8080",
    error: null,
    log_path: null,
    pid: null,
    authtoken_configured: true,
  },
  get_app_paths: paths,
  get_installed_versions: {
    caddy: "2.10.2",
    php: "8.4.14",
    mysql: "8.4.7",
    phpmyadmin: "5.2.3",
    ngrok: "3.39.13",
  },
  get_settings: {
    web_port: 8080,
    php_port: 9000,
    mysql_port: 3306,
    postgresql_port: 5432,
    auto_start_services: false,
    auto_check_updates: true,
    package_selection: {
      php: "php-8.4",
      mysql: "mysql-8.4",
      postgresql: "postgresql-17",
      phpmyadmin: "phpmyadmin-5.2",
    },
  },
  get_system_metrics: {
    cpu_usage: 7.4,
    memory_used_bytes: 9.2 * 1024 ** 3,
    memory_total_bytes: 16 * 1024 ** 3,
    network_rx_bps: 18_400,
    network_tx_bps: 4_100,
  },
  get_log_doctor_status: {
    installed: false,
    downloading: false,
    model_name: "potion-base-8M",
    parameters: "7.6M",
    download_bytes: 30_920_426,
  },
  get_agent_connector_status: {
    enabled: true,
    running: true,
    read_only: false,
    port: 47823,
    url: "http://127.0.0.1:47823/mcp",
    token: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
    error: null,
  },
  test_agent_connector: {
    ok: true,
    tools: ["get_status", "get_environment", "list_projects", "list_databases"],
    message: "4 tools available",
  },
  get_available_packages_cmd: catalog,
  refresh_php_catalog: null,
  get_installed_php_versions: [
    {
      id: "php-8.5",
      version: "8.5.7",
      display_name: "PHP 8.5",
      installed: true,
      active: true,
      eol: false,
      lts: false,
      recommended: true,
      path: null,
      latest_version: "8.5.12",
      update_available: true,
    },
  ],
  get_runtime_platform: "windowsX64",
  refresh_runtime_catalog: catalog,
  get_selected_package_ids: {
    php: "php-8.4",
    mysql: "mysql-8.4",
    postgresql: "postgresql-17",
    phpmyadmin: "phpmyadmin-5.2",
  },
  // Stack and service commands answer with the status map, like the backend.
  start_all_services: services,
  restart_all_services: services,
  stop_all_services: services,
  start_service: services,
  restart_service: services,
  stop_service: services,
  switch_database_engine: null,
  switch_database_tool: null,
  get_addons_status: addons,
  install_addon: addons,
  start_addon: addons,
  stop_addon: addons,
  configure_addon: addons,
  save_custom_addon: addons,
  remove_custom_addon: addons,
  get_mailpit_message_count: 4,
  // `?many` in the URL: 40 projects, to check that long lists stay contained.
  get_project_info: new URLSearchParams(window.location.search).has("many")
    ? Array.from({ length: 40 }, (_, index) => ({
        ...projects[index % 2],
        name: `${index % 3 === 0 ? "very-long-client-project-name" : "site"}-${index + 1}`,
        url: `http://site-${index + 1}.localhost/`,
      }))
    : projects,
  get_env_profiles: envProfiles,
  get_workers: workers,
  save_worker: workers,
  remove_worker: workers,
  start_worker: workers,
  stop_worker: workers,
  get_xdebug_status: {
    enabled: false,
    available: false,
    extension_path: null,
    ext_dir: "C:\\Users\\dev\\AppData\\Local\\CHAMP\\runtime\\php\\ext",
    client_port: 9003,
    hint: "Download the Xdebug DLL that matches this PHP from https://xdebug.org/download and put it in the ext folder.",
  },
  get_php_extensions: phpExtensions,
  set_php_extension: phpExtensions,
  get_quick_app_templates: [
    { id: "blank", name: "Blank", package: null, needs_composer: false },
    { id: "laravel", name: "Laravel", package: "laravel/laravel", needs_composer: true },
    { id: "symfony", name: "Symfony", package: "symfony/skeleton", needs_composer: true },
    { id: "wordpress", name: "WordPress", package: null, needs_composer: false },
    { id: "composer", name: "Composer package", package: null, needs_composer: true },
  ],
  create_quick_app: {
    project: "my-shop",
    path: "C:\\Users\\dev\\AppData\\Local\\CHAMP\\projects\\my-shop",
    url: "http://my-shop.localhost/",
    database: "my_shop",
    notes: [
      ".env points at the new database: run `php artisan migrate` in CHAMP's terminal (Ctrl+T).",
    ],
  },
  get_backups: backups,
  backup_database: backups.entries.slice(0, 1),
  restore_backup: { database: "shop", safety_backup: null },
  delete_backup: null,
  set_backup_settings: backups.settings,
};

export function installMockTauri() {
  mockIPC((command) => {
    if (command in responses) return responses[command];
    if (command === "diagnose_service") {
      return {
        service: "mysql",
        ai_used: false,
        matches: [
          {
            id: "port-in-use",
            title: { en: "Port is already in use", th: "พอร์ตถูกโปรแกรมอื่นใช้อยู่" },
            cause: {
              en: "Another program is already listening on this service's port.",
              th: "มีโปรแกรมอื่นใช้พอร์ตของบริการนี้อยู่แล้ว",
            },
            steps: {
              en: [
                "Open Settings and change the port.",
                "Or stop the other program with `netstat -ano`.",
              ],
              th: ["เปิด Settings แล้วเปลี่ยนพอร์ต", "หรือปิดโปรแกรมที่ใช้พอร์ตด้วย `netstat -ano`"],
            },
            confidence: 0.93,
            evidence: "Can't start server: Bind on TCP/IP port: Address already in use",
            method: "signature",
            action: "open_settings",
            url: null,
          },
        ],
        excerpt: ["Can't start server: Bind on TCP/IP port: Address already in use"],
        log_files: [],
      };
    }
    return null;
  });
}
