import { invoke } from "@tauri-apps/api/core";
import { ArchiveRestore, DatabaseBackup, FolderOpen, LoaderCircle, Trash2, X } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "../../stores/preferencesStore";
import { BackupEntry, BackupSettings, BackupsOverview, RestoreOutcome } from "../../types/addons";
import { AudioManager } from "../../utils/audioManager";
import { formatBytes } from "../../utils/format";
import { SoundButton } from "../SoundButton";

const ALL = "";

/** A row's pending confirmation. */
type Pending = { file: string; auto: boolean; action: "restore" | "delete"; target: string };

const keyOf = (entry: BackupEntry) => `${entry.auto ? "auto/" : ""}${entry.file}`;

/** Clamp a typed number into `[min, max]`, or `null` when it is not a number. */
function parseBounded(value: string, min: number, max: number): number | null {
  const number = Number(value);
  if (!Number.isInteger(number) || number < min || number > max) return null;
  return number;
}

interface BackupsPanelProps {
  openFolder: (path?: string) => void;
}

/**
 * Database backups: dump one or every database of the running engine,
 * restore a dump (after an inline confirmation), and the automatic schedule.
 */
export function BackupsPanel({ openFolder }: Readonly<BackupsPanelProps>) {
  const { t, language } = useTranslation();
  const [overview, setOverview] = useState<BackupsOverview | null>(null);
  const [database, setDatabase] = useState(ALL);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [pending, setPending] = useState<Pending | null>(null);
  const [interval, setIntervalDraft] = useState<string | null>(null);
  const [keep, setKeepDraft] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      setOverview(await invoke<BackupsOverview>("get_backups"));
    } catch (loadError) {
      setError(String(loadError));
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const run = async <T,>(id: string, task: () => Promise<T>): Promise<T | null> => {
    setBusy(id);
    setError(null);
    setMessage(null);
    try {
      return await task();
    } catch (runError) {
      setError(String(runError));
      return null;
    } finally {
      setBusy(null);
      await refresh();
    }
  };

  const formatTime = (ms: number) =>
    new Date(ms).toLocaleString(language === "th" ? "th-TH" : "en-GB", {
      dateStyle: "medium",
      timeStyle: "short",
    });

  const backupNow = async () => {
    AudioManager.playClick();
    const made = await run("backup", () =>
      invoke<BackupEntry[]>("backup_database", { database: database === ALL ? null : database })
    );
    if (made) setMessage(`${t.backupSaved}: ${made.map((entry) => entry.file).join(", ")}`);
  };

  const confirm = async () => {
    if (!pending) return;
    const { file, auto, action, target } = pending;
    setPending(null);
    if (action === "delete") {
      await run(`delete:${file}`, () => invoke("delete_backup", { file, auto }));
      return;
    }
    const outcome = await run(`restore:${file}`, () =>
      invoke<RestoreOutcome>("restore_backup", { file, auto, database: target || null })
    );
    if (outcome) {
      setMessage(
        `${t.backupRestored} ${outcome.database}` +
          (outcome.safety_backup ? ` · ${t.backupSafetyCopy} ${outcome.safety_backup.file}` : "")
      );
    }
  };

  const saveSettings = async (next: BackupSettings) => {
    const saved = await run("settings", () =>
      invoke<BackupSettings>("set_backup_settings", { settings: next })
    );
    if (saved) {
      setIntervalDraft(null);
      setKeepDraft(null);
    }
  };

  if (!overview) {
    return (
      <section className="addons-env" data-testid="backups-panel">
        {error ? (
          <p className="addon-error">{error}</p>
        ) : (
          <div className="empty-state">{t.loading}</div>
        )}
      </section>
    );
  }

  const { running, entries, settings } = overview;
  const anyBusy = busy !== null;
  const intervalValue = interval ?? String(settings.interval_hours);
  const keepValue = keep ?? String(settings.keep);
  const intervalParsed = parseBounded(intervalValue, 1, 168);
  const keepParsed = parseBounded(keepValue, 1, 100);

  return (
    <section className="addons-env" aria-labelledby="backups-title" data-testid="backups-panel">
      <div className="addons-env-head">
        <h3 id="backups-title" className="modal-title-with-icon">
          <DatabaseBackup size={15} /> {t.backupsTab}
        </h3>
        <SoundButton className="btn-secondary compact" onClick={() => openFolder(overview.folder)}>
          <FolderOpen size={14} /> {t.backupOpenFolder}
        </SoundButton>
      </div>
      <p className="settings-muted">{t.backupsHelp}</p>

      <div className="custom-addon-form">
        {running ? (
          <div className="custom-addon-grid backup-now-row">
            <label className="addon-port">
              <span>{t.backupDatabase}</span>
              <select
                value={database}
                disabled={anyBusy}
                onChange={(event) => setDatabase(event.target.value)}
                data-testid="backup-database"
              >
                <option value={ALL}>{t.backupAllDatabases}</option>
                {overview.databases.map((name) => (
                  <option key={name} value={name}>
                    {name}
                  </option>
                ))}
              </select>
            </label>
            <SoundButton
              className="btn-primary compact"
              disabled={anyBusy}
              onClick={() => void backupNow()}
              data-testid="backup-now"
            >
              {busy === "backup" ? (
                <LoaderCircle size={14} className="spin-icon" />
              ) : (
                <DatabaseBackup size={14} />
              )}{" "}
              {t.backupNow}
            </SoundButton>
          </div>
        ) : (
          <p className="settings-muted">{t.backupsNotRunning}</p>
        )}

        <label className="toggle-row">
          <input
            type="checkbox"
            checked={settings.auto}
            disabled={anyBusy}
            onChange={(event) => {
              AudioManager.playToggle();
              void saveSettings({ ...settings, auto: event.target.checked });
            }}
            data-testid="backup-auto"
          />
          <span>{t.backupAutoToggle}</span>
        </label>
        {settings.auto && (
          <div className="custom-addon-grid">
            <label className="addon-port">
              <span>{t.backupInterval}</span>
              <input
                inputMode="numeric"
                value={intervalValue}
                disabled={anyBusy}
                aria-invalid={intervalParsed === null}
                onChange={(event) => setIntervalDraft(event.target.value)}
                onBlur={() => {
                  if (intervalParsed !== null && intervalParsed !== settings.interval_hours) {
                    void saveSettings({ ...settings, interval_hours: intervalParsed });
                  }
                }}
              />
            </label>
            <label className="addon-port">
              <span>{t.backupKeep}</span>
              <input
                inputMode="numeric"
                value={keepValue}
                disabled={anyBusy}
                aria-invalid={keepParsed === null}
                onChange={(event) => setKeepDraft(event.target.value)}
                onBlur={() => {
                  if (keepParsed !== null && keepParsed !== settings.keep) {
                    void saveSettings({ ...settings, keep: keepParsed });
                  }
                }}
              />
            </label>
            <span className="addon-port readonly">
              <span>{t.backupLastAuto}</span>
              <code>
                {overview.last_auto_ms ? formatTime(overview.last_auto_ms) : t.backupNever}
              </code>
            </span>
          </div>
        )}
      </div>

      {settings.auto && overview.last_auto_error && (
        <p className="addon-error" role="status" data-testid="backup-auto-error">
          {t.backupAutoFailed}: {overview.last_auto_error}
        </p>
      )}
      {error && (
        <p className="addon-error" role="alert">
          {error}
        </p>
      )}
      {message && (
        <p className="addon-hint" role="status">
          {message}
        </p>
      )}

      {entries.length === 0 && <p className="settings-muted">{t.backupEmpty}</p>}
      {entries.map((entry) => {
        const key = keyOf(entry);
        const otherEngine = entry.engine !== overview.engine;
        const isPending =
          pending !== null && pending.file === entry.file && pending.auto === entry.auto;
        const working = busy === `restore:${entry.file}` || busy === `delete:${entry.file}`;
        return (
          <article key={key} className="addon-row" data-testid={`backup-${key}`}>
            <div className="addon-row-head">
              <div className="addon-title">
                <strong>{entry.database}</strong>
                <small title={entry.file}>
                  {entry.engine === "postgresql" ? "PostgreSQL" : "MySQL"} ·{" "}
                  {formatTime(entry.modified_ms)} · {formatBytes(entry.size)}
                </small>
              </div>
              {entry.auto && <span className="addon-state stopped">{t.backupAutoBadge}</span>}
            </div>

            {isPending ? (
              <div className="custom-addon-form backup-confirm">
                <p className="addon-error">
                  {pending.action === "restore" ? t.backupRestoreWarning : t.backupDeleteWarning}
                </p>
                {pending.action === "restore" && (
                  <label className="addon-port">
                    <span>{t.backupRestoreTarget}</span>
                    <input
                      value={pending.target}
                      onChange={(event) =>
                        setPending({ ...pending, target: event.target.value.trim() })
                      }
                    />
                  </label>
                )}
                <div className="addon-actions">
                  <SoundButton
                    className="btn-primary compact danger"
                    onClick={() => void confirm()}
                    data-testid="backup-confirm"
                  >
                    {pending.action === "restore" ? (
                      <ArchiveRestore size={14} />
                    ) : (
                      <Trash2 size={14} />
                    )}{" "}
                    {pending.action === "restore" ? t.backupConfirmRestore : t.backupConfirmDelete}
                  </SoundButton>
                  <SoundButton className="btn-secondary compact" onClick={() => setPending(null)}>
                    <X size={14} /> {t.cancel}
                  </SoundButton>
                </div>
              </div>
            ) : (
              <div className="addon-actions">
                <SoundButton
                  className="btn-secondary compact"
                  disabled={anyBusy || !running || otherEngine}
                  title={otherEngine ? t.backupOtherEngine : undefined}
                  onClick={() =>
                    setPending({
                      file: entry.file,
                      auto: entry.auto,
                      action: "restore",
                      target: entry.database,
                    })
                  }
                >
                  {working ? (
                    <LoaderCircle size={14} className="spin-icon" />
                  ) : (
                    <ArchiveRestore size={14} />
                  )}{" "}
                  {t.backupRestore}
                </SoundButton>
                <SoundButton
                  className="btn-secondary compact"
                  disabled={anyBusy}
                  aria-label={`${t.backupDelete} ${entry.file}`}
                  onClick={() =>
                    setPending({ file: entry.file, auto: entry.auto, action: "delete", target: "" })
                  }
                >
                  <Trash2 size={14} /> {t.backupDelete}
                </SoundButton>
              </div>
            )}
          </article>
        );
      })}
    </section>
  );
}
