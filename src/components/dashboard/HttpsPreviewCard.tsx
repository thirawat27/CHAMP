import { Copy, ExternalLink, LoaderCircle, ShieldCheck, Square } from "lucide-react";
import { useState } from "react";
import { HttpsTunnelController } from "../../hooks/useHttpsTunnel";
import { Translations } from "../../i18n/translations";
import { useTranslation } from "../../stores/preferencesStore";

const NGROK_TOKEN_URL = "https://dashboard.ngrok.com/get-started/your-authtoken";

function panelState({ tunnelReady, tunnelStatus }: HttpsTunnelController): string {
  if (tunnelReady) return "ready";
  return tunnelStatus.running ? "running" : "";
}

/** The public URL once it works, otherwise what the tunnel is waiting for. */
function tunnelSummary(tunnel: HttpsTunnelController, t: Translations): string | null {
  if (tunnel.tunnelReady) return tunnel.tunnelStatus.url;
  if (tunnel.tunnelHasPendingUrl) return t.httpsTunnelValidating;
  if (tunnel.tunnelStatus.running) return t.httpsTunnelWaitingForDomain;
  return t.httpsTunnelDescription;
}

function mainButtonIcon({ tunnelBusy, tunnelStatus }: HttpsTunnelController) {
  if (tunnelBusy) return <LoaderCircle size={14} className="spin-icon" />;
  return tunnelStatus.running ? <Square size={13} /> : <ShieldCheck size={14} />;
}

function mainButtonLabel(
  { tunnelBusy, tunnelStatus }: HttpsTunnelController,
  t: Translations
): string {
  if (tunnelBusy === "start") return t.starting;
  if (tunnelBusy === "stop") return t.stopping;
  return tunnelStatus.running ? t.httpsTunnelStop : t.httpsTunnelStart;
}

