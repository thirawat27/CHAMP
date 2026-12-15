import { ArrowUpCircle, CheckCircle2, LoaderCircle, RefreshCw } from "lucide-react";
import packageInfo from "../../../package.json";
import { Language, Translations } from "../../i18n/translations";
import { useTranslation } from "../../stores/preferencesStore";
import { useUpdateStore } from "../../stores/updateStore";
import { AudioManager } from "../../utils/audioManager";
import { SoundButton } from "../SoundButton";

interface UpdatesSectionProps {
  autoCheck: boolean;
  onAutoCheckChange: (enabled: boolean) => void;
}

const DATE_LOCALES: Record<Language, string> = { th: "th-TH", en: "en-US" };

type UpdateState = Pick<
  ReturnType<typeof useUpdateStore.getState>,
  "phase" | "update" | "checkedAt"
>;

function updateSummary(
  { phase, update, checkedAt }: UpdateState,
  t: Translations,
  language: Language
): string {
  if (phase === "available" && update) {
    return t.updateAvailableTitle.replace("{version}", update.version);
  }
  if (phase === "current") return t.updateCurrent;
  if (phase === "unpublished") return t.updateNotPublished;
  if (!checkedAt) return t.updateNeverChecked;
  const lastChecked = new Intl.DateTimeFormat(DATE_LOCALES[language], {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(checkedAt);
  return t.updateLastChecked.replace("{time}", lastChecked);
}

function checkIcon(phase: UpdateState["phase"]) {
  if (phase === "checking") return <LoaderCircle size={14} className="spin-icon" />;
  if (phase === "current") return <CheckCircle2 size={14} />;
  return <RefreshCw size={14} />;
}

/** Current version, manual update check, and the daily auto-check toggle. */
export function UpdatesSection({ autoCheck, onAutoCheckChange }: Readonly<UpdatesSectionProps>) {
  const { t, language } = useTranslation();
  const { phase, update, progress, error, checkedAt, checkNow, install, portablePackage } =
    useUpdateStore();
  const checking = phase === "checking";
  const installing = phase === "installing";

  const installLabel = portablePackage ? t.updateDownloadPortable : t.updateInstall;

  return (
    <div className="settings-section">
      <h3>
        <ArrowUpCircle size={16} /> {t.updatesTitle}
      </h3>
      <div className="settings-row">
        <div>
          <strong className="settings-value">CHAMP v{packageInfo.version}</strong>
          <p className="settings-muted">
            {updateSummary({ phase, update, checkedAt }, t, language)}
          </p>
        </div>
        {phase === "available" || installing ? (
          <SoundButton className="btn-primary compact" onClick={install} disabled={installing}>
            {installing ? (
              <>
                <LoaderCircle size={14} className="spin-icon" />
                {progress !== null ? `${progress}%` : t.working}
              </>
            ) : (
              installLabel
            )}
          </SoundButton>
        ) : (
          <SoundButton
            className="btn-secondary compact"
            onClick={() => checkNow()}
            disabled={checking}
          >
            {checkIcon(phase)}
            {checking ? t.updateChecking : t.updateCheck}
          </SoundButton>
        )}
      </div>
      {update?.body && phase === "available" && (
        <details className="settings-details">
          <summary>{t.updateReleaseNotes}</summary>
          <pre>{update.body}</pre>
        </details>
      )}
      {error && (
        <div className="error-box">
          <p className="error-box-text">
            {t.updateFailed}: {error}
          </p>
        </div>
      )}
      <label className="toggle-row">
        <input
          type="checkbox"
          checked={autoCheck}
          onChange={(event) => {
            AudioManager.playToggle();
            onAutoCheckChange(event.target.checked);
          }}
        />
        <span>{t.autoCheckUpdates}</span>
      </label>
    </div>
  );
}
