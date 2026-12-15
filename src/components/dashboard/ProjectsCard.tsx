import {
  ExternalLink,
  FileCode2,
  FolderKanban,
  FolderOpen,
  Plus,
  Search,
  SquareTerminal,
} from "lucide-react";
import { useState } from "react";
import { useTranslation } from "../../stores/preferencesStore";
import { ProjectInfo } from "../../types/addons";
import { SoundButton } from "../SoundButton";

/** Above this many projects a filter box appears. */
const FILTER_FROM = 7;

interface ProjectsCardProps {
  projects: ProjectInfo[];
  loaded: boolean;
  webServerRunning: boolean;
  openExternal: (url: string) => void;
  openFolder: (path?: string) => void;
  openTerminal: (path?: string) => void;
  onNewProject: () => void;
  onConfigure: (project: string) => void;
}

/**
 * Every project folder on the dashboard, each one click from its site,
 * folder, terminal, and configuration lines (Laragon's www menu, flattened).
 */
export function ProjectsCard({
  projects,
  loaded,
  webServerRunning,
  openExternal,
  openFolder,
  openTerminal,
  onNewProject,
  onConfigure,
}: Readonly<ProjectsCardProps>) {
  const { t } = useTranslation();
  const [filter, setFilter] = useState("");

  const query = filter.trim().toLowerCase();
  const shown = query
    ? projects.filter(
        (project) =>
          project.name.toLowerCase().includes(query) ||
          (project.framework_name ?? "").toLowerCase().includes(query)
      )
    : projects;
  const siteTitle = webServerRunning ? t.projectOpenSite : t.projectsStartFirst;

  return (
    <section
      className="projects-card"
      aria-labelledby="projects-card-title"
      data-testid="projects-card"
    >
      <header className="projects-card-head">
        <FolderKanban size={16} />
        <h2 id="projects-card-title">{t.projects}</h2>
        {projects.length > 0 && <span className="projects-count">{projects.length}</span>}
        <SoundButton
          className="btn-primary compact projects-new"
          onClick={onNewProject}
          data-testid="projects-new"
        >
          <Plus size={14} /> {t.projectsNew}
        </SoundButton>
      </header>

      {projects.length >= FILTER_FROM && (
        <label className="projects-filter">
          <Search size={14} />
          <input
            value={filter}
            placeholder={t.projectsFilter}
            aria-label={t.projectsFilter}
            onChange={(event) => setFilter(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Escape" && filter) {
                // Clear the filter instead of closing anything.
                event.stopPropagation();
                setFilter("");
              }
            }}
          />
        </label>
      )}

      {loaded && projects.length === 0 && (
        <p className="rail-muted projects-empty">{t.projectsEmpty}</p>
      )}

      {shown.length > 0 && (
        <ul className="projects-list">
          {shown.map((project) => {
            const url = project.url ?? null;
            return (
              <li
                key={project.name}
                className="projects-item"
                data-testid={`project-${project.name}`}
              >
                <button
                  type="button"
                  className="project-name"
                  disabled={!url || !webServerRunning}
                  title={url ? `${siteTitle} · ${url}` : siteTitle}
                  onClick={() => url && openExternal(url)}
                >
                  <strong>{project.name}</strong>
                  <small>
                    {project.framework_name ?? t.projectsPlainPhp}
                    {url ? ` · ${url.replace(/^https?:\/\//, "").replace(/\/$/, "")}` : ""}
                  </small>
                </button>
                <span className="project-actions">
                  <SoundButton
                    className="icon-button"
                    disabled={!url || !webServerRunning}
                    onClick={() => url && openExternal(url)}
                    aria-label={`${t.projectOpenSite} ${project.name}`}
                    title={siteTitle}
                  >
                    <ExternalLink size={15} />
                  </SoundButton>
                  <SoundButton
                    className="icon-button"
                    onClick={() => openFolder(project.path)}
                    aria-label={`${t.projectOpenFolder} ${project.name}`}
                    title={t.projectOpenFolder}
                  >
                    <FolderOpen size={15} />
                  </SoundButton>
                  <SoundButton
                    className="icon-button"
                    onClick={() => openTerminal(project.path)}
                    aria-label={`${t.projectTerminal} ${project.name}`}
                    title={t.projectTerminal}
                  >
                    <SquareTerminal size={15} />
                  </SoundButton>
                  <SoundButton
                    className="icon-button"
                    onClick={() => onConfigure(project.name)}
                    aria-label={`${t.projectConfig} ${project.name}`}
                    title={t.projectConfig}
                    data-testid={`project-config-${project.name}`}
                  >
                    <FileCode2 size={15} />
                  </SoundButton>
                </span>
              </li>
            );
          })}
        </ul>
      )}
      {query && shown.length === 0 && <p className="rail-muted">{t.projectsNoMatch}</p>}
    </section>
  );
}
