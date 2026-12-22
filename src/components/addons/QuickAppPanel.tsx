import { invoke } from "@tauri-apps/api/core";
import {
  ExternalLink,
  FolderOpen,
  LoaderCircle,
  Play,
  Rocket,
  SquareTerminal,
  CircleCheck,
} from "lucide-react";
import { FormEvent, useEffect, useRef, useState } from "react";
import { useProjects } from "../../hooks/useProjects";
import { useTranslation } from "../../stores/preferencesStore";
import {
  isValidComposerPackage,
  isValidProjectName,
  QuickAppResult,
  QuickAppTemplate,
} from "../../types/addons";
import { AudioManager } from "../../utils/audioManager";
import { listenIfTauri } from "../../utils/tauri";
import { SoundButton } from "../SoundButton";

/** Lines kept in the progress box. */
const MAX_LOG_LINES = 200;

/** Used until `get_quick_app_templates` answers (and in the browser preview). */
const FALLBACK_TEMPLATES: QuickAppTemplate[] = [
  { id: "laravel", name: "Laravel", package: "laravel/laravel", needs_composer: true },
  { id: "blank", name: "Blank", package: null, needs_composer: false },
];

interface QuickAppPanelProps {
  openExternal: (url: string) => void;
  openFolder: (path?: string) => void;
  /** The new site and its database need the stack; false offers to start it. */
  stackRunning?: boolean;
  onStartStack?: () => void;
}

/**
 * Quick app: a new project folder from a template (blank, a framework
 * skeleton through Composer, or WordPress), optionally with its database.
 */