export function HttpsPreviewCard({
  tunnel,
  openExternal,
}: Readonly<{
  tunnel: HttpsTunnelController;
  openExternal: (url: string) => void;
}>) {
  const { t } = useTranslation();
  const {
    tunnelStatus,
    tunnelStatusLoaded,
    tunnelBusy,
    tunnelReady,
    tunnelHasPendingUrl,
    startHttpsTunnel,
    stopHttpsTunnel,
    copyHttpsTunnelUrl,
    saveNgrokAuthtoken,
    saveNgrokDomain,
  } = tunnel;
  const [tokenDraft, setTokenDraft] = useState("");
  const [editingToken, setEditingToken] = useState(false);
  const [domainDraft, setDomainDraft] = useState("");
  const [editingDomain, setEditingDomain] = useState(false);
  // Hidden until the first status loads, so a saved token never flashes the form.
  const showTokenForm =
    tunnelStatusLoaded &&
    !tunnelStatus.running &&
    (!tunnelStatus.authtoken_configured || editingToken);
  const configuredDomain = tunnelStatus.configured_domain ?? "";
  // Collapsed by default: a tall form here pushes the rest of the rail down.
  const showDomainForm =
    tunnelStatusLoaded &&
    !tunnelStatus.running &&
    tunnelStatus.authtoken_configured &&
    editingDomain;

  const submitToken = async () => {
    if (await saveNgrokAuthtoken(tokenDraft.trim())) {
      setTokenDraft("");
      setEditingToken(false);
    }
  };

  const submitDomain = async () => {
    if (await saveNgrokDomain(domainDraft.trim())) {
      setDomainDraft("");
      setEditingDomain(false);
    }
  };

  return (
    <section
      className={`rail-card https-tunnel-panel ${panelState(tunnel)}`}
      data-testid="https-tunnel-panel"
    >
      <header className="rail-card-head">
        <ShieldCheck size={16} />
        <h2>{t.httpsPreview}</h2>
      </header>
      <p className={tunnelReady ? "https-tunnel-url" : "rail-muted"}>{tunnelSummary(tunnel, t)}</p>
      {tunnelHasPendingUrl && (
        <small className="https-tunnel-pending-url">{tunnelStatus.url}</small>
      )}
      {tunnelStatus.error && <small className="rail-error">{tunnelStatus.error}</small>}
      {showTokenForm && (
        <form
          className="https-tunnel-token"
          onSubmit={(event) => {
            event.preventDefault();
            void submitToken();
          }}
        >
          <label htmlFor="ngrok-authtoken">{t.httpsTunnelTokenLabel}</label>
          <small className="rail-muted">{t.httpsTunnelTokenHelp}</small>
          <input
            id="ngrok-authtoken"
            type="password"
            autoComplete="off"
            spellCheck={false}
            value={tokenDraft}
            onChange={(event) => setTokenDraft(event.target.value)}
          />
          <div className="https-tunnel-actions">
            <button
              type="submit"
              className="btn-primary compact"
              // An empty save clears a saved token.
              disabled={!tokenDraft.trim() && !tunnelStatus.authtoken_configured}
            >
              {t.httpsTunnelTokenSave}
            </button>
            {editingToken && (
              <button
                type="button"
                className="btn-secondary compact"
                onClick={() => {
                  setTokenDraft("");
                  setEditingToken(false);
                }}
              >
                {t.cancel}
              </button>
            )}
            <button
              type="button"
              className="btn-secondary compact"
              onClick={() => openExternal(NGROK_TOKEN_URL)}
            >
              <ExternalLink size={14} /> {t.httpsTunnelTokenGet}
            </button>
          </div>
        </form>
      )}
      {showDomainForm && (
        <form
          className="https-tunnel-token"
          onSubmit={(event) => {
            event.preventDefault();
            void submitDomain();
          }}
        >
          <span className="https-domain-label">{t.httpsStaticDomainShort}</span>
          <input
            id="ngrok-domain"
            aria-label={t.httpsStaticDomain}
            title={t.httpsStaticDomainHelp}
            type="text"
            autoComplete="off"
            spellCheck={false}
            placeholder="top-deadly-squirrel.ngrok-free.app"
            value={domainDraft}
            onChange={(event) => setDomainDraft(event.target.value)}
          />
          <div className="https-tunnel-grid">
            <button type="submit" className="btn-primary compact">
              {t.httpsStaticDomainSave}
            </button>
            <button
              type="button"
              className="btn-secondary compact"
              onClick={() => {
                setDomainDraft("");
                setEditingDomain(false);
              }}
            >
              {t.cancel}
            </button>
          </div>
        </form>
      )}
      {tunnelStatusLoaded && !tunnelStatus.running && configuredDomain !== "" && !editingDomain && (
        <div className="https-domain">
          <span className="https-domain-label">{t.httpsStaticDomainShort}</span>
          <code className="https-domain-value" title={configuredDomain}>
            {configuredDomain}
          </code>
        </div>
      )}
      <div className="https-tunnel-actions">
        {tunnelReady && (
          <div className="https-tunnel-grid">
            <button
              type="button"
              className="btn-secondary compact"
              onClick={() => openExternal(tunnelStatus.url ?? "")}
              title={t.httpsTunnelOpen}
            >
              <ExternalLink size={14} /> {t.open}
            </button>
            <button
              type="button"
              className="btn-secondary compact"
              onClick={copyHttpsTunnelUrl}
              title={t.httpsTunnelCopy}
            >
              <Copy size={14} /> {t.httpsTunnelCopy}
            </button>
          </div>
        )}
        <button
          type="button"
          className={`https-tunnel-main compact ${tunnelStatus.running ? "btn-secondary danger" : "btn-primary"}`}
          onClick={tunnelStatus.running ? stopHttpsTunnel : startHttpsTunnel}
          disabled={Boolean(tunnelBusy)}
        >
          {mainButtonIcon(tunnel)}
          {mainButtonLabel(tunnel, t)}
        </button>
        {tunnelStatus.authtoken_configured &&
          !tunnelStatus.running &&
          (!editingToken || !editingDomain) && (
            <div className="https-tunnel-grid">
              {!editingToken && (
                <button
                  type="button"
                  className="btn-secondary compact"
                  onClick={() => setEditingToken(true)}
                >
                  {t.httpsTunnelTokenChange}
                </button>
              )}
              {!editingDomain && (
                <button
                  type="button"
                  className="btn-secondary compact"
                  onClick={() => {
                    setDomainDraft(configuredDomain);
                    setEditingDomain(true);
                  }}
                >
                  {configuredDomain !== "" ? t.httpsStaticDomainChange : t.httpsStaticDomainSet}
                </button>
              )}
            </div>
          )}
      </div>
    </section>
  );
}
