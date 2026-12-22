import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "../stores/preferencesStore";
import { AudioManager } from "../utils/audioManager";
import {
  ALL_SERVICE_TYPES,
  DATABASE_ENGINE_SERVICES,
  DATABASE_TOOL_NAMES,
  DEFAULT_PORTS,
  ServiceState,
  ServiceType,
  getDatabaseEngine,
  getDatabaseTool,
} from "../types/services";
import { SERVICE_COMMAND_COPY, ServiceCommand, StackCommand } from "../hooks/commandCopy";
import { useAddons } from "../hooks/useAddons";
import { useAppMetadata } from "../hooks/useAppMetadata";
import { useAgentActivityNotices, useUpdateChecks } from "../hooks/useDashboardEvents";
import { useDashboardShortcuts } from "../hooks/useDashboardShortcuts";
import { useDatabaseSwitch } from "../hooks/useDatabaseSwitch";
import { useDesktopActions } from "../hooks/useDesktopActions";
import { useEscape } from "../hooks/useEscape";
import { useHttpsTunnel } from "../hooks/useHttpsTunnel";
import { usePhpUpdate } from "../hooks/usePhpUpdate";
import { useServices } from "../hooks/useServices";
import { useStatusPolling } from "../hooks/useStatusPolling";
import { useToast } from "../hooks/useToast";
import { useProjectList } from "../hooks/useProjects";
import { AddonsModal, AddonsTab } from "./AddonsModal";
import { AddonsCard } from "./dashboard/AddonsCard";
import { HttpsPreviewCard } from "./dashboard/HttpsPreviewCard";
import { NoticeToast } from "./dashboard/NoticeToast";
import { ProjectsCard } from "./dashboard/ProjectsCard";
import { RailShortcuts } from "./dashboard/RailShortcuts";
import { RequestPath } from "./dashboard/RequestPath";
import { TitleBar } from "./dashboard/TitleBar";
import { UpdateBanner } from "./dashboard/UpdateBanner";
import { VersionsCard } from "./dashboard/VersionsCard";
import { GuideModal } from "./GuideModal";
import { HelpModal } from "./HelpModal";
import { LogDoctorModal } from "./LogDoctorModal";
import { ServiceCard } from "./ServiceCard";
import { SettingsPanel, SettingsSectionId } from "./SettingsPanel";
import { StatusBar } from "./StatusBar";

interface DashboardProps {
  /** Start the stack once when the dashboard opens (chosen in the setup wizard). */
  startOnOpen?: boolean;
}