export function QuickAppPanel({
  openExternal,
  openFolder,
  stackRunning = true,
  onStartStack,
}: Readonly<QuickAppPanelProps>) {
  const { t } = useTranslation();
  const projects = useProjects();
  const [templates, setTemplates] = useState<QuickAppTemplate[]>(FALLBACK_TEMPLATES);
  const [name, setName] = useState("");
  const [template, setTemplate] = useState("laravel");
  const [composerPackage, setComposerPackage] = useState("");
  const [createDatabase, setCreateDatabase] = useState(true);
  const [busy, setBusy] = useState(false);
  const [lines, setLines] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<QuickAppResult | null>(null);
  const [created, setCreated] = useState<string[]>([]);
  const logRef = useRef<HTMLPreElement>(null);

  useEffect(() => {
    let cancelled = false;
    Promise.resolve()
      .then(() => invoke<QuickAppTemplate[]>("get_quick_app_templates"))
      .then((list) => {
        if (!cancelled && Array.isArray(list) && list.length > 0) setTemplates(list);
      })
      .catch(() => {
        // The fallback list is enough to show the form.
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    const unlisten = listenIfTauri<{ line: string }>("quick-app-progress", (event) => {
      const line = event.payload?.line;
      if (typeof line !== "string") return;
      setLines((current) => [...current, line].slice(-MAX_LOG_LINES));
    });
    return () => {
      void unlisten.then((stop) => stop());
    };
  }, []);

  // Follow the newest Composer line.
  const lineCount = lines.length;
  useEffect(() => {
    const box = logRef.current;
    if (box && lineCount > 0) box.scrollTop = box.scrollHeight;
  }, [lineCount]);

  const picked = templates.find((item) => item.id === template);
  const isCustom = template === "composer";
  const taken =
    name !== "" &&
    (projects.some((project) => project.name.toLowerCase() === name) || created.includes(name));
  const nameValid = isValidProjectName(name);
  const packageValid = !isCustom || isValidComposerPackage(composerPackage.trim());
  const canCreate = nameValid && !taken && packageValid && !busy;

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!canCreate) return;
    AudioManager.playClick();
    setBusy(true);
    setError(null);
    setResult(null);
    setLines([]);
    try {
      const outcome = await invoke<QuickAppResult>("create_quick_app", {
        request: {
          name,
          template,
          package: isCustom ? composerPackage.trim() : null,
          create_database: createDatabase && template !== "blank",
        },
      });
      setResult(outcome);
      setCreated((current) => [...current, outcome.project]);
      setName("");
      AudioManager.playNotification("success");
    } catch (createError) {
      setError(String(createError));
      AudioManager.playNotification("error");
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="addons-env" aria-labelledby="quick-app-title" data-testid="quick-app-panel">
      <div className="addons-env-head">
        <h3 id="quick-app-title" className="modal-title-with-icon">
          <Rocket size={15} /> {t.quickAppTab}
        </h3>
      </div>
      <p className="settings-muted">{t.quickAppHelp}</p>
      {!stackRunning && (
        <div className="quick-app-start" data-testid="quick-app-start">
          <span>{t.quickAppNeedsStack}</span>
          <SoundButton
            className="btn-primary compact"
            disabled={!onStartStack}
            onClick={onStartStack}
          >
            <Play size={14} /> {t.startAllServices}
          </SoundButton>
        </div>
      )}

      <form className="custom-addon-form" onSubmit={submit} data-testid="quick-app-form">
        <div className="custom-addon-grid">
          <label className="addon-port">
            <span>{t.quickAppName}</span>
            <input
              value={name}
              placeholder="my-shop"
              disabled={busy}
              aria-invalid={name !== "" && (!nameValid || taken)}
              onChange={(event) => setName(event.target.value.toLowerCase())}
              data-testid="quick-app-name"
            />
            {name !== "" && !nameValid && (
              <small className="addon-port-error">{t.quickAppNameHelp}</small>
            )}
            {taken && <small className="addon-port-error">{t.quickAppNameTaken}</small>}
          </label>
          <label className="addon-port">
            <span>{t.quickAppTemplate}</span>
            <select
              value={template}
              disabled={busy}
              onChange={(event) => setTemplate(event.target.value)}
              data-testid="quick-app-template"
            >
              {templates.map((item) => (
                <option key={item.id} value={item.id}>
                  {item.name}
                  {item.package ? ` (${item.package})` : ""}
                </option>
              ))}
            </select>
          </label>
          {isCustom && (
            <label className="addon-port">
              <span>{t.quickAppPackage}</span>
              <input
                value={composerPackage}
                placeholder="laravel/laravel"
                disabled={busy}
                aria-invalid={composerPackage !== "" && !packageValid}
                onChange={(event) => setComposerPackage(event.target.value.toLowerCase())}
              />
            </label>
          )}
        </div>
        {template !== "blank" && (
          <label className="toggle-row">
            <input
              type="checkbox"
              checked={createDatabase}
              disabled={busy}
              onChange={(event) => setCreateDatabase(event.target.checked)}
            />
            <span>{t.quickAppCreateDb}</span>
          </label>
        )}
        {picked?.needs_composer && <p className="settings-muted">{t.quickAppComposerNote}</p>}
        <div className="addon-actions">
          <button
            type="submit"
            className="btn-primary compact"
            disabled={!canCreate}
            data-testid="quick-app-create"
          >
            {busy ? <LoaderCircle size={14} className="spin-icon" /> : <Rocket size={14} />}{" "}
            {busy ? t.quickAppCreating : t.quickAppCreate}
          </button>
        </div>
      </form>

      {error && (
        <p className="addon-error" role="alert">
          {error}
        </p>
      )}

      {result && (
        <article className="addon-row running" data-testid="quick-app-result">
          <div className="addon-row-head">
            <span className="addon-icon">
              <CircleCheck size={17} />
            </span>
            <div className="addon-title">
              <strong>
                {t.quickAppDone}: {result.project}
              </strong>
              <small>
                <code>{result.url}</code>
                {result.database ? ` · ${t.backupDatabase} ${result.database}` : ""}
              </small>
            </div>
          </div>
          {result.notes.map((note) => (
            <p key={note} className="addon-hint">
              {note}
            </p>
          ))}
          <div className="addon-actions">
            <SoundButton className="btn-primary compact" onClick={() => openExternal(result.url)}>
              <ExternalLink size={14} /> {t.quickAppOpenSite}
            </SoundButton>
            <SoundButton className="btn-secondary compact" onClick={() => openFolder(result.path)}>
              <FolderOpen size={14} /> {t.quickAppOpenFolder}
            </SoundButton>
            <SoundButton
              className="btn-secondary compact"
              onClick={() => {
                void invoke("open_project_terminal", { path: result.path }).catch((termError) =>
                  setError(String(termError))
                );
              }}
            >
              <SquareTerminal size={14} /> {t.quickAppTerminal}
            </SoundButton>
          </div>
        </article>
      )}

      {lines.length > 0 && (
        <pre className="addons-env-lines quick-app-log" ref={logRef} data-testid="quick-app-log">
          {lines.join("\n")}
        </pre>
      )}
    </section>
  );
}
