import { invoke } from "@tauri-apps/api/core";
import { Puzzle, Search } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "../../stores/preferencesStore";
import { PhpExtensionsStatus } from "../../types/services";
import { AudioManager } from "../../utils/audioManager";

/**
 * PHP extension switches for the active PHP version. Each switch is saved at
 * once by its own command (like Xdebug) and PHP restarts, so the drawer's
 * Save and Cancel do not apply.
 */
export function PhpExtensionsSection() {
  const { t } = useTranslation();
  const [status, setStatus] = useState<PhpExtensionsStatus | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState("");

  useEffect(() => {
    Promise.resolve()
      .then(() => invoke<PhpExtensionsStatus>("get_php_extensions"))
      .then((next) => setStatus(next && Array.isArray(next.extensions) ? next : null))
      .catch((reason) => setLoadError(String(reason)));
  }, []);

  const shown = useMemo(() => {
    const query = filter.trim().toLowerCase();
    return (status?.extensions ?? []).filter((item) => item.name.includes(query));
  }, [status, filter]);

  const toggle = async (name: string, enabled: boolean) => {
    AudioManager.playToggle();
    setBusy(name);
    setError(null);
    try {
      setStatus(await invoke<PhpExtensionsStatus>("set_php_extension", { name, enabled }));
    } catch (toggleError) {
      setError(String(toggleError));
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="settings-section" data-testid="php-extensions">
      <h3>
        <Puzzle size={16} /> {t.phpExtensionsTitle}
        {status && <span className="php-extensions-version">{status.php}</span>}
      </h3>
      <p className="settings-muted">{t.phpExtensionsHelp}</p>

      {loadError && <p className="addon-error">{loadError}</p>}

      {status && status.extensions.length === 0 && (
        <p className="settings-muted">{t.phpExtensionsNone}</p>
      )}

      {status && status.extensions.length > 0 && (
        <>
          <label className="php-extensions-filter">
            <Search size={14} />
            <input
              className="input"
              type="search"
              value={filter}
              placeholder={t.phpExtensionsFilter}
              aria-label={t.phpExtensionsFilter}
              onChange={(event) => setFilter(event.target.value)}
            />
          </label>
          <ul className="php-extensions-list">
            {shown.map((item) => (
              <li key={item.name}>
                <label className="toggle-row" title={item.file}>
                  <input
                    type="checkbox"
                    checked={item.enabled}
                    disabled={busy !== null}
                    onChange={(event) => void toggle(item.name, event.target.checked)}
                  />
                  <code>{item.name}</code>
                  {item.default_enabled && (
                    <span className="php-extensions-default">{t.phpExtensionsDefault}</span>
                  )}
                </label>
              </li>
            ))}
          </ul>
          {busy && <p className="settings-muted">{t.phpExtensionsApplying}</p>}
        </>
      )}

      {error && <p className="addon-error">{error}</p>}

      {status && (
        <p className="settings-muted php-extensions-files">
          {t.phpExtensionsUserIni} <code>{status.user_ini}</code>
          <br />
          {t.phpExtensionsGenerated} <code>{status.php_ini}</code>
        </p>
      )}
    </div>
  );
}