export function Dashboard({ startOnOpen = false }: Readonly<DashboardProps>) {
  const { t } = useTranslation();
  const [showSettings, setShowSettings] = useState(false);
  const [settingsSection, setSettingsSection] = useState<SettingsSectionId | undefined>();
  const [showHelp, setShowHelp] = useState(false);
  const [showGuide, setShowGuide] = useState(false);
  const [showAddons, setShowAddons] = useState(false);
  // Where the Add-ons window opens when a dashboard shortcut opened it.
  const [addonsTarget, setAddonsTarget] = useState<{ tab?: AddonsTab; project?: string }>({});
  const [doctorService, setDoctorService] = useState<ServiceType | null>(null);

  const { notice, notify, dismiss } = useToast();
  const { appPaths, settings, installedVersions, refreshMetadata } = useAppMetadata();
  const {
    services: serviceMap,
    busy,
    busyStackCommand,
    runningCount,
    totalCount,
    allRunning,
    isCaddyRunning,
    stackServiceTypes,
    packageSelection,
    refreshStatuses,
    runStackCommand: startStackCommand,
    runServiceCommand,
  } = useServices({ settings, notify });
  const tunnel = useHttpsTunnel({ notify, refreshStatuses, refreshMetadata });
  const { tunnelBusy, refreshTunnelStatus, resetTunnel } = tunnel;
  const { openExternal, openFolder, openTerminal } = useDesktopActions(notify);
  const addons = useAddons();
  const { refresh: refreshAddons } = addons;
  const projectList = useProjectList();
  const { refresh: refreshProjects } = projectList;

  // Folders appear and disappear outside CHAMP (Explorer, git clone).
  useEffect(() => {
    const onFocus = () => void refreshProjects();
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [refreshProjects]);

  const refreshAll = useCallback(
    () => Promise.all([refreshStatuses(), refreshTunnelStatus()]),
    [refreshStatuses, refreshTunnelStatus]
  );
  useStatusPolling(refreshAll);

  const refreshAfterChange = useCallback(() => {
    refreshMetadata();
    refreshStatuses();
  }, [refreshMetadata, refreshStatuses]);

  const { phpUpdate, phpUpdating, updatePhp, checkPhpUpdate } = usePhpUpdate(
    notify,
    refreshAfterChange
  );
  const { switchingEngine, switchingTool, switchPercent, switchEngine, switchTool } =
    useDatabaseSwitch(notify, refreshAfterChange);

  // Agent tools also switch engines, PHP versions, and add-ons, which live in
  // settings and the add-on list, not only in the service statuses.
  const refreshAfterAgent = useCallback(
    () => Promise.all([refreshAll(), refreshMetadata(), refreshAddons()]),
    [refreshAll, refreshMetadata, refreshAddons]
  );
  useAgentActivityNotices(notify, refreshAfterAgent);
  // Wait for settings: checking before they load would ignore an opt-out.
  useUpdateChecks(settings != null && settings.auto_check_updates !== false, notify);
  useEscape(dismiss, Boolean(notice));

  // Initialize audio context on first user interaction
  useEffect(() => {
    window.addEventListener("click", AudioManager.initialize, { once: true });
    return () => window.removeEventListener("click", AudioManager.initialize);
  }, []);

  const runStackCommand = useCallback(
    async (command: StackCommand) => {
      const succeeded = await startStackCommand(command);
      if (succeeded && command === "stop_all_services") resetTunnel();
      // Stack commands start and stop the enabled add-ons too.
      void refreshAddons();
    },
    [startStackCommand, resetTunnel, refreshAddons]
  );

  const startPending = useRef(startOnOpen);
  useEffect(() => {
    if (!startPending.current) return;
    startPending.current = false;
    void runStackCommand("start_all_services");
  }, [runStackCommand]);

  // Long operations share one lock: starting PHP while an update replaces its
  // files, or switching engines mid-start, would race in the backend.
  const operationBusy =
    Boolean(busy) ||
    phpUpdating ||
    Boolean(switchingEngine || switchingTool) ||
    Boolean(tunnelBusy);

  const caddyPort = serviceMap[ServiceType.Caddy]?.port || DEFAULT_PORTS[ServiceType.Caddy];
  const webServerUrl = `http://localhost:${caddyPort}`;
  const databaseEngine = getDatabaseEngine(packageSelection);
  const databaseTool = getDatabaseTool(packageSelection);
  const databaseToolName = DATABASE_TOOL_NAMES[databaseTool];
  const databaseToolUrl = `${webServerUrl}/${databaseTool}`;

  const openGuide = useCallback(() => setShowGuide(true), []);
  const openHelp = useCallback(() => setShowHelp(true), []);
  // Ctrl+, works anywhere, so it must not close Settings during a save (the
  // result would be lost); the panel reports when it is busy.
  const settingsBusy = useRef(false);
  const setSettingsBusy = useCallback((saving: boolean) => {
    settingsBusy.current = saving;
  }, []);
  const toggleSettings = useCallback(
    () => setShowSettings((prev) => (prev && settingsBusy.current ? prev : !prev)),
    []
  );
  const openAddons = useCallback(() => {
    setAddonsTarget({});
    setShowAddons(true);
  }, []);
  const openAddonsAt = useCallback((tab: AddonsTab, project?: string) => {
    setAddonsTarget({ tab, project });
    setShowAddons(true);
  }, []);
  const mailInboxUrl =
    addons.addons.find((addon) => addon.kind === "mailpit" && addon.web_url)?.web_url ?? null;

  useDashboardShortcuts({
    operationBusy,
    anyModalOpen: showSettings || showHelp || showGuide || showAddons || doctorService !== null,
    settingsOpen: showSettings,
    allRunning,
    runningCount,
    isCaddyRunning,
    appPaths,
    webServerUrl,
    databaseToolUrl,
    runStackCommand,
    openExternal,
    openFolder,
    openTerminal,
    openGuide,
    openHelp,
    toggleSettings,
    openAddons,
    mailInboxUrl,
  });

  /** Open Log Doctor on the first failed service, or on the web server. */
  const openLogDoctor = () => {
    const failed = ALL_SERVICE_TYPES.find(
      (serviceType) => serviceMap[serviceType]?.state === ServiceState.Error
    );
    setDoctorService(failed ?? ServiceType.Caddy);
  };

  return (
    <div className="app-shell" data-testid="dashboard">
      <TitleBar
        operationBusy={operationBusy}
        busyStackCommand={busyStackCommand}
        allRunning={allRunning}
        runningCount={runningCount}
        runStackCommand={runStackCommand}
        openExternal={openExternal}
        onOpenGuide={openGuide}
        onOpenHelp={openHelp}
        onOpenSettings={() => setShowSettings(true)}
      />

      <UpdateBanner />

      {notice && <NoticeToast notice={notice} onDismiss={dismiss} />}

      <main className="workspace">
        <RequestPath
          services={serviceMap}
          stackServiceTypes={stackServiceTypes}
          caddyPort={caddyPort}
          isCaddyRunning={isCaddyRunning}
          allRunning={allRunning}
          runningCount={runningCount}
          totalCount={totalCount}
          databaseToolName={databaseToolName}
          onOpenWebsite={() => openExternal(webServerUrl)}
          onOpenDatabaseTool={() => openExternal(databaseToolUrl)}
        />

        <div className="workspace-grid">
          <div className="workspace-main">
            <section className="service-grid" aria-label={t.services}>
              {stackServiceTypes.map((serviceType) => {
                const service = serviceMap[serviceType];
                if (!service) return null;
                const isDatabase = serviceType === DATABASE_ENGINE_SERVICES[databaseEngine];
                const busyServiceCommand = busy?.endsWith(serviceType)
                  ? (busy.split(":")[0] as ServiceCommand)
                  : null;
                return (
                  <ServiceCard
                    // One card for the database role, whichever engine fills it.
                    key={isDatabase ? "database" : serviceType}
                    serviceType={serviceType}
                    state={service.state}
                    port={service.port}
                    error={service.error_message}
                    engineSwitch={
                      isDatabase
                        ? {
                            value: databaseEngine,
                            installed: {
                              mysql: Boolean(installedVersions.mysql),
                              postgresql: Boolean(installedVersions.postgresql),
                            },
                            switching: switchingEngine,
                            percent: switchPercent,
                            onChange: (engine) => {
                              switchEngine(engine);
                            },
                          }
                        : undefined
                    }
                    toolSwitch={
                      isDatabase
                        ? {
                            value: databaseTool,
                            installed: {
                              phpmyadmin: Boolean(installedVersions.phpmyadmin),
                              adminer: Boolean(installedVersions.adminer),
                            },
                            switching: switchingTool,
                            percent: switchPercent,
                            onChange: (tool) => {
                              switchTool(tool);
                            },
                          }
                        : undefined
                    }
                    busy={Boolean(busyServiceCommand)}
                    actionsLocked={operationBusy}
                    busyLabel={
                      busyServiceCommand
                        ? t[SERVICE_COMMAND_COPY[busyServiceCommand].buttonLabelKey]
                        : undefined
                    }
                    onStart={() => runServiceCommand("start_service", serviceType)}
                    onStop={() => runServiceCommand("stop_service", serviceType)}
                    onRestart={() => runServiceCommand("restart_service", serviceType)}
                    onDiagnose={() => setDoctorService(serviceType)}
                  />
                );
              })}
            </section>

            <ProjectsCard
              projects={projectList.projects}
              loaded={projectList.loaded}
              webServerRunning={isCaddyRunning}
              openExternal={openExternal}
              openFolder={openFolder}
              openTerminal={openTerminal}
              onNewProject={() => openAddonsAt("new")}
              onConfigure={(project) => openAddonsAt("config", project)}
            />
          </div>

          <aside className="side-rail">
            <HttpsPreviewCard tunnel={tunnel} openExternal={openExternal} />
            <AddonsCard controller={addons} onManage={openAddons} openExternal={openExternal} />
            <RailShortcuts
              appPaths={appPaths}
              openFolder={openFolder}
              openTerminal={openTerminal}
              onOpenDoctor={openLogDoctor}
              onOpenGuide={openGuide}
              onOpenAddons={openAddons}
            />
            <VersionsCard
              installedVersions={installedVersions}
              databaseToolName={databaseToolName}
              isAdminerSelected={databaseTool === "adminer"}
              phpUpdate={phpUpdate}
              phpUpdating={phpUpdating}
              operationBusy={operationBusy}
              onUpdatePhp={updatePhp}
            />
          </aside>
        </div>
      </main>

      <StatusBar
        runningCount={runningCount}
        totalCount={totalCount}
        appPaths={appPaths || undefined}
        data-testid="status-bar"
      />

      {showSettings && (
        <SettingsPanel
          onBusyChange={setSettingsBusy}
          onClose={() => {
            setShowSettings(false);
            setSettingsSection(undefined);
          }}
          onSettingsChanged={() => {
            refreshAfterChange();
            checkPhpUpdate();
          }}
          addons={addons}
          openExternal={openExternal}
          initialSection={settingsSection}
          onOpenAddons={() => {
            setShowSettings(false);
            openAddons();
          }}
        />
      )}

      {showHelp && (
        <HelpModal
          onClose={() => setShowHelp(false)}
          onOpenGuide={() => {
            setShowHelp(false);
            openGuide();
          }}
        />
      )}

      {showGuide && <GuideModal onClose={() => setShowGuide(false)} />}

      {showAddons && (
        <AddonsModal
          controller={addons}
          logsDir={appPaths?.logs_dir}
          onClose={() => {
            setShowAddons(false);
            // Quick app may have added a folder.
            void refreshProjects();
          }}
          openExternal={openExternal}
          openFolder={openFolder}
          stackRunning={allRunning}
          onStartStack={
            operationBusy ? undefined : () => void runStackCommand("start_all_services")
          }
          initialTab={addonsTarget.tab}
          initialProject={addonsTarget.project}
        />
      )}

      {doctorService && (
        <LogDoctorModal
          initialService={doctorService}
          services={serviceMap}
          appPaths={appPaths}
          onClose={() => setDoctorService(null)}
          onOpenSettings={() => {
            setDoctorService(null);
            // Log Doctor sends people to Settings for port conflicts.
            setSettingsSection("ports");
            setShowSettings(true);
          }}
          onStartPhp={() => {
            setDoctorService(null);
            runServiceCommand("start_service", ServiceType.PhpFpm);
          }}
        />
      )}
    </div>
  );
}
