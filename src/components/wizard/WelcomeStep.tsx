import { BookOpen } from "lucide-react";
import { useTranslation } from "../../stores/preferencesStore";

interface WelcomeStepProps {
  hasExisting: boolean;
  /** Names of the default packages, once the catalog has loaded. */
  recommendedStack: string[];
  packagesReady: boolean;
  loadFailed: boolean;
  onRetryLoad: () => void;
  onInstallRecommended: () => void;
  onUseExisting: () => void;
  onNext: () => void;
  onOpenGuide: () => void;
}

export function WelcomeStep({
  hasExisting,
  recommendedStack,
  packagesReady,
  loadFailed,
  onRetryLoad,
  onInstallRecommended,
  onUseExisting,
  onNext,
  onOpenGuide,
}: Readonly<WelcomeStepProps>) {
  const { t } = useTranslation();

  return (
    <div>
      <p className="setup-body-text">{t.wizardWelcomeBody}</p>
      {hasExisting ? (
        <div className="setup-callout">
          <strong>{t.wizardExistingDetected}</strong>
        </div>
      ) : (
        <div className="setup-callout" data-testid="recommended-stack">
          {packagesReady && (
            <>
              <strong>{t.wizardRecommendedStack}</strong> {recommendedStack.join(" · ")}
            </>
          )}
          {!packagesReady && (loadFailed ? t.wizardFailedToLoadPackages : t.wizardLoadingPackages)}
        </div>
      )}
      <div className="setup-actions">
        {hasExisting && (
          <button onClick={onUseExisting} className="btn-secondary setup-action">
            {t.wizardUseExisting}
          </button>
        )}
        {hasExisting ? (
          <button onClick={onNext} className="btn-primary setup-action">
            {t.wizardDownloadFresh}
          </button>
        ) : (
          <>
            <button onClick={onNext} className="btn-secondary setup-action">
              {t.wizardChooseMyself}
            </button>
            {loadFailed ? (
              <button onClick={onRetryLoad} className="btn-primary setup-action">
                {t.wizardRetryLoad}
              </button>
            ) : (
              <button
                onClick={onInstallRecommended}
                className="btn-primary setup-action"
                disabled={!packagesReady}
              >
                {t.wizardInstallRecommended}
              </button>
            )}
          </>
        )}
        <button
          type="button"
          onClick={onOpenGuide}
          className="btn-secondary"
          title={t.wizardReadUserManual}
        >
          <BookOpen size={15} /> {t.manual}
        </button>
      </div>
      <div className="setup-summary after-actions">
        <div className="setup-summary-item">
          <strong>{t.wizardUserSpaceRuntime}</strong>
          <span>{t.wizardUserSpaceRuntimeCopy}</span>
        </div>
        <div className="setup-summary-item">
          <strong>{t.wizardDevFirstPorts}</strong>
          <span>{t.wizardDevFirstPortsCopy}</span>
        </div>
        <div className="setup-summary-item">
          <strong>{t.wizardDatabaseToolReady}</strong>
          <span>{t.wizardDatabaseToolReadyCopy}</span>
        </div>
      </div>
    </div>
  );
}
