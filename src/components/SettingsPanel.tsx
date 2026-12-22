import { invoke } from "@tauri-apps/api/core";
import {
  Bot,
  Boxes,
  CheckCircle2,
  Database,
  FileCode2,
  Network,
  Puzzle,
  Settings2,
  SlidersHorizontal,
  X,
} from "lucide-react";
import { ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { SETTINGS_CLOSE_DELAY_MS } from "../constants";
import { useEscape } from "../hooks/useEscape";
import { getTranslations, useTranslation } from "../stores/preferencesStore";
import {
  AppSettings,
  DEFAULT_PORTS,
  DownloadProgress,
  EMPTY_PACKAGE_SELECTION,
  InstalledPhpVersion,
  PackagesConfig,
  ServiceType,
  normalizeSelection,
  packagesForPlatform,
} from "../types/services";
import { AudioManager } from "../utils/audioManager";
import { listenIfTauri } from "../utils/tauri";
import { AddonsController } from "../hooks/useAddons";
import { AddonsSection } from "./settings/AddonsSection";
import { AgentConnectorSection } from "./settings/AgentConnectorSection";
import { DatabaseSection } from "./settings/DatabaseSection";
import { LogDoctorSection } from "./settings/LogDoctorSection";
import { PhpExtensionsSection } from "./settings/PhpExtensionsSection";
import { PhpSection } from "./settings/PhpSection";
import { PortField, PortsSection } from "./settings/PortsSection";
import { PreferencesSection } from "./settings/PreferencesSection";
import { ProjectDomainsSection } from "./settings/ProjectDomainsSection";
import { UpdatesSection } from "./settings/UpdatesSection";
import { SoundButton } from "./SoundButton";
import { componentLabel } from "../utils/downloadProgress";
import { ModalBackdrop } from "./ModalBackdrop";

export type SettingsSectionId =
  "general" | "ports" | "php" | "php-extensions" | "database" | "addons" | "ai";

const SECTION_IDS: readonly SettingsSectionId[] = [
  "general",
  "ports",
  "php",
  "php-extensions",
  "database",
  "addons",
  "ai",
];
const SECTION_STORAGE_KEY = "champ.settings.section";

function rememberedSection(): SettingsSectionId {
  try {
    const saved = window.localStorage.getItem(SECTION_STORAGE_KEY);
    if (saved && (SECTION_IDS as readonly string[]).includes(saved)) {
      return saved as SettingsSectionId;
    }
  } catch {
    // Storage can be unavailable; start at the first category.
  }
  return "general";
}

/** `target` with every field that differs between `before` and `after` applied. */
function applyChanges<T extends object>(target: T, before: T, after: T): T {
  const changed = (Object.keys(after) as (keyof T)[]).filter((key) => after[key] !== before[key]);
  return changed.reduce((merged, key) => ({ ...merged, [key]: after[key] }), target);
}

interface SettingsPanelProps {
  onClose: () => void;
  onSettingsChanged?: () => void;
  /** The dashboard's add-on state, so both views show the same thing. */
  addons?: AddonsController;
  openExternal?: (url: string) => void;
  onOpenAddons?: () => void;
  /** Open on this category (for example Ports from Log Doctor). */
  initialSection?: SettingsSectionId;
  /** Told when a save starts and ends, so outside shortcuts do not close the panel mid-save. */
  onBusyChange?: (busy: boolean) => void;
}

export function SettingsPanel({
  onClose,
  onSettingsChanged,
  addons,
  openExternal,
  onOpenAddons,
  initialSection,
  onBusyChange,
}: Readonly<SettingsPanelProps>) {
  const { t } = useTranslation();
  const [section, setSection] = useState<SettingsSectionId>(
    () => initialSection ?? rememberedSection()
  );
  const pickSection = (next: SettingsSectionId) => {
    setSection(next);
    try {
      window.localStorage.setItem(SECTION_STORAGE_KEY, next);
    } catch {
      // Only the remembered category is lost.
    }
  };
  const sections: { id: SettingsSectionId; label: string; icon: ReactNode }[] = [
    { id: "general", label: t.settingsGroupGeneral, icon: <SlidersHorizontal size={15} /> },
    { id: "ports", label: t.settingsGroupPorts, icon: <Network size={15} /> },
    { id: "php", label: "PHP", icon: <FileCode2 size={15} /> },
    {
      id: "php-extensions",
      label: t.settingsGroupPhpExtensions,
      icon: <Puzzle size={15} />,
    },
    { id: "database", label: t.settingsGroupDatabase, icon: <Database size={15} /> },
    ...(addons ? [{ id: "addons" as const, label: t.addonsTitle, icon: <Boxes size={15} /> }] : []),
    { id: "ai", label: t.settingsGroupAi, icon: <Bot size={15} /> },
  ];
  const shown = sections.some((item) => item.id === section) ? section : "general";
  const [settings, setSettings] = useState<AppSettings>({
    web_port: DEFAULT_PORTS[ServiceType.Caddy],
    php_port: DEFAULT_PORTS[ServiceType.PhpFpm],
    mysql_port: DEFAULT_PORTS[ServiceType.MySQL],
    postgresql_port: DEFAULT_PORTS[ServiceType.PostgreSQL],
    auto_start_services: false,
    package_selection: EMPTY_PACKAGE_SELECTION,
  });
  // The form as it was loaded, to tell the user's edits from everything else.
  const loadedSettings = useRef<AppSettings>(settings);
  const [packages, setPackages] = useState<PackagesConfig | null>(null);
  const [runtimePlatformKey, setRuntimePlatformKey] = useState("");
  const [phpVersions, setPhpVersions] = useState<InstalledPhpVersion[]>([]);
  const [selectedPhpId, setSelectedPhpId] = useState(EMPTY_PACKAGE_SELECTION.php);
  const [saving, setSaving] = useState(false);
  const [saveProgress, setSaveProgress] = useState<DownloadProgress | null>(null);
  const [loading, setLoading] = useState(true);
  // Defaults stay in the form after a failed load; saving them would overwrite
  // the real settings.
  const [loadFailed, setLoadFailed] = useState(false);
  const closeTimer = useRef<number | undefined>(undefined);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const requestClose = () => {
    // A close during a save would hide its result.
    if (saving) return;
    AudioManager.playClick();
    onClose();
  };

  useEscape(requestClose);

  // Set false on unmount: a save that finishes after the panel closed must
  // not schedule a close for a panel opened again meanwhile.
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      window.clearTimeout(closeTimer.current);
    };
  }, []);

  useEffect(() => {
    onBusyChange?.(saving);
  }, [saving, onBusyChange]);
  useEffect(() => () => onBusyChange?.(false), [onBusyChange]);

  const loadSettings = useCallback(async () => {
    // Read at call time: depending on `t` reloaded the form (dropping unsaved
    // edits) whenever the language changed.
    const text = getTranslations();
    try {
      const [loaded, availablePackages, installedPhp, platformKey] = await Promise.all([
        invoke<AppSettings>("get_settings"),
        invoke<PackagesConfig>("get_available_packages_cmd"),
        invoke<InstalledPhpVersion[]>("get_installed_php_versions"),
        invoke<string>("get_runtime_platform"),
      ]);
      const normalizedPackageSelection = normalizeSelection(
        { ...EMPTY_PACKAGE_SELECTION, ...loaded.package_selection },
        availablePackages,
        platformKey
      );
      loadedSettings.current = {
        ...loaded,
        auto_start_services: loaded.auto_start_services ?? false,
        package_selection: normalizedPackageSelection,
      };
      setSettings(loadedSettings.current);
      setPackages(availablePackages);
      setRuntimePlatformKey(platformKey);
      setPhpVersions(installedPhp);
      setSelectedPhpId(normalizedPackageSelection.php);

      invoke<PackagesConfig>("refresh_runtime_catalog")
        .then((freshPackages) => setPackages(freshPackages))
        .catch((refreshError) => {
          console.warn(text.runtimeCatalogUpdateFailed, refreshError);
        });
    } catch (e) {
      setLoadFailed(true);
      setError(`${text.failedToLoadSettings}: ${e}`);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    loadSettings();
  }, [loadSettings]);

  useEffect(() => {
    const unlisten = listenIfTauri<DownloadProgress>("download-progress", (event) => {
      setSaveProgress(event.payload);
    });

    return () => {
      unlisten.then((dispose) => dispose());
    };
  }, []);

  const handlePortChange = (field: PortField, port: number) => {
    setSettings((current) => ({ ...current, [field]: port }));
  };

  const clearResult = () => {
    setError(null);
    setMessage(null);
  };

  /**
   * The settings on disk plus this form's edits. An agent or the dashboard can
   * switch the engine, the database tool, or PHP while the panel is open;
   * saving the loaded copy would switch it back.
   */
  const settingsToSave = async (): Promise<AppSettings> => {
    const before = loadedSettings.current;
    const stored = await invoke<AppSettings>("get_settings");
    const selection = applyChanges(
      { ...EMPTY_PACKAGE_SELECTION, ...stored.package_selection },
      before.package_selection ?? EMPTY_PACKAGE_SELECTION,
      settings.package_selection ?? EMPTY_PACKAGE_SELECTION
    );
    // The PHP dropdown also browses versions for Install. Only an installed
    // version the user picked can become active.
    const pickedPhp = phpVersions.find((php) => php.id === selectedPhpId);
    if (pickedPhp?.installed && selectedPhpId !== before.package_selection?.php) {
      selection.php = selectedPhpId;
    }
    return { ...applyChanges(stored, before, settings), package_selection: selection };
  };

  const handleSave = async () => {
    setSaving(true);
    setSaveProgress(null);
    clearResult();

    try {
      const toSave = await settingsToSave();
      // Validate before saving so duplicate/invalid ports are blocked up front
      // instead of silently persisting and later surfacing as fallback-port behavior.
      try {
        await invoke<string[]>("validate_settings", { settings: toSave });
      } catch (validationErrors) {
        const list = Array.isArray(validationErrors)
          ? validationErrors.join("; ")
          : String(validationErrors);
        setError(`${t.failedToSaveSettings}: ${list}`);
        return;
      }

      const restartError = await invoke<string | null>("save_settings", { settings: toSave });
      onSettingsChanged?.();
      if (restartError) {
        setError(`${t.settingsSavedRestartFailed}: ${restartError}`);
        await loadSettings();
        return;
      }
      setMessage(t.settingsSaved);
      if (mounted.current) {
        closeTimer.current = window.setTimeout(onClose, SETTINGS_CLOSE_DELAY_MS);
      }
    } catch (e) {
      setError(`${t.failedToSaveSettings}: ${e}`);
    } finally {
      setSaving(false);
      setSaveProgress(null);
    }
  };

  const reloadPhpVersions = async () => {
    setPhpVersions(await invoke<InstalledPhpVersion[]>("get_installed_php_versions"));
  };

  let saveLabel = t.save;
  if (saving && saveProgress?.step === "downloading") {
    saveLabel = `${t.downloading} ${componentLabel(saveProgress, t) || t.databaseTool}`;
  } else if (saving) {
    saveLabel = `${t.save}...`;
  }

  return (
    <div className="modal-backdrop">
      <ModalBackdrop onClose={requestClose} />
      <section className="settings-panel" role="dialog" aria-modal="true" aria-label={t.settings}>
        <header className="settings-header">
          <div>
            <h2>
              <Settings2 size={19} /> {t.settingsTitle}
            </h2>
            <p>{t.settingsDescription}</p>
          </div>
          <button className="icon-button" onClick={requestClose} aria-label={t.close}>
            <X size={18} />
          </button>
        </header>

        <div className="settings-layout">
          <nav className="settings-nav" role="tablist" aria-orientation="vertical">
            {sections.map((item) => (
              <SoundButton
                key={item.id}
                role="tab"
                aria-selected={shown === item.id}
                className={`settings-nav-item ${shown === item.id ? "selected" : ""}`}
                onClick={() => pickSection(item.id)}
                data-testid={`settings-nav-${item.id}`}
              >
                {item.icon}
                <span>{item.label}</span>
              </SoundButton>
            ))}
          </nav>

          <div className="settings-content" role="tabpanel">
            {loading ? (
              <div className="empty-state">{t.loading}</div>
            ) : (
              <>
                {error && (
                  <div className="error-box">
                    <p className="error-box-text">{error}</p>
                  </div>
                )}
                {message && (
                  <div className="success-box">
                    <CheckCircle2 size={16} />
                    <p className="success-box-text">{message}</p>
                  </div>
                )}

                {shown === "general" && (
                  <>
                    <PreferencesSection
                      autoStart={settings.auto_start_services ?? false}
                      onAutoStartChange={(enabled) =>
                        setSettings((current) => ({ ...current, auto_start_services: enabled }))
                      }
                    />
                    <ProjectDomainsSection
                      enabled={settings.project_domains ?? true}
                      webPort={settings.web_port}
                      onChange={(enabled) =>
                        setSettings((current) => ({ ...current, project_domains: enabled }))
                      }
                    />
                    <UpdatesSection
                      autoCheck={settings.auto_check_updates ?? true}
                      onAutoCheckChange={(enabled) =>
                        setSettings((current) => ({ ...current, auto_check_updates: enabled }))
                      }
                    />
                  </>
                )}

                {shown === "ports" && (
                  <PortsSection
                    settings={settings}
                    onChange={handlePortChange}
                    onError={setError}
                  />
                )}

                {shown === "php" && (
                  <PhpSection
                    availablePackages={packagesForPlatform(packages?.php ?? [], runtimePlatformKey)}
                    versions={phpVersions}
                    selectedId={selectedPhpId}
                    onSelect={setSelectedPhpId}
                    onVersionsChanged={async () => {
                      await reloadPhpVersions();
                      onSettingsChanged?.();
                    }}
                    onSuccess={setMessage}
                    onError={setError}
                    onCommandStart={clearResult}
                  />
                )}

                {shown === "php-extensions" && <PhpExtensionsSection />}

                {shown === "database" && (
                  <DatabaseSection
                    selection={settings.package_selection}
                    packages={packages}
                    onChange={(packageSelection) =>
                      setSettings((current) => ({
                        ...current,
                        package_selection: packageSelection,
                      }))
                    }
                  />
                )}

                {shown === "addons" && addons && (
                  <AddonsSection
                    controller={addons}
                    openExternal={openExternal ?? (() => undefined)}
                    onOpenWindow={onOpenAddons}
                  />
                )}

                {shown === "ai" && (
                  <>
                    <AgentConnectorSection />
                    <LogDoctorSection />
                  </>
                )}
              </>
            )}
          </div>
        </div>

        <footer className="settings-footer">
          <button className="btn-secondary danger" onClick={requestClose} disabled={saving}>
            {t.cancel}
          </button>
          <SoundButton
            className="btn-primary success"
            onClick={handleSave}
            disabled={saving || loading || loadFailed}
          >
            {saveLabel}
          </SoundButton>
        </footer>
      </section>
    </div>
  );
}
