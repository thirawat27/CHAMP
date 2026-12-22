import { ServiceState } from "./services";

/** Built-in optional services (see `src-tauri/src/addons/spec.rs`). */
export type BuiltinAddonKind = "redis" | "mailpit" | "meilisearch" | "centrifugo" | "rustfs";

/** A built-in key or a custom add-on's id. */
export type AddonKind = string;

const ADDON_KINDS: readonly BuiltinAddonKind[] = [
  "redis",
  "mailpit",
  "meilisearch",
  "centrifugo",
  "rustfs",
];

export interface AddonPort {
  role: string;
  label: string;
  port: number;
}

/** A service the user runs from their own binary (never downloaded by CHAMP). */
export interface CustomAddon {
  id: string;
  name: string;
  /** Absolute path to the executable. */
  command: string;
  /** `{port}` and `{data_dir}` are replaced at start. */
  args: string[];
  port: number;
  web: boolean;
  enabled: boolean;
}

export interface AddonStatus {
  kind: AddonKind;
  name: string;
  category: string;
  custom: boolean;
  /**
   * Newest upstream release CHAMP found this session: empty until looked up
   * (once per session, only for installed add-ons) and for custom add-ons.
   * Install and update always take the newest release.
   */
  version: string;
  installed_version: string | null;
  installed: boolean;
  source: "champ" | "system" | "custom" | null;
  /** CHAMP can download it here (otherwise see `install_hint`). */
  downloadable: boolean;
  install_hint: string | null;
  update_available: boolean;
  installing: boolean;
  enabled: boolean;
  state: ServiceState;
  port: number;
  web_port: number | null;
  ports?: AddonPort[];
  web_url: string | null;
  error: string | null;
  log_path: string | null;
  definition?: CustomAddon | null;
}

export interface AddonChange {
  enabled?: boolean;
  port?: number;
  web_port?: number;
}

export interface AddonInstallProgress {
  kind: AddonKind;
  percent: number;
}

/** One framework's configuration lines (built by `src-tauri/src/envprofile.rs`). */
export interface EnvProfile {
  id: string;
  label: string;
  target: string;
  format: "dotenv" | "php";
  content: string;
  notes: string[];
}

export interface EnvProfilesReply {
  project: string | null;
  framework: string | null;
  recommended: string;
  profiles: EnvProfile[];
}

export interface ProjectInfo {
  name: string;
  path: string;
  framework: string | null;
  framework_name: string | null;
  web_root: string;
  php_requirement: string | null;
  has_composer: boolean;
  has_vendor: boolean;
  has_env: boolean;
  has_env_example: boolean;
  /** Where the project opens (its `.localhost` domain or the path URL). */
  url?: string | null;
}

/** A long-running PHP command for one project. */
export interface ProjectWorker {
  id: string;
  project: string;
  name: string;
  /** Arguments after `php`; the first is a script inside the project. */
  args: string[];
  enabled: boolean;
}

export interface WorkerStatus extends ProjectWorker {
  state: ServiceState;
  error: string | null;
  command_line: string;
  log_path: string | null;
}

export interface XdebugStatus {
  enabled: boolean;
  available: boolean;
  extension_path: string | null;
  ext_dir: string | null;
  client_port: number;
  hint: string | null;
}

/** Built-ins in catalog order, then custom add-ons in the order they were added. */
export function orderAddons(addons: AddonStatus[]): AddonStatus[] {
  const builtins = ADDON_KINDS.map((kind) => addons.find((addon) => addon.kind === kind)).filter(
    (addon): addon is AddonStatus => Boolean(addon)
  );
  return [...builtins, ...addons.filter((addon) => addon.custom)];
}

/** A port the user typed, or `null` when it is not a usable TCP port. */
export function parseAddonPort(value: string): number | null {
  if (!/^\d{1,5}$/.test(value.trim())) return null;
  const port = Number.parseInt(value, 10);
  return port >= 1024 && port <= 65535 ? port : null;
}

/** Lowercase letters, digits, and inner hyphens, starting with a letter. */
export function isValidAddonId(id: string): boolean {
  return /^[a-z](?:[a-z0-9-]{0,30}[a-z0-9])?$/.test(id);
}

/**
 * Split a typed command line into arguments, shell style: quotes group words
 * and join with what touches them (`--dir="C:\My Data"` is one argument,
 * `--dir=C:\My Data`). A quote without its closing partner stays a literal
 * character. Nothing else is special: no escapes, no variables.
 */
export function splitArgs(line: string): string[] {
  const args: string[] = [];
  let current = "";
  let inArg = false;
  let index = 0;
  while (index < line.length) {
    const ch = line[index];
    if (ch === '"' || ch === "'") {
      const close = line.indexOf(ch, index + 1);
      if (close !== -1) {
        current += line.slice(index + 1, close);
        inArg = true;
        index = close + 1;
        continue;
      }
    } else if (/\s/.test(ch)) {
      if (inArg) args.push(current);
      current = "";
      inArg = false;
      index += 1;
      continue;
    }
    current += ch;
    inArg = true;
    index += 1;
  }
  if (inArg) args.push(current);
  return args;
}

/** `get_quick_app_templates`: one Quick app template. */
export interface QuickAppTemplate {
  id: string;
  name: string;
  /** The Composer package, when the template is one. */
  package: string | null;
  needs_composer: boolean;
}

/** `create_quick_app` request. */
export interface QuickAppRequest {
  name: string;
  template: string;
  package?: string | null;
  create_database: boolean;
}

/** `create_quick_app` result. */
export interface QuickAppResult {
  project: string;
  path: string;
  url: string;
  database: string | null;
  notes: string[];
}

/** Project folder names that are also `.localhost` labels (mirrors `quickapp::validate_name`). */
export function isValidProjectName(name: string): boolean {
  return (
    /^[a-z][a-z0-9-]{0,62}$/.test(name) &&
    !name.endsWith("-") &&
    name !== "phpmyadmin" &&
    name !== "adminer"
  );
}

/** Composer `vendor/package` names (mirrors `quickapp::valid_package`). */
export function isValidComposerPackage(name: string): boolean {
  const part = /^[a-z0-9](?:[a-z0-9._-]*[a-z0-9])?$/;
  const pieces = name.split("/");
  return (
    pieces.length === 2 &&
    pieces.every((piece) => piece.length <= 100 && part.test(piece)) &&
    !name.includes("..") &&
    !name.includes("__")
  );
}

/** One SQL dump in CHAMP's backups folder. */
export interface BackupEntry {
  file: string;
  path: string;
  engine: "mysql" | "postgresql";
  database: string;
  size: number;
  modified_ms: number;
  auto: boolean;
}

export interface BackupSettings {
  auto: boolean;
  interval_hours: number;
  keep: number;
}

/** `get_backups`. */
export interface BackupsOverview {
  folder: string;
  entries: BackupEntry[];
  settings: BackupSettings;
  engine: "mysql" | "postgresql";
  running: boolean;
  databases: string[];
  last_auto_ms: number | null;
  /** What failed in the last automatic run, one line per database. */
  last_auto_error?: string | null;
}

/** `restore_backup`. */
export interface RestoreOutcome {
  database: string;
  safety_backup: BackupEntry | null;
}
