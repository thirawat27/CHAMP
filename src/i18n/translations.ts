/**
 * Translations - ระบบภาษาไทยและอังกฤษ
 */

export type Language = "th" | "en";

export interface Translations {
  // Common
  loading: string;
  cancel: string;
  save: string;
  close: string;
  open: string;
  settings: string;
  help: string;
  error: string;
  success: string;
  info: string;
  back: string;
  installed: string;
  available: string;
  active: string;
  version: string;
  start: string;
  stop: string;
  restart: string;
  starting: string;
  stopping: string;
  restarting: string;
  running: string;
  stopped: string;

  // App
  appDescription: string;

  // Dashboard
  services: string;
  projects: string;
  logs: string;
  website: string;
  databaseTool: string;
  openWebsite: string;
  openDatabaseTool: string;
  openLogsFolder: string;
  network: string;
  phpUpdateTo: string;
  phpUpdateNow: string;
  phpUpdating: string;
  phpUpdated: string;
  manual: string;
  manualTitle: string;
  manualSearch: string;
  manualNoResults: string;
  manualContents: string;
  stack: string;
  requestPath: string;
  /** {service} is the service name. */
  showServiceCard: string;
  browser: string;
  shortcuts: string;
  databaseEngine: string;
  databaseManager: string;
  databaseManagerNote: string;
  switchingDatabase: string;
  databaseSwitched: string;
  failedToSwitchDatabase: string;
  switchingDatabaseTool: string;
  databaseToolSwitched: string;
  failedToSwitchDatabaseTool: string;
  agentActivityTitle: string;
  agentActivityDone: string;
  updateAvailableTitle: string;
  updateRestartNote: string;
  updateInstalling: string;
  updateInstall: string;
  updatePortableNote: string;
  updateDownloadPortable: string;
  updateLater: string;
  updatesTitle: string;
  updateCheck: string;
  updateChecking: string;
  updateCurrent: string;
  updateNotPublished: string;
  updateLastChecked: string;
  updateNeverChecked: string;
  updateReleaseNotes: string;
  updateFailed: string;
  autoCheckUpdates: string;
  agentConnectorTitle: string;
  agentConnectorDescription: string;
  agentConnectorEnable: string;
  agentConnectorRunning: string;
  agentConnectorStopped: string;
  agentConnectorReadOnly: string;
  agentConnectorReadOnlyHint: string;
  agentConnectorControlHint: string;
  agentConnectorPort: string;
  agentConnectorEndpoint: string;
  agentConnectorStep1: string;
  agentConnectorStep2: string;
  agentConnectorStep3: string;
  agentConnectorRunIn: string;
  agentConnectorPasteInto: string;
  agentConnectorDesktopHint: string;
  agentConnectorRestartHint: string;
  agentConnectorTest: string;
  agentConnectorTesting: string;
  agentConnectorTestOk: string;
  agentConnectorTestFailed: string;
  agentConnectorAdvanced: string;
  agentConnectorCopy: string;
  agentConnectorCopied: string;
  agentConnectorTokenHint: string;
  agentConnectorRegenerate: string;
  diagnose: string;
  logDoctor: string;
  logDoctorDescription: string;
  logDoctorReading: string;
  logDoctorRecheck: string;
  logDoctorNoMatch: string;
  logDoctorNoMatchHint: string;
  logDoctorNoLogs: string;
  logDoctorEvidence: string;
  logDoctorSteps: string;
  logDoctorLogLines: string;
  logDoctorKnownError: string;
  logDoctorAiMatch: string;
  logDoctorAiReady: string;
  logDoctorAiOff: string;
  logDoctorEnableAi: string;
  logDoctorDownloading: string;
  logDoctorRemoveAi: string;
  logDoctorAiTitle: string;
  logDoctorAiSettingsDescription: string;
  logDoctorAiNotInstalled: string;
  doctorActionOpenSettings: string;
  doctorActionOpenUrl: string;
  doctorActionStartPhp: string;
  doctorActionOpenMysqlData: string;
  doctorActionOpenPostgresqlData: string;
  httpsPreview: string;
  httpsTunnelDescription: string;
  httpsTunnelStart: string;
  httpsTunnelStop: string;
  httpsTunnelOpen: string;
  httpsTunnelCopy: string;
  httpsTunnelStarting: string;
  httpsTunnelStarted: string;
  httpsTunnelStopped: string;
  httpsTunnelWaitingForDomain: string;
  httpsTunnelValidating: string;
  httpsTunnelError: string;
  httpsTunnelDevOnly: string;
  httpsTunnelTokenLabel: string;
  httpsTunnelTokenHelp: string;
  httpsTunnelTokenGet: string;
  httpsTunnelTokenSave: string;
  httpsTunnelTokenSaved: string;
  httpsTunnelTokenChange: string;
  httpsStaticDomain: string;
  httpsStaticDomainHelp: string;
  httpsStaticDomainSave: string;
  httpsStaticDomainSaved: string;
  httpsStaticDomainChange: string;
  httpsStaticDomainSet: string;
  httpsStaticDomainShort: string;
  terminal: string;
  openConfigFolder: string;
  startAllServices: string;
  stopAllServices: string;
  restartAllServices: string;
  serviceStarted: string;
  serviceStopped: string;
  serviceRestarted: string;

  // Settings
  settingsTitle: string;
  settingsDescription: string;
  ports: string;
  port: string;
  httpPort: string;
  phpPort: string;
  mysqlPort: string;
  checkPorts: string;
  portAvailable: string;
  portInUse: string;
  phpVersions: string;
  phpVersion: string;
  activePhpRuntime: string;
  installSelected: string;
  switchPhp: string;
  working: string;
  startup: string;
  autoStartServices: string;
  autoStartDescription: string;
  soundEffects: string;
  enableSoundEffects: string;
  soundEffectsDescription: string;
  runtime: string;
  openRuntimeFolder: string;
  sourceRepository: string;
  stackStartingTitle: string;
  stackStartingMessage: string;
  stackStartedTitle: string;
  stackStartedMessage: string;
  stackRestartingTitle: string;
  stackRestartingMessage: string;
  stackRestartedTitle: string;
  stackRestartedMessage: string;
  stackStoppingTitle: string;
  stackStoppingMessage: string;
  stackStoppedTitle: string;
  stackStoppedMessage: string;
  serviceStartingTitle: string;
  serviceStartingMessage: string;
  serviceRestartingTitle: string;
  serviceRestartingMessage: string;
  serviceStoppingTitle: string;
  serviceStoppingMessage: string;
  dashboardRefreshingStatus: string;
  fallbackPortsUsed: string;
  commandFailed: string;
  openFolderFailed: string;
  openTerminalFailed: string;
  installedSuffix: string;
  installedVersionsLabel: string;
  settingsSaved: string;
  failedToLoadSettings: string;
  settingsSavedRestartFailed: string;
  failedToSaveSettings: string;
  phpVersionInstalled: string;
  activePhpChanged: string;
  failedToInstallPhpVersion: string;
  failedToSwitchPhpVersion: string;
  databaseUsedWhenStartingStack: string;
  runtimeCatalogUpdateFailed: string;
  ltsBadge: string;
  stableBadge: string;
  eolBadge: string;
  debugMenu: string;
  viewDownloadFolder: string;
  resetInstallation: string;
  resetInstallationConfirm: string;
  resetFailed: string;
  openDownloadFolderFailed: string;
  showFirstRunWizard: string;

  // Keyboard Shortcuts
  shortcutsTitle: string;
  shortcutStart: string;
  shortcutRestart: string;
  shortcutStop: string;
  shortcutWebsite: string;
  shortcutDatabase: string;
  shortcutProjects: string;
  shortcutLogs: string;
  shortcutSettings: string;
  shortcutHelp: string;
  quickAccess: string;

  // Notifications
  copiedToClipboard: string;
  copyFailed: string;

  // First Run Wizard
  welcome: string;
  downloading: string;
  extracting: string;
  installationComplete: string;
  wizardRuntimeOverview: string;
  wizardPackagesStep: string;
  wizardChooseVersions: string;
  wizardChecksStep: string;
  wizardSystemReadiness: string;
  wizardReviewStep: string;
  wizardKeepOrReplace: string;
  wizardInstallStep: string;
  wizardDownloadRuntime: string;
  wizardStackDescription: string;
  serviceDescriptionCaddy: string;
  serviceDescriptionPhp: string;
  serviceDescriptionMysql: string;
  serviceDescriptionPostgresql: string;
  shortcutGroupWindows: string;
  shortcutsAnyLayout: string;
  dataLocationPortable: string;
  dataLocationLocal: string;
  errorBoundaryTitle: string;
  errorBoundaryDetails: string;
  errorBoundaryReload: string;
  agentConnectorCopyToken: string;
  agentConnectorPromptHint: string;
  agentConnectorGroupCli: string;
  agentConnectorGroupIde: string;
  agentConnectorGroupDesktop: string;
  agentConnectorGroupGeneric: string;
  agentConnectorGenericHint: string;
  agentConnectorQwenMergeHint: string;
  wizardWelcomeBody: string;
  wizardUserSpaceRuntime: string;
  wizardUserSpaceRuntimeCopy: string;
  wizardDevFirstPorts: string;
  wizardDevFirstPortsCopy: string;
  wizardDatabaseToolReady: string;
  wizardDatabaseToolReadyCopy: string;
  wizardExistingDetected: string;
  wizardUseExisting: string;
  wizardDownloadFresh: string;
  wizardInstallRecommended: string;
  wizardRecommendedStack: string;
  wizardChooseMyself: string;
  wizardRetryLoad: string;
  wizardStartAndOpen: string;
  wizardReadUserManual: string;
  wizardPackageIntro: string;
  wizardDownloadAndInstall: string;
  wizardMissingSystemDependencies: string;
  wizardInstallCommand: string;
  wizardDependencyRetryCopy: string;
  wizardRetryCheck: string;
  wizardInstallationSummary: string;
  wizardKeepAndInstall: string;
  wizardInstallAll: string;
  wizardDownloadVerb: string;
  wizardExtractVerb: string;
  wizardAllComponents: string;
  wizardComponentCount: string;
  wizardPreparing: string;
  wizardRuntimeInstalled: string;
  wizardReadyToStartStack: string;
  wizardContinueToDashboard: string;
  wizardRecommended: string;
  wizardLoadingPackages: string;
  wizardFailedToLoadPackages: string;
  wizardDefault: string;
  wizardNote: string;
  wizardEolNote: string;

  // Errors
  unknownError: string;

  // Footer / Status
  addonsTitle: string;
  addonsDescription: string;
  addonsShort: string;
  addonRedisPurpose: string;
  addonMailpitPurpose: string;
  addonMeilisearchPurpose: string;
  addonOpenDashboard: string;
  addonInstall: string;
  addonUpdate: string;
  addonInstalling: string;
  addonStartWithStack: string;
  addonPort: string;
  addonSmtpPort: string;
  addonWebPort: string;
  addonOpenInbox: string;
  addonNotInstalled: string;
  addonSystemInstallHint: string;
  addonSystemSource: string;
  addonEnvTitle: string;
  addonCopyEnv: string;
  addonCopied: string;
  addonMailHint: string;
  addonMessages: string;
  addonManage: string;
  addonPortInvalid: string;
  addonOpenLog: string;
  shortcutAddons: string;
  shortcutMailInbox: string;
  addonSettingsSavedAtOnce: string;
  addonOpenWindow: string;
  addonCentrifugoPurpose: string;
  addonRustfsPurpose: string;
  addonRustfsHint: string;
  addonOpenAdmin: string;
  addonOpenConsole: string;
  addonOpenPage: string;
  addonCustomHelp: string;
  addonCustomAdd: string;
  addonCustomEdit: string;
  addonCustomPurpose: string;
  addonCustomMissing: string;
  addonCustomWarning: string;
  addonCustomId: string;
  addonIdTaken: string;
  addonCustomName: string;
  addonCustomCommand: string;
  addonCustomArgs: string;
  addonCustomArgsHelp: string;
  addonCustomWeb: string;
  envProject: string;
  envWholeStack: string;
  envFramework: string;
  envRecommended: string;
  envDetected: string;
  envPlainPhp: string;
  envNeedsComposer: string;
  envTarget: string;
  workersTitle: string;
  addonsTabServices: string;
  settingsGroupGeneral: string;
  settingsGroupPorts: string;
  settingsGroupDatabase: string;
  settingsGroupAi: string;
  projectDomainsTitle: string;
  projectDomainsToggle: string;
  projectDomainsOnHint: string;
  projectDomainsOffHint: string;
  workersHelp: string;
  workerAdd: string;
  workerEmpty: string;
  workerRemove: string;
  workerPickProject: string;
  workerCommand: string;
  workerCommandHelp: string;
  quickAppTab: string;
  quickAppHelp: string;
  quickAppName: string;
  quickAppNameHelp: string;
  quickAppNameTaken: string;
  quickAppTemplate: string;
  quickAppPackage: string;
  quickAppNeedsStack: string;
  quickAppCreateDb: string;
  quickAppComposerNote: string;
  quickAppCreate: string;
  quickAppCreating: string;
  quickAppDone: string;
  quickAppOpenSite: string;
  quickAppOpenFolder: string;
  quickAppTerminal: string;
  projectsNew: string;
  projectsEmpty: string;
  projectsFilter: string;
  projectsNoMatch: string;
  projectsPlainPhp: string;
  projectsStartFirst: string;
  projectOpenSite: string;
  projectOpenFolder: string;
  projectTerminal: string;
  projectConfig: string;
  backupsTab: string;
  backupsHelp: string;
  backupsNotRunning: string;
  backupDatabase: string;
  backupAllDatabases: string;
  backupNow: string;
  backupOpenFolder: string;
  backupEmpty: string;
  backupAutoBadge: string;
  backupRestore: string;
  backupRestoreTarget: string;
  backupRestoreWarning: string;
  backupConfirmRestore: string;
  backupRestored: string;
  backupSafetyCopy: string;
  backupSaved: string;
  backupDelete: string;
  backupDeleteWarning: string;
  backupConfirmDelete: string;
  backupOtherEngine: string;
  backupAutoToggle: string;
  backupInterval: string;
  backupKeep: string;
  backupLastAuto: string;
  backupNever: string;
  backupAutoFailed: string;
  xdebugToggle: string;
  xdebugHelp: string;
  xdebugUnavailable: string;
  settingsGroupPhpExtensions: string;
  phpExtensionsTitle: string;
  phpExtensionsHelp: string;
  phpExtensionsNone: string;
  phpExtensionsFilter: string;
  phpExtensionsDefault: string;
  phpExtensionsApplying: string;
  phpExtensionsUserIni: string;
  phpExtensionsGenerated: string;
}

const th: Translations = {
  // Common
  loading: "กำลังโหลด...",
  cancel: "ยกเลิก",
  save: "บันทึก",
  close: "ปิด",
  open: "เปิด",
  settings: "ตั้งค่า",
  help: "ช่วยเหลือ",
  error: "ข้อผิดพลาด",
  success: "สำเร็จ",
  info: "ข้อมูล",
  back: "ย้อนกลับ",
  installed: "ติดตั้งแล้ว",
  available: "พร้อมใช้งาน",
  active: "ใช้งานอยู่",
  version: "เวอร์ชัน",
  start: "เริ่ม",
  stop: "หยุด",
  restart: "รีสตาร์ท",
  starting: "กำลังเริ่ม...",
  stopping: "กำลังหยุด...",
  restarting: "กำลังรีสตาร์ท...",
  running: "กำลังทำงาน",
  stopped: "หยุดทำงาน",

  // App
  appDescription: "เว็บเซิร์ฟเวอร์สำหรับนักพัฒนา",

  // Dashboard
  services: "บริการ",
  projects: "โปรเจกต์",
  logs: "บันทึก",
  website: "เว็บไซต์",
  databaseTool: "เครื่องมือฐานข้อมูล",
  openWebsite: "เปิดเว็บไซต์",
  openDatabaseTool: "เปิดเครื่องมือฐานข้อมูล",
  openLogsFolder: "เปิดโฟลเดอร์ Log",
  network: "เครือข่าย",
  phpUpdateTo: "อัปเดตเป็น {version}",
  phpUpdateNow: "อัปเดต",
  phpUpdating: "กำลังอัปเดต PHP",
  phpUpdated: "อัปเดต PHP เป็น {version} แล้ว",
  manual: "คู่มือ",
  manualTitle: "คู่มือการใช้งาน CHAMP",
  manualSearch: "ค้นหาในคู่มือ",
  manualNoResults: "ไม่พบหัวข้อที่ตรงกับคำค้น",
  manualContents: "สารบัญ",
  stack: "stack",
  requestPath: "เส้นทาง request",
  showServiceCard: "ไปที่การ์ด {service}",
  browser: "เบราว์เซอร์",
  shortcuts: "ทางลัด",
  databaseEngine: "ฐานข้อมูล",
  databaseManager: "ตัวจัดการฐานข้อมูล",
  databaseManagerNote:
    "Adminer ใช้ได้ทั้ง MySQL และ PostgreSQL ส่วน phpMyAdmin ใช้ได้กับ MySQL เท่านั้น ทั้งสองตัวจะล็อกอินฐานข้อมูลในเครื่องให้อัตโนมัติ",
  switchingDatabase: "กำลังเปลี่ยนไปใช้ {name}",
  databaseSwitched: "ใช้ {name} เป็นฐานข้อมูลแล้ว",
  failedToSwitchDatabase: "เปลี่ยนไปใช้ {name} ไม่สำเร็จ",
  switchingDatabaseTool: "กำลังเปลี่ยนตัวจัดการเป็น {name}",
  databaseToolSwitched: "ใช้ {name} เป็นตัวจัดการฐานข้อมูลแล้ว",
  failedToSwitchDatabaseTool: "เปลี่ยนตัวจัดการเป็น {name} ไม่สำเร็จ",
  agentActivityTitle: "AI agent สั่งงาน CHAMP",
  agentActivityDone: "{action}: {target}",
  updateAvailableTitle: "CHAMP v{version} พร้อมติดตั้ง",
  updateRestartNote: "บริการทั้งหมดจะหยุดระหว่างที่ CHAMP รีสตาร์ท",
  updateInstalling: "กำลังดาวน์โหลดและติดตั้ง CHAMP จะรีสตาร์ทเอง",
  updateInstall: "ติดตั้งและรีสตาร์ท",
  updatePortableNote:
    "รุ่นพกพา: ดาวน์โหลดไฟล์ zip รุ่นพกพาใหม่ แล้วแทนที่ CHAMP.exe ในโฟลเดอร์เดิม โฟลเดอร์ data ยังอยู่ครบ",
  updateDownloadPortable: "ดาวน์โหลดรุ่นพกพา",
  updateLater: "ไว้ทีหลัง",
  updatesTitle: "อัปเดต",
  updateCheck: "ตรวจหาอัปเดต",
  updateChecking: "กำลังตรวจ...",
  updateCurrent: "คุณใช้เวอร์ชันล่าสุดแล้ว",
  updateNotPublished: "ยังไม่มีรุ่นที่เปิดให้อัปเดตอัตโนมัติบน GitHub",
  updateLastChecked: "ตรวจล่าสุด {time}",
  updateNeverChecked: "ยังไม่เคยตรวจหาอัปเดต",
  updateReleaseNotes: "มีอะไรใหม่",
  updateFailed: "อัปเดตไม่สำเร็จ",
  autoCheckUpdates: "ตรวจหาอัปเดตจาก GitHub วันละครั้งตอนเปิดโปรแกรม",
  agentConnectorTitle: "AI Agent Connector",
  agentConnectorDescription:
    "เปิด MCP server ในเครื่อง ให้ AI coding agent อย่าง Claude Code, Codex, Cursor หรือ VS Code รู้ค่าการเชื่อมต่อฐานข้อมูล อ่าน log ใช้ Log Doctor สร้างฐานข้อมูล สั่งเปิด/ปิดบริการ และเปิด HTTPS Preview ได้ ฟังเฉพาะ 127.0.0.1 และต้องใช้ token",
  agentConnectorEnable: "เปิด AI Agent Connector",
  agentConnectorRunning: "ทำงานอยู่",
  agentConnectorStopped: "ไม่ได้ทำงาน",
  agentConnectorReadOnly: "อ่านอย่างเดียว",
  agentConnectorReadOnlyHint:
    "agent ดูสถานะ log รายชื่อฐานข้อมูล และผลวิเคราะห์ได้ แต่เปลี่ยนแปลงอะไรไม่ได้ (เปิด/ปิดบริการ สร้างฐานข้อมูล HTTPS Preview)",
  agentConnectorControlHint:
    "agent เปิด/ปิด/รีสตาร์ทบริการ สร้างฐานข้อมูลใหม่ และเปิด/ปิด HTTPS Preview ได้ (ไม่ลบข้อมูล) ทุกครั้งที่สั่งจะมีแจ้งเตือนในหน้าหลัก",
  agentConnectorPort: "พอร์ต",
  agentConnectorEndpoint: "Endpoint",
  agentConnectorStep1: "1. เลือกโปรแกรม AI ที่ใช้",
  agentConnectorStep2: "2. คัดลอกไปใช้",
  agentConnectorStep3: "3. ทดสอบการเชื่อมต่อ",
  agentConnectorRunIn: "รันใน",
  agentConnectorPasteInto: "วางในไฟล์",
  agentConnectorDesktopHint:
    "Claude Desktop เชื่อมผ่าน mcp-remote จึงต้องติดตั้ง Node.js ก่อน ถ้าไฟล์มี mcpServers อยู่แล้ว ให้เพิ่มเฉพาะส่วน champ",
  agentConnectorRestartHint:
    'วางแล้วให้เปิดโปรแกรม AI ใหม่ (หรือเริ่ม session ใหม่) แล้วลองถาม เช่น "สร้างฐานข้อมูล my_app แล้วตั้งค่า .env ให้หน่อย"',
  agentConnectorTest: "ทดสอบการเชื่อมต่อ",
  agentConnectorTesting: "กำลังทดสอบ...",
  agentConnectorTestOk: "เชื่อมต่อได้ agent จะเห็น {count} tools",
  agentConnectorTestFailed: "เชื่อมต่อไม่ได้",
  agentConnectorAdvanced: "ขั้นสูง: พอร์ต endpoint และ token",
  agentConnectorCopy: "คัดลอก",
  agentConnectorCopied: "คัดลอกแล้ว",
  agentConnectorTokenHint: "คำสั่งที่คัดลอกมี token ลับอยู่ อย่าแชร์ ถ้าหลุดให้สร้าง token ใหม่",
  agentConnectorRegenerate: "สร้าง token ใหม่",
  diagnose: "วิเคราะห์",
  logDoctor: "Log Doctor",
  logDoctorDescription: "อ่าน log ของบริการ แล้วบอกสาเหตุที่น่าจะเป็นพร้อมวิธีแก้",
  logDoctorReading: "กำลังอ่าน log...",
  logDoctorRecheck: "ตรวจอีกครั้ง",
  logDoctorNoMatch: "ยังไม่พบสาเหตุที่รู้จัก",
  logDoctorNoMatchHint: "บรรทัดด้านล่างคือคำเตือนล่าสุดใน log เปิดโฟลเดอร์ Log เพื่อดูไฟล์เต็ม",
  logDoctorNoLogs: "ยังไม่มี log ของบริการนี้ ลอง Start บริการก่อนแล้วตรวจอีกครั้ง",
  logDoctorEvidence: "บรรทัด log ที่ตรงกัน",
  logDoctorSteps: "วิธีแก้",
  logDoctorLogLines: "บรรทัด log ล่าสุด",
  logDoctorKnownError: "error ที่รู้จัก",
  logDoctorAiMatch: "AI วิเคราะห์",
  logDoctorAiReady: "โมเดล AI {name} ({params} พารามิเตอร์) พร้อมใช้ ทำงานออฟไลน์ในเครื่อง",
  logDoctorAiOff: "โหมด error ที่รู้จัก เปิด AI ออฟไลน์เพื่อให้เข้าใจข้อความ error ที่เขียนต่างออกไปด้วย",
  logDoctorEnableAi: "เปิดใช้ AI ({size})",
  logDoctorDownloading: "กำลังดาวน์โหลดโมเดล AI {percent}%",
  logDoctorRemoveAi: "ลบโมเดล AI",
  logDoctorAiTitle: "Log Doctor AI",
  logDoctorAiSettingsDescription:
    "โมเดลขนาดเล็กแบบออฟไลน์ (~8M พารามิเตอร์) ช่วยให้ Log Doctor เข้าใจข้อความ error ได้ดีขึ้น ไม่มีข้อมูลถูกส่งออกจากเครื่อง ถ้าไม่ติดตั้ง Log Doctor ยังตรวจ error ที่รู้จักได้ตามปกติ",
  logDoctorAiNotInstalled: "ยังไม่ติดตั้ง",
  doctorActionOpenSettings: "เปิด Settings",
  doctorActionOpenUrl: "เปิดหน้าดาวน์โหลด",
  doctorActionStartPhp: "Start PHP-FPM",
  doctorActionOpenMysqlData: "เปิดโฟลเดอร์ข้อมูล MySQL",
  doctorActionOpenPostgresqlData: "เปิดโฟลเดอร์ข้อมูล PostgreSQL",
  httpsPreview: "พรีวิว HTTPS",
  httpsTunnelDescription: "สร้างลิงก์ HTTPS สาธารณะอัตโนมัติผ่าน ngrok สำหรับทดสอบและแชร์งานชั่วคราว",
  httpsTunnelStart: "เริ่ม HTTPS",
  httpsTunnelStop: "หยุด HTTPS",
  httpsTunnelOpen: "เปิดลิงก์ HTTPS",
  httpsTunnelCopy: "คัดลอก",
  httpsTunnelStarting: "กำลังสร้าง HTTPS tunnel",
  httpsTunnelStarted: "สร้าง HTTPS tunnel แล้ว",
  httpsTunnelStopped: "หยุด HTTPS tunnel แล้ว",
  httpsTunnelWaitingForDomain: "กำลังรอโดเมนฟรีจาก ngrok...",
  httpsTunnelValidating: "ได้โดเมนแล้ว กำลังตรวจสอบ DNS และ HTTPS ให้พร้อมใช้งาน...",
  httpsTunnelError: "HTTPS tunnel ล้มเหลว",
  httpsTunnelDevOnly: "ลิงก์นี้เหมาะสำหรับทดสอบและพัฒนาเท่านั้น",
  httpsTunnelTokenLabel: "ngrok authtoken",
  httpsTunnelTokenHelp: "ngrok ต้องใช้ authtoken ฟรีจากบัญชี ngrok ใส่ครั้งเดียว CHAMP จะจำไว้ให้",
  httpsTunnelTokenGet: "รับ authtoken",
  httpsTunnelTokenSave: "บันทึก",
  httpsTunnelTokenSaved: "บันทึก ngrok authtoken แล้ว",
  httpsTunnelTokenChange: "เปลี่ยน authtoken",
  httpsStaticDomain: "โดเมนคงที่ (ไม่บังคับ)",
  httpsStaticDomainHelp:
    "โดเมน reserved จากบัญชี ngrok ของคุณ — CHAMP จะเปิด tunnel ที่โดเมนนี้ทุกครั้งแทนโดเมนสุ่ม ว่างไว้ = โดเมนสุ่ม",
  httpsStaticDomainSave: "บันทึกโดเมน",
  httpsStaticDomainSaved: "บันทึกโดเมนคงที่แล้ว",
  httpsStaticDomainChange: "เปลี่ยนโดเมน",
  httpsStaticDomainSet: "ตั้งโดเมนคงที่",
  httpsStaticDomainShort: "โดเมนคงที่",
  terminal: "เทอร์มินัล",
  openConfigFolder: "เปิดโฟลเดอร์ config",
  startAllServices: "เริ่มบริการทั้งหมด",
  stopAllServices: "หยุดบริการทั้งหมด",
  restartAllServices: "รีสตาร์ทเว็บเซิร์ฟเวอร์และ PHP (ฐานข้อมูลทำงานต่อ)",
  serviceStarted: "เริ่มบริการแล้ว",
  serviceStopped: "หยุดบริการแล้ว",
  serviceRestarted: "รีสตาร์ทบริการแล้ว",

  // Settings
  settingsTitle: "การตั้งค่า",
  settingsDescription: "พอร์ต เวอร์ชัน PHP เครื่องมือฐานข้อมูล บริการเสริม Log Doctor และการเริ่มต้น",
  ports: "พอร์ต",
  port: "พอร์ต",
  httpPort: "HTTP",
  phpPort: "PHP FastCGI",
  mysqlPort: "MySQL",
  checkPorts: "ตรวจสอบพอร์ต",
  portAvailable: "พร้อมใช้งาน",
  portInUse: "กำลังใช้งาน",
  phpVersions: "เวอร์ชัน PHP",
  phpVersion: "เวอร์ชัน PHP",
  activePhpRuntime: "PHP ที่ใช้งานอยู่",
  installSelected: "ติดตั้งที่เลือก",
  switchPhp: "สลับ PHP",
  working: "กำลังทำงาน...",
  startup: "การเริ่มต้น",
  autoStartServices: "เริ่มบริการอัตโนมัติ",
  autoStartDescription: "เริ่มบริการทั้งหมดเมื่อเปิด CHAMP",
  soundEffects: "เสียงเอฟเฟกต์",
  enableSoundEffects: "เปิดใช้งานเสียงเอฟเฟกต์",
  soundEffectsDescription: "เล่นเสียงเมื่อกดปุ่มและดำเนินการต่างๆ",
  runtime: "รันไทม์",
  openRuntimeFolder: "เปิดโฟลเดอร์รันไทม์",
  sourceRepository: "ซอร์สโค้ดบน GitHub",
  stackStartingTitle: "กำลังเริ่มสแต็ก",
  stackStartingMessage: "CHAMP กำลังเริ่มสแต็กที่เลือก อาจใช้เวลาสักครู่",
  stackStartedTitle: "เริ่มสแต็กแล้ว",
  stackStartedMessage: "เปิดเว็บไซต์ได้เลย หรือกด “โปรเจกต์ใหม่” เพื่อเริ่มงานใหม่",
  stackRestartingTitle: "กำลังรีสตาร์ทสแต็ก",
  stackRestartingMessage: "Caddy และ PHP กำลังเริ่มใหม่ ฐานข้อมูลทำงานต่อ แดชบอร์ดจะอัปเดตอัตโนมัติ",
  stackRestartedTitle: "รีสตาร์ทสแต็กแล้ว",
  stackRestartedMessage: "คำสั่งรีสตาร์ททำงานเสร็จแล้ว กำลังรีเฟรชสถานะ",
  stackStoppingTitle: "กำลังหยุดสแต็ก",
  stackStoppingMessage: "บริการกำลังปิดตัว อาจใช้เวลาสักครู่",
  stackStoppedTitle: "หยุดสแต็กแล้ว",
  stackStoppedMessage: "ส่งคำสั่งหยุดไปยังบริการทั้งหมดแล้ว",
  serviceStartingTitle: "กำลังเริ่มบริการ",
  serviceStartingMessage: "บริการกำลังเริ่ม สถานะจะอัปเดตอัตโนมัติ",
  serviceRestartingTitle: "กำลังรีสตาร์ทบริการ",
  serviceRestartingMessage: "บริการกำลังรีสตาร์ท สถานะจะอัปเดตอัตโนมัติ",
  serviceStoppingTitle: "กำลังหยุดบริการ",
  serviceStoppingMessage: "บริการกำลังหยุด สถานะจะอัปเดตอัตโนมัติ",
  dashboardRefreshingStatus: "แดชบอร์ดกำลังรีเฟรชสถานะบริการ",
  fallbackPortsUsed: "ใช้พอร์ตสำรอง: {ports}",
  commandFailed: "คำสั่งล้มเหลว",
  openFolderFailed: "เปิดโฟลเดอร์ไม่สำเร็จ",
  openTerminalFailed: "เปิดเทอร์มินัลไม่สำเร็จ",
  installedSuffix: "ติดตั้งแล้ว",
  installedVersionsLabel: "เวอร์ชันที่ติดตั้ง",
  settingsSaved: "บันทึกการตั้งค่าแล้ว",
  failedToLoadSettings: "โหลดการตั้งค่าไม่สำเร็จ",
  settingsSavedRestartFailed: "บันทึกการตั้งค่าแล้ว แต่เริ่มบริการใหม่ไม่สำเร็จ",
  failedToSaveSettings: "บันทึกการตั้งค่าไม่สำเร็จ",
  phpVersionInstalled: "ติดตั้งเวอร์ชัน PHP แล้ว",
  activePhpChanged: "เปลี่ยน PHP ที่ใช้งานอยู่แล้ว",
  failedToInstallPhpVersion: "ติดตั้งเวอร์ชัน PHP ไม่สำเร็จ",
  failedToSwitchPhpVersion: "สลับเวอร์ชัน PHP ไม่สำเร็จ",
  databaseUsedWhenStartingStack: "จะใช้ {name} เมื่อเริ่มสแต็กหลัก",
  runtimeCatalogUpdateFailed: "ตรวจสอบเวอร์ชันรันไทม์ล่าสุดไม่สำเร็จ ใช้รายการในเครื่องแทน",
  ltsBadge: "LTS",
  stableBadge: "Stable",
  eolBadge: "EOL",
  debugMenu: "เมนูดีบัก",
  viewDownloadFolder: "เปิดโฟลเดอร์ดาวน์โหลด",
  resetInstallation: "รีเซ็ตการติดตั้ง",
  resetInstallationConfirm: "รีเซ็ตการติดตั้งหรือไม่ การทำงานนี้จะหยุดบริการทั้งหมดและลบไฟล์รันไทม์",
  resetFailed: "รีเซ็ตไม่สำเร็จ",
  openDownloadFolderFailed: "เปิดโฟลเดอร์ดาวน์โหลดไม่สำเร็จ",
  showFirstRunWizard: "แสดงตัวช่วยติดตั้งครั้งแรก",

  // Keyboard Shortcuts
  shortcutsTitle: "คีย์ลัดแป้นพิมพ์",
  shortcutStart: "เริ่มบริการทั้งหมด",
  shortcutRestart: "รีสตาร์ทเว็บเซิร์ฟเวอร์และ PHP",
  shortcutStop: "หยุดบริการทั้งหมด",
  shortcutWebsite: "เปิดเว็บไซต์ (localhost)",
  shortcutDatabase: "เปิดเครื่องมือฐานข้อมูล",
  shortcutProjects: "เปิดโฟลเดอร์โปรเจกต์",
  shortcutLogs: "เปิดโฟลเดอร์บันทึก",
  shortcutSettings: "เปิด/ปิดการตั้งค่า",
  shortcutHelp: "แสดงคีย์ลัด",
  quickAccess: "เปิดใช้งานด่วน",

  // Notifications
  copiedToClipboard: "คัดลอกไปยังคลิปบอร์ดแล้ว",
  copyFailed: "ไม่สามารถคัดลอกได้",

  // First Run Wizard
  welcome: "ยินดีต้อนรับ",
  downloading: "กำลังดาวน์โหลด",
  extracting: "กำลังแตกไฟล์",
  installationComplete: "การติดตั้งเสร็จสมบูรณ์",
  wizardRuntimeOverview: "ภาพรวมรันไทม์",
  wizardPackagesStep: "แพ็กเกจ",
  wizardChooseVersions: "เลือกเวอร์ชัน",
  wizardChecksStep: "ตรวจสอบ",
  wizardSystemReadiness: "ความพร้อมของระบบ",
  wizardReviewStep: "ตรวจทาน",
  wizardKeepOrReplace: "ใช้ของเดิมหรือแทนที่",
  wizardInstallStep: "ติดตั้ง",
  wizardDownloadRuntime: "ดาวน์โหลดรันไทม์",
  wizardStackDescription: "Caddy + HTTP(S) + phpMyAdmin/Adminer + MySQL/PostgreSQL + PHP",
  serviceDescriptionCaddy: "เว็บเซิร์ฟเวอร์",
  serviceDescriptionPhp: "รันไทม์ PHP",
  serviceDescriptionMysql: "เซิร์ฟเวอร์ฐานข้อมูล",
  serviceDescriptionPostgresql: "เซิร์ฟเวอร์ PostgreSQL",
  shortcutGroupWindows: "หน้าต่าง",
  shortcutsAnyLayout: "คีย์ลัดทำงานได้ทุกภาษาของแป้นพิมพ์ (ไทย, อังกฤษ ฯลฯ)",
  dataLocationPortable: "พกพา",
  dataLocationLocal: "ในเครื่อง",
  errorBoundaryTitle: "เกิดข้อผิดพลาดบางอย่าง",
  errorBoundaryDetails: "รายละเอียดข้อผิดพลาด",
  errorBoundaryReload: "โหลดแอปใหม่",
  agentConnectorCopyToken: "คัดลอก token",
  agentConnectorPromptHint: "VS Code จะถาม token ตอนเชื่อมต่อครั้งแรก จึงไม่มี token อยู่ในไฟล์นี้",
  agentConnectorGroupCli: "CLI / Terminal",
  agentConnectorGroupIde: "IDE / Editor",
  agentConnectorGroupDesktop: "แอป Desktop",
  agentConnectorGroupGeneric: "อื่นๆ (JSON ทั่วไป)",
  agentConnectorGenericHint:
    "JSON มาตรฐานสำหรับโปรแกรมอื่นที่รองรับ MCP แบบ Streamable HTTP — วางในไฟล์ config ของโปรแกรมนั้น",
  agentConnectorQwenMergeHint:
    "รวมคีย์ mcpServers นี้เข้ากับ ~/.qwen/settings.json เดิม อย่าแทนที่ทั้งไฟล์ — ใช้ได้ทั้ง Qwen Code CLI และ Desktop โดยไม่ต้องมีคำสั่ง qwen บน PATH (รีสตาร์ตแอปหลังวาง)",
  wizardWelcomeBody:
    "CHAMP ติดตั้งทุกอย่างที่ใช้ทำเว็บ PHP ให้ในครั้งเดียว ได้แก่ เว็บเซิร์ฟเวอร์ PHP ฐานข้อมูล และหน้าจัดการฐานข้อมูล ทั้งหมดอยู่ในโฟลเดอร์ของคุณและไม่แตะไฟล์ระบบ",
  wizardUserSpaceRuntime: "รันไทม์ในพื้นที่ผู้ใช้",
  wizardUserSpaceRuntimeCopy: "ไม่ต้องใช้สิทธิ์แอดมินเพื่อเขียน config ที่สร้างขึ้น",
  wizardDevFirstPorts: "พอร์ตสำหรับนักพัฒนา",
  wizardDevFirstPortsCopy: "HTTP 8080, PHP 9000, MySQL 3306 หรือ PostgreSQL 5432",
  wizardDatabaseToolReady: "พร้อมใช้ phpMyAdmin",
  wizardDatabaseToolReadyCopy: "เครื่องมือฐานข้อมูลเปิดที่ /phpmyadmin เป็นค่าเริ่มต้น",
  wizardExistingDetected: "พบการติดตั้งเดิม",
  wizardUseExisting: "ใช้ของเดิม",
  wizardDownloadFresh: "ดาวน์โหลดใหม่",
  wizardInstallRecommended: "ติดตั้งชุดแนะนำ",
  wizardRecommendedStack: "ชุดแนะนำ:",
  wizardChooseMyself: "เลือกเวอร์ชันเอง",
  wizardRetryLoad: "ลองใหม่",
  wizardStartAndOpen: "เริ่มใช้งานเลย",
  wizardReadUserManual: "อ่านคู่มือผู้ใช้",
  wizardPackageIntro: "เลือกเวอร์ชันของ PHP, เครื่องมือฐานข้อมูล และฐานข้อมูลหลักของเครื่องมือนั้น",
  wizardDownloadAndInstall: "ดาวน์โหลดและติดตั้ง",
  wizardMissingSystemDependencies: "ขาด dependency ของระบบ",
  wizardInstallCommand: "คำสั่งติดตั้งสำหรับดิสโทรของคุณ:",
  wizardDependencyRetryCopy: 'หลังติดตั้ง dependency แล้ว ให้กด "ตรวจสอบอีกครั้ง" เพื่อดำเนินการต่อ',
  wizardRetryCheck: "ตรวจสอบอีกครั้ง",
  wizardInstallationSummary: "สรุปการติดตั้ง:",
  wizardKeepAndInstall: "เก็บไว้และติดตั้ง",
  wizardInstallAll: "ติดตั้งทั้งหมด",
  wizardDownloadVerb: "ดาวน์โหลด",
  wizardExtractVerb: "แตกไฟล์",
  wizardAllComponents: "ทุกส่วนประกอบ",
  wizardComponentCount: "ทั้งหมด {count} รายการ",
  wizardPreparing: "กำลังเตรียม...",
  wizardRuntimeInstalled: "ติดตั้งรันไทม์แล้ว",
  wizardReadyToStartStack: "CHAMP พร้อมเริ่มสแต็กเว็บในเครื่องแล้ว",
  wizardContinueToDashboard: "ไปที่แดชบอร์ด",
  wizardRecommended: "แนะนำ",
  wizardLoadingPackages: "กำลังโหลดแพ็กเกจที่มี...",
  wizardFailedToLoadPackages: "ไม่สามารถโหลดแพ็กเกจที่มีได้",
  wizardDefault: "ค่าเริ่มต้น",
  wizardNote: "หมายเหตุ",
  wizardEolNote:
    "เวอร์ชัน EOL ไม่ได้รับการซัพพอร์ตและอาจมีช่องโหว่ด้านความปลอดภัย PHP 5.5-7.3 ใช้ได้เฉพาะบน Windows",

  // Errors
  unknownError: "ข้อผิดพลาดที่ไม่รู้จัก",

  // Footer / Status
  addonsTitle: "บริการเสริม",
  addonsDescription:
    "แคช คิว กล่องดักอีเมลทดสอบ ระบบค้นหา เรียลไทม์ และที่เก็บไฟล์แบบ S3 ใช้ได้กับทุกเฟรมเวิร์ก ทำงานเฉพาะในเครื่อง (127.0.0.1) ตัวที่เปิดใช้จะเริ่ม/หยุดพร้อมสแต็ก",
  addonsShort: "บริการเสริม",
  addonRedisPurpose: "แคช คิว และเซสชัน",
  addonMailpitPurpose: "ดักอีเมลทดสอบ ไม่ส่งออกจริง",
  addonMeilisearchPurpose: "ค้นหาข้อความแบบเร็ว พิมพ์ผิดก็ยังเจอ",
  addonOpenDashboard: "เปิดหน้าทดลองค้นหา",
  addonInstall: "ติดตั้ง",
  addonUpdate: "อัปเดตเป็น",
  addonInstalling: "กำลังติดตั้ง",
  addonStartWithStack: "เริ่มพร้อมสแต็ก",
  addonPort: "พอร์ต",
  addonSmtpPort: "พอร์ต SMTP",
  addonWebPort: "พอร์ตหน้าเว็บ",
  addonOpenInbox: "เปิดกล่องจดหมาย",
  addonNotInstalled: "ยังไม่ได้ติดตั้ง",
  addonSystemInstallHint: "CHAMP ดาวน์โหลดตัวนี้ให้ระบบนี้ไม่ได้ ติดตั้งด้วยคำสั่ง:",
  addonSystemSource: "ใช้ตัวที่ติดตั้งในระบบ",
  addonEnvTitle: "ค่าตั้งค่าสำหรับโปรเจกต์",
  addonCopyEnv: "คัดลอก",
  addonCopied: "คัดลอกแล้ว",
  addonMailHint: "เมื่อเปิด Mailpit ฟังก์ชัน mail() ของ PHP จะส่งเข้า Mailpit อัตโนมัติ",
  addonMessages: "ฉบับ",
  addonManage: "จัดการ",
  addonPortInvalid: "ใช้พอร์ต 1024 ถึง 65535",
  addonOpenLog: "เปิดโฟลเดอร์ log",
  shortcutAddons: "บริการเสริม ค่าตั้งค่าโปรเจกต์ และงานเบื้องหลัง",
  shortcutMailInbox: "เปิดกล่องจดหมาย Mailpit",
  addonSettingsSavedAtOnce: "การเปลี่ยนแปลงในส่วนนี้บันทึกทันที ไม่ต้องกด บันทึก",
  addonOpenWindow: "เปิดหน้าต่างบริการเสริม (ค่าตั้งค่าและงานเบื้องหลัง)",
  addonCentrifugoPurpose: "เรียลไทม์ผ่าน WebSocket แจ้งเตือนสด แชต",
  addonRustfsPurpose: "ที่เก็บไฟล์แบบ S3 สำหรับอัปโหลดไฟล์",
  addonRustfsHint:
    "เข้าคอนโซลด้วย rustfsadmin / rustfsadmin แล้วสร้าง bucket ก่อนใช้งาน (ใช้ได้เฉพาะในเครื่อง)",
  addonOpenAdmin: "เปิดหน้าผู้ดูแล",
  addonOpenConsole: "เปิดคอนโซล",
  addonOpenPage: "เปิดหน้าเว็บ",
  addonCustomHelp:
    "เพิ่มบริการที่ใช้โปรแกรมของคุณเอง เช่น Valkey หรือ Redis เวอร์ชันอื่น CHAMP จะเปิด/ปิดพร้อมสแต็กและรอพอร์ตให้",
  addonCustomAdd: "เพิ่มบริการ",
  addonCustomEdit: "แก้ไข",
  addonCustomPurpose: "ผู้ใช้ดูแลเอง",
  addonCustomMissing: "ไม่พบโปรแกรม",
  addonCustomWarning:
    "CHAMP ไม่ได้ดาวน์โหลดหรือตรวจสอบโปรแกรมนี้ ใช้เฉพาะโปรแกรมที่คุณเชื่อถือ และตั้งให้ฟังที่ 127.0.0.1",
  addonCustomId: "รหัส (a-z, 0-9, -)",
  addonIdTaken: "มีรหัสนี้แล้ว",
  addonCustomName: "ชื่อ",
  addonCustomCommand: "ตำแหน่งโปรแกรม (เต็ม)",
  addonCustomArgs: "อาร์กิวเมนต์",
  addonCustomArgsHelp: "{port} และ {data_dir} จะถูกแทนที่ตอนเริ่ม ใช้เครื่องหมายคำพูดครอบคำที่มีช่องว่าง",
  addonCustomWeb: "พอร์ตนี้เปิดหน้าเว็บได้",
  envProject: "โปรเจกต์",
  envWholeStack: "ทั้งสแต็ก (ไม่ระบุโปรเจกต์)",
  envFramework: "เฟรมเวิร์ก",
  envRecommended: "แนะนำ",
  envDetected: "ตรวจพบ:",
  envPlainPhp: "PHP ทั่วไป (ไม่พบเฟรมเวิร์ก)",
  envNeedsComposer: "ยังไม่ได้รัน composer install",
  envTarget: "ใส่ใน",
  workersTitle: "งานเบื้องหลังของโปรเจกต์",
  addonsTabServices: "บริการ",
  settingsGroupGeneral: "ทั่วไป",
  settingsGroupPorts: "พอร์ต",
  settingsGroupDatabase: "ฐานข้อมูล",
  settingsGroupAi: "AI และ Log Doctor",
  projectDomainsTitle: "โดเมนโปรเจกต์",
  projectDomainsToggle: "เปิดแต่ละโปรเจกต์ที่ <ชื่อโฟลเดอร์>.localhost",
  projectDomainsOnHint:
    "ทุกโฟลเดอร์เปิดได้ทั้ง http://localhost:{port}/<ชื่อโฟลเดอร์>/ และ http://<ชื่อโฟลเดอร์>.localhost ซึ่งใช้พอร์ต 80 ถ้าว่างตอนเว็บเซิร์ฟเวอร์เริ่ม (ไม่งั้น :{port}) ใช้ public/ เป็นรากเว็บถ้ามี ปิดได้ถ้าแอปของคุณทำงานผิดเมื่ออยู่ที่รากโดเมน",
  projectDomainsOffHint:
    "ปิดอยู่: โปรเจกต์เปิดได้ที่ http://localhost:{port}/<ชื่อโฟลเดอร์>/ เท่านั้น กด บันทึก แล้ว CHAMP จะรีสตาร์ตเว็บเซิร์ฟเวอร์ให้",
  workersHelp:
    "คำสั่ง PHP ที่ทำงานค้างไว้ เช่น queue worker รันด้วย PHP ของ CHAMP ในโฟลเดอร์โปรเจกต์ และหยุดพร้อมสแต็ก",
  workerAdd: "เพิ่มงาน",
  workerEmpty: "ยังไม่มีงานเบื้องหลัง",
  workerRemove: "ลบ",
  workerPickProject: "เลือกโปรเจกต์",
  workerCommand: "คำสั่งต่อจาก php",
  workerCommandHelp:
    "คำแรกต้องเป็นไฟล์ในโปรเจกต์ เช่น artisan queue:work หรือ bin/console messenger:consume",
  quickAppTab: "โปรเจกต์ใหม่",
  quickAppHelp: "สร้างโฟลเดอร์โปรเจกต์ PHP จากแม่แบบในขั้นเดียว แล้วเปิดได้ทันทีที่ http://<ชื่อ>.localhost",
  quickAppName: "ชื่อโปรเจกต์",
  quickAppNameHelp: "ตัวพิมพ์เล็ก ตัวเลข หรือขีด - ขึ้นต้นด้วยตัวอักษร เช่น my-shop",
  quickAppNameTaken: "มีโฟลเดอร์ชื่อนี้อยู่แล้ว",
  quickAppTemplate: "แม่แบบ",
  quickAppPackage: "แพ็กเกจ Composer (vendor/package)",
  quickAppNeedsStack: "บริการยังไม่ทำงาน เริ่มก่อนเพื่อสร้างฐานข้อมูลและเปิดเว็บใหม่ได้ทันที",
  quickAppCreateDb: "สร้างฐานข้อมูลชื่อเดียวกันและใส่ค่าการเชื่อมต่อให้",
  quickAppComposerNote:
    "แม่แบบ Composer ต้องใช้อินเทอร์เน็ต ครั้งแรก CHAMP จะดาวน์โหลด Composer และตรวจ SHA-256 ให้ หลังจากนั้นพิมพ์ composer ในเทอร์มินัลของ CHAMP ได้",
  quickAppCreate: "สร้างโปรเจกต์",
  quickAppCreating: "กำลังสร้าง...",
  quickAppDone: "สร้างโปรเจกต์เรียบร้อย",
  quickAppOpenSite: "เปิดเว็บ",
  quickAppOpenFolder: "เปิดโฟลเดอร์",
  quickAppTerminal: "เปิดเทอร์มินัล",
  projectsNew: "โปรเจกต์ใหม่",
  projectsEmpty: "ยังไม่มีโปรเจกต์ กด โปรเจกต์ใหม่ เพื่อสร้างจากแม่แบบ หรือวางโฟลเดอร์ลงในโฟลเดอร์ projects",
  projectsFilter: "ค้นหาโปรเจกต์",
  projectsNoMatch: "ไม่พบโปรเจกต์ที่ตรงกัน",
  projectsPlainPhp: "PHP",
  projectsStartFirst: "เริ่มสแต็กก่อนจึงจะเปิดเว็บได้",
  projectOpenSite: "เปิดเว็บ",
  projectOpenFolder: "เปิดโฟลเดอร์",
  projectTerminal: "เทอร์มินัลในโปรเจกต์นี้",
  projectConfig: "ค่าตั้งค่าสำหรับโปรเจกต์นี้",
  backupsTab: "สำรองฐานข้อมูล",
  backupsHelp:
    "ไฟล์ SQL ของฐานข้อมูลที่กำลังทำงาน เก็บในโฟลเดอร์ backups ของ CHAMP ไฟล์ที่คุณสำรองเองจะไม่ถูกลบอัตโนมัติ",
  backupsNotRunning: "เริ่มสแต็กก่อน จึงจะสำรองหรือกู้คืนได้",
  backupDatabase: "ฐานข้อมูล",
  backupAllDatabases: "ทุกฐานข้อมูล",
  backupNow: "สำรองตอนนี้",
  backupOpenFolder: "เปิดโฟลเดอร์สำรอง",
  backupEmpty: "ยังไม่มีไฟล์สำรอง",
  backupAutoBadge: "อัตโนมัติ",
  backupRestore: "กู้คืน",
  backupRestoreTarget: "กู้คืนลงฐานข้อมูล",
  backupRestoreWarning: "ข้อมูลในฐานข้อมูลปลายทางจะถูกเขียนทับ ถ้ามีอยู่แล้ว CHAMP จะสำรองข้อมูลเดิมไว้ให้ก่อน",
  backupConfirmRestore: "ยืนยันกู้คืน",
  backupRestored: "กู้คืนเรียบร้อยลงฐานข้อมูล",
  backupSafetyCopy: "สำรองข้อมูลเดิมไว้ที่",
  backupSaved: "สำรองแล้ว",
  backupDelete: "ลบ",
  backupDeleteWarning: "ลบไฟล์นี้ถาวร กู้กลับไม่ได้",
  backupConfirmDelete: "ยืนยันลบ",
  backupOtherEngine: "ไฟล์นี้ทำจากฐานข้อมูลอีกชนิด สลับฐานข้อมูลใน ตั้งค่า ก่อนกู้คืน",
  backupAutoToggle: "สำรองทุกฐานข้อมูลอัตโนมัติขณะที่ฐานข้อมูลทำงาน",
  backupInterval: "ทุกกี่ชั่วโมง",
  backupKeep: "เก็บไว้ต่อฐานข้อมูล",
  backupLastAuto: "ครั้งล่าสุด",
  backupNever: "ยังไม่เคย",
  backupAutoFailed: "สำรองอัตโนมัติครั้งล่าสุดไม่สำเร็จบางส่วน",
  xdebugToggle: "เปิด Xdebug (ดีบักทีละขั้น)",
  xdebugHelp: "เชื่อมต่อเฉพาะเมื่อเรียกด้วย XDEBUG_TRIGGER หรือส่วนขยายเบราว์เซอร์ ให้ IDE ฟังที่พอร์ต {port}",
  xdebugUnavailable:
    "ยังไม่มี Xdebug: ดาวน์โหลดไฟล์ที่ตรงกับ PHP ตัวนี้ (เวอร์ชัน, TS/NTS, x64) จาก xdebug.org/download แล้ววางในโฟลเดอร์นี้ (PHP ของ CHAMP บน macOS/Linux โหลด Xdebug ไม่ได้)",
  settingsGroupPhpExtensions: "ส่วนขยาย PHP",
  phpExtensionsTitle: "ส่วนขยาย PHP",
  phpExtensionsHelp:
    "เปิดหรือปิดส่วนขยายของ PHP เวอร์ชันที่ใช้อยู่ บันทึกทันทีแยกตามเวอร์ชัน แล้ว CHAMP รีสตาร์ต PHP ให้เอง ใช้ทั้งกับเว็บไซต์ (PHP-FPM) และคำสั่ง php / composer",
  phpExtensionsNone: "PHP ตัวนี้ไม่มีไฟล์ส่วนขยายแยก (บิลด์แบบ static บน macOS/Linux) ส่วนขยายถูกรวมมาในตัวแล้ว",
  phpExtensionsFilter: "ค้นหาส่วนขยาย",
  phpExtensionsDefault: "ค่าเริ่มต้น",
  phpExtensionsApplying: "กำลังบันทึกและรีสตาร์ต PHP...",
  phpExtensionsUserIni: "ค่า php.ini ของคุณเอง (เช่น memory_limit) ใส่ในไฟล์นี้ CHAMP ไม่เขียนทับ:",
  phpExtensionsGenerated: "ไฟล์ที่ CHAMP สร้างใหม่ทุกครั้งที่เริ่ม PHP (อย่าแก้ไฟล์นี้):",
};

const en: Translations = {
  // Common
  loading: "Loading...",
  cancel: "Cancel",
  save: "Save",
  close: "Close",
  open: "Open",
  settings: "Settings",
  help: "Help",
  error: "Error",
  success: "Success",
  info: "Info",
  back: "Back",
  installed: "Installed",
  available: "Available",
  active: "Active",
  version: "Version",
  start: "Start",
  stop: "Stop",
  restart: "Restart",
  starting: "Starting...",
  stopping: "Stopping...",
  restarting: "Restarting...",
  running: "Running",
  stopped: "Stopped",

  // App
  appDescription: "Web Server for Developers",

  // Dashboard
  services: "Services",
  projects: "Projects",
  logs: "Logs",
  website: "Website",
  databaseTool: "Database Tool",
  openWebsite: "Open Website",
  openDatabaseTool: "Open Database Tool",
  openLogsFolder: "Open Logs Folder",
  network: "Network",
  phpUpdateTo: "Update to {version}",
  phpUpdateNow: "Update",
  phpUpdating: "Updating PHP",
  phpUpdated: "PHP updated to {version}",
  manual: "Guide",
  manualTitle: "CHAMP guide",
  manualSearch: "Search the guide",
  manualNoResults: "No topics match your search",
  manualContents: "Contents",
  stack: "stack",
  requestPath: "Request path",
  showServiceCard: "Go to the {service} card",
  browser: "Browser",
  shortcuts: "Shortcuts",
  databaseEngine: "Database",
  databaseManager: "Database manager",
  databaseManagerNote:
    "Adminer works with MySQL and PostgreSQL; phpMyAdmin works with MySQL only. Both sign in to the local database automatically.",
  switchingDatabase: "Switching to {name}",
  databaseSwitched: "{name} is now the database",
  failedToSwitchDatabase: "Failed to switch to {name}",
  switchingDatabaseTool: "Switching the manager to {name}",
  databaseToolSwitched: "{name} is now the database manager",
  failedToSwitchDatabaseTool: "Failed to switch the manager to {name}",
  agentActivityTitle: "AI agent used CHAMP",
  agentActivityDone: "{action}: {target}",
  updateAvailableTitle: "CHAMP v{version} is available",
  updateRestartNote: "All services stop while CHAMP restarts.",
  updateInstalling: "Downloading and installing. CHAMP restarts when it is done.",
  updateInstall: "Install and restart",
  updatePortableNote:
    "Portable copy: download the new portable zip and replace CHAMP.exe in this folder. The data folder stays as it is.",
  updateDownloadPortable: "Download portable",
  updateLater: "Later",
  updatesTitle: "Updates",
  updateCheck: "Check for updates",
  updateChecking: "Checking...",
  updateCurrent: "You have the latest version.",
  updateNotPublished: "No automatic update has been published on GitHub yet.",
  updateLastChecked: "Last checked {time}",
  updateNeverChecked: "Not checked yet.",
  updateReleaseNotes: "What's new",
  updateFailed: "Update failed",
  autoCheckUpdates: "Check GitHub for updates once a day at startup",
  agentConnectorTitle: "AI agent connector",
  agentConnectorDescription:
    "Runs a local MCP server so AI coding agents such as Claude Code, Codex, Cursor, or VS Code can get database settings, read logs, run Log Doctor, create databases, start or stop services, and open HTTPS Preview. It listens on 127.0.0.1 only and requires a token.",
  agentConnectorEnable: "Turn on the agent connector",
  agentConnectorRunning: "Running",
  agentConnectorStopped: "Not running",
  agentConnectorReadOnly: "Read-only",
  agentConnectorReadOnlyHint:
    "Agents can see status, logs, database names, and diagnoses but cannot change anything (services, new databases, HTTPS Preview).",
  agentConnectorControlHint:
    "Agents can start, stop, and restart services, create new databases, and open or close HTTPS Preview (nothing is deleted). Each action shows a notification on the dashboard.",
  agentConnectorPort: "Port",
  agentConnectorEndpoint: "Endpoint",
  agentConnectorStep1: "1. Pick your AI tool",
  agentConnectorStep2: "2. Copy the setup",
  agentConnectorStep3: "3. Test the connection",
  agentConnectorRunIn: "Run in",
  agentConnectorPasteInto: "Paste into",
  agentConnectorDesktopHint:
    "Claude Desktop connects through mcp-remote, so Node.js must be installed. If the file already has mcpServers, add only the champ entry.",
  agentConnectorRestartHint:
    'After pasting, restart the AI tool (or start a new session) and try asking "create a my_app database and set up my .env".',
  agentConnectorTest: "Test connection",
  agentConnectorTesting: "Testing...",
  agentConnectorTestOk: "Connected. Agents will see {count} tools",
  agentConnectorTestFailed: "Connection failed",
  agentConnectorAdvanced: "Advanced: port, endpoint, and token",
  agentConnectorCopy: "Copy",
  agentConnectorCopied: "Copied",
  agentConnectorTokenHint:
    "Copied commands include the secret token. Keep it private and create a new one if it leaks.",
  agentConnectorRegenerate: "Create new token",
  diagnose: "Diagnose",
  logDoctor: "Log Doctor",
  logDoctorDescription: "Reads service logs and explains the most likely cause and fix",
  logDoctorReading: "Reading logs...",
  logDoctorRecheck: "Check again",
  logDoctorNoMatch: "No known cause found",
  logDoctorNoMatchHint:
    "The lines below are the latest warnings in the log. Open the logs folder for the full files.",
  logDoctorNoLogs: "This service has no log yet. Start it, then check again.",
  logDoctorEvidence: "Matched log line",
  logDoctorSteps: "How to fix",
  logDoctorLogLines: "Recent log lines",
  logDoctorKnownError: "Known error",
  logDoctorAiMatch: "AI match",
  logDoctorAiReady: "AI model {name} ({params} parameters) is ready and runs offline",
  logDoctorAiOff: "Known-error mode. Enable the offline AI to also understand reworded errors.",
  logDoctorEnableAi: "Enable AI ({size})",
  logDoctorDownloading: "Downloading AI model {percent}%",
  logDoctorRemoveAi: "Remove AI model",
  logDoctorAiTitle: "Log Doctor AI",
  logDoctorAiSettingsDescription:
    "A small offline model (~8M parameters) that helps Log Doctor understand error messages. Nothing leaves your computer, and Log Doctor still recognises known errors without it.",
  logDoctorAiNotInstalled: "Not installed",
  doctorActionOpenSettings: "Open Settings",
  doctorActionOpenUrl: "Open download page",
  doctorActionStartPhp: "Start PHP-FPM",
  doctorActionOpenMysqlData: "Open MySQL data folder",
  doctorActionOpenPostgresqlData: "Open PostgreSQL data folder",
  httpsPreview: "HTTPS Preview",
  httpsTunnelDescription:
    "Automatically creates a temporary public HTTPS link through ngrok for testing and sharing work.",
  httpsTunnelStart: "Start HTTPS",
  httpsTunnelStop: "Stop HTTPS",
  httpsTunnelOpen: "Open HTTPS link",
  httpsTunnelCopy: "Copy",
  httpsTunnelStarting: "Creating HTTPS tunnel",
  httpsTunnelStarted: "HTTPS tunnel ready",
  httpsTunnelStopped: "HTTPS tunnel stopped",
  httpsTunnelWaitingForDomain: "Waiting for a free ngrok domain...",
  httpsTunnelValidating: "Domain received. Validating DNS and HTTPS readiness...",
  httpsTunnelError: "HTTPS tunnel failed",
  httpsTunnelDevOnly: "This link is intended for testing and development only.",
  httpsTunnelTokenLabel: "ngrok authtoken",
  httpsTunnelTokenHelp:
    "ngrok needs a free authtoken from your ngrok account. Enter it once and CHAMP remembers it.",
  httpsTunnelTokenGet: "Get authtoken",
  httpsTunnelTokenSave: "Save",
  httpsTunnelTokenSaved: "ngrok authtoken saved",
  httpsTunnelTokenChange: "Change authtoken",
  httpsStaticDomain: "Static domain (optional)",
  httpsStaticDomainHelp:
    "A reserved domain from your ngrok account — CHAMP opens the tunnel on it every time instead of a random one. Leave empty for a random domain.",
  httpsStaticDomainSave: "Save domain",
  httpsStaticDomainSaved: "Static domain saved",
  httpsStaticDomainChange: "Change domain",
  httpsStaticDomainSet: "Set static domain",
  httpsStaticDomainShort: "Static domain",
  terminal: "Terminal",
  openConfigFolder: "Open config folder",
  startAllServices: "Start All Services",
  stopAllServices: "Stop All Services",
  restartAllServices: "Restart the web server and PHP (the database keeps running)",
  serviceStarted: "Service started",
  serviceStopped: "Service stopped",
  serviceRestarted: "Service restarted",

  // Settings
  settingsTitle: "Settings",
  settingsDescription:
    "Ports, PHP versions, database tool, add-on services, Log Doctor, and startup",
  ports: "Ports",
  port: "Port",
  httpPort: "HTTP",
  phpPort: "PHP FastCGI",
  mysqlPort: "MySQL",
  checkPorts: "Check Ports",
  portAvailable: "Available",
  portInUse: "In use",
  phpVersions: "PHP Versions",
  phpVersion: "PHP Version",
  activePhpRuntime: "Active PHP runtime",
  installSelected: "Install Selected",
  switchPhp: "Switch PHP",
  working: "Working...",
  startup: "Startup",
  autoStartServices: "Start stack when CHAMP opens",
  autoStartDescription: "Automatically start all services when CHAMP opens",
  soundEffects: "Sound Effects",
  enableSoundEffects: "Enable sound effects",
  soundEffectsDescription: "Play sounds when pressing buttons and performing actions",
  runtime: "Runtime",
  openRuntimeFolder: "Open Runtime Folder",
  sourceRepository: "Source repository",
  stackStartingTitle: "Starting stack",
  stackStartingMessage: "The selected CHAMP stack is starting. This can take a few seconds.",
  stackStartedTitle: "Stack started",
  stackStartedMessage: "Open the website, or choose “New project” to begin something new.",
  stackRestartingTitle: "Restarting stack",
  stackRestartingMessage:
    "Caddy and PHP are starting again; the database keeps running. The dashboard will update automatically.",
  stackRestartedTitle: "Stack restarted",
  stackRestartedMessage: "Restart command finished. Statuses are refreshing now.",
  stackStoppingTitle: "Stopping stack",
  stackStoppingMessage: "Services are shutting down. This can take a moment.",
  stackStoppedTitle: "Stack stopped",
  stackStoppedMessage: "All services have received the stop command.",
  serviceStartingTitle: "Starting service",
  serviceStartingMessage: "The service is starting. Status will update automatically.",
  serviceRestartingTitle: "Restarting service",
  serviceRestartingMessage: "The service is restarting. Status will update automatically.",
  serviceStoppingTitle: "Stopping service",
  serviceStoppingMessage: "The service is stopping. Status will update automatically.",
  dashboardRefreshingStatus: "The dashboard is refreshing service status.",
  fallbackPortsUsed: "Using fallback ports: {ports}.",
  commandFailed: "Command failed",
  openFolderFailed: "Failed to open folder",
  openTerminalFailed: "Failed to open terminal",
  installedSuffix: "installed",
  installedVersionsLabel: "Installed versions",
  settingsSaved: "Settings saved",
  failedToLoadSettings: "Failed to load settings",
  settingsSavedRestartFailed: "Settings were saved, but the services could not restart",
  failedToSaveSettings: "Failed to save settings",
  phpVersionInstalled: "PHP version installed",
  activePhpChanged: "Active PHP version changed",
  failedToInstallPhpVersion: "Failed to install PHP version",
  failedToSwitchPhpVersion: "Failed to switch PHP version",
  databaseUsedWhenStartingStack: "{name} will be used when starting the main stack.",
  runtimeCatalogUpdateFailed: "Could not check latest runtime versions. Using local catalog.",
  ltsBadge: "LTS",
  stableBadge: "Stable",
  eolBadge: "EOL",
  debugMenu: "Debug Menu",
  viewDownloadFolder: "View Download Folder",
  resetInstallation: "Reset Installation",
  resetInstallationConfirm:
    "Reset installation? This will stop all services and delete runtime binaries.",
  resetFailed: "Failed to reset",
  openDownloadFolderFailed: "Failed to open download folder",
  showFirstRunWizard: "Show First-Run Wizard",

  // Keyboard Shortcuts
  shortcutsTitle: "Keyboard Shortcuts",
  shortcutStart: "Start all services",
  shortcutRestart: "Restart the web server and PHP",
  shortcutStop: "Stop all services",
  shortcutWebsite: "Open website (localhost)",
  shortcutDatabase: "Open database tool",
  shortcutProjects: "Open projects folder",
  shortcutLogs: "Open logs folder",
  shortcutSettings: "Toggle settings panel",
  shortcutHelp: "Show keyboard shortcuts",
  quickAccess: "Quick Access",

  // Notifications
  copiedToClipboard: "Copied to clipboard",
  copyFailed: "Failed to copy",

  // First Run Wizard
  welcome: "Welcome",
  downloading: "Downloading",
  extracting: "Extracting",
  installationComplete: "Installation complete",
  wizardRuntimeOverview: "Runtime overview",
  wizardPackagesStep: "Packages",
  wizardChooseVersions: "Choose versions",
  wizardChecksStep: "Checks",
  wizardSystemReadiness: "System readiness",
  wizardReviewStep: "Review",
  wizardKeepOrReplace: "Keep or replace",
  wizardInstallStep: "Install",
  wizardDownloadRuntime: "Download runtime",
  wizardStackDescription: "Caddy + HTTP(S) + phpMyAdmin/Adminer + MySQL/PostgreSQL + PHP",
  serviceDescriptionCaddy: "Web Server",
  serviceDescriptionPhp: "PHP Runtime",
  serviceDescriptionMysql: "Database Server",
  serviceDescriptionPostgresql: "PostgreSQL Server",
  shortcutGroupWindows: "Windows",
  shortcutsAnyLayout: "Shortcuts work in any keyboard layout (Thai, English, and others).",
  dataLocationPortable: "Portable",
  dataLocationLocal: "Local",
  errorBoundaryTitle: "Something went wrong",
  errorBoundaryDetails: "Error Details",
  errorBoundaryReload: "Reload Application",
  agentConnectorCopyToken: "Copy token",
  agentConnectorPromptHint:
    "VS Code asks for the token when it first connects, so this file holds no secret.",
  agentConnectorGroupCli: "CLI / terminal",
  agentConnectorGroupIde: "IDE / editor",
  agentConnectorGroupDesktop: "Desktop app",
  agentConnectorGroupGeneric: "Other (generic JSON)",
  agentConnectorGenericHint:
    "Standard JSON for any other tool that supports MCP over Streamable HTTP — paste it into that tool's config file.",
  agentConnectorQwenMergeHint:
    "Merge this mcpServers key into your existing ~/.qwen/settings.json — do not replace the whole file. Works for Qwen Code CLI and Desktop without a qwen command on PATH; restart the app after pasting.",
  wizardWelcomeBody:
    "CHAMP installs everything a PHP website needs in one go: a web server, PHP, a database, and a page to manage it. It all stays in your own folder and leaves system files alone.",
  wizardUserSpaceRuntime: "User-space runtime",
  wizardUserSpaceRuntimeCopy: "No admin write access for generated configs.",
  wizardDevFirstPorts: "Dev-first ports",
  wizardDevFirstPortsCopy: "HTTP 8080, PHP 9000, MySQL 3306 or PostgreSQL 5432.",
  wizardDatabaseToolReady: "phpMyAdmin ready",
  wizardDatabaseToolReadyCopy: "Database tools open at /phpmyadmin by default.",
  wizardExistingDetected: "Existing installation detected!",
  wizardUseExisting: "Use Existing",
  wizardDownloadFresh: "Download Fresh",
  wizardInstallRecommended: "Install recommended",
  wizardRecommendedStack: "Recommended:",
  wizardChooseMyself: "Choose versions",
  wizardRetryLoad: "Try again",
  wizardStartAndOpen: "Start now",
  wizardReadUserManual: "Read User Manual",
  wizardPackageIntro:
    "Select the versions of PHP, the database tool, and the primary database for that tool.",
  wizardDownloadAndInstall: "Download & Install",
  wizardMissingSystemDependencies: "Missing System Dependencies",
  wizardInstallCommand: "Install command for your distribution:",
  wizardDependencyRetryCopy: 'After installing the dependencies, click "Retry Check" to continue.',
  wizardRetryCheck: "Retry Check",
  wizardInstallationSummary: "Installation summary:",
  wizardKeepAndInstall: "Keep & Install",
  wizardInstallAll: "Install All",
  wizardDownloadVerb: "Download",
  wizardExtractVerb: "Extract",
  wizardAllComponents: "all components",
  wizardComponentCount: "{count} in total",
  wizardPreparing: "Preparing...",
  wizardRuntimeInstalled: "Runtime installed",
  wizardReadyToStartStack: "CHAMP is ready to start the local web stack.",
  wizardContinueToDashboard: "Continue to Dashboard",
  wizardRecommended: "Recommended",
  wizardLoadingPackages: "Loading available packages...",
  wizardFailedToLoadPackages: "Failed to load available packages",
  wizardDefault: "Default",
  wizardNote: "Note",
  wizardEolNote:
    "EOL versions are unsupported and may have security vulnerabilities. PHP 5.5-7.3 are available on Windows only.",

  // Errors
  unknownError: "Unknown error",

  // Footer / Status
  addonsTitle: "Add-on services",
  addonsDescription:
    "Cache, queues, a test mail catcher, search, realtime, and S3 storage for any framework. Local only (127.0.0.1). Enabled add-ons start and stop with the stack.",
  addonsShort: "Add-ons",
  addonRedisPurpose: "Cache, queues, and sessions",
  addonMailpitPurpose: "Catches test mail; nothing is really sent",
  addonMeilisearchPurpose: "Fast, typo-tolerant search",
  addonOpenDashboard: "Open search preview",
  addonInstall: "Install",
  addonUpdate: "Update to",
  addonInstalling: "Installing",
  addonStartWithStack: "Start with the stack",
  addonPort: "Port",
  addonSmtpPort: "SMTP port",
  addonWebPort: "Web port",
  addonOpenInbox: "Open inbox",
  addonNotInstalled: "Not installed",
  addonSystemInstallHint: "CHAMP cannot download this one for your system. Install it with:",
  addonSystemSource: "Using the system install",
  addonEnvTitle: "Project configuration",
  addonCopyEnv: "Copy",
  addonCopied: "Copied",
  addonMailHint: "With Mailpit on, PHP's mail() is delivered to Mailpit automatically",
  addonMessages: "messages",
  addonManage: "Manage",
  addonPortInvalid: "Use a port from 1024 to 65535",
  addonOpenLog: "Open logs folder",
  shortcutAddons: "Add-on services, project configuration, and background tasks",
  shortcutMailInbox: "Open the Mailpit inbox",
  addonSettingsSavedAtOnce: "Changes here are saved at once; Save is not needed.",
  addonOpenWindow: "Open Add-on services (configuration and background tasks)",
  addonCentrifugoPurpose: "Realtime over WebSocket: live updates, notifications, chat",
  addonRustfsPurpose: "S3-compatible storage for file uploads",
  addonRustfsHint:
    "Sign in to the console with rustfsadmin / rustfsadmin and create a bucket first (local only).",
  addonOpenAdmin: "Open admin",
  addonOpenConsole: "Open console",
  addonOpenPage: "Open page",
  addonCustomHelp:
    "Add a service that runs from your own program, such as Valkey or another Redis version. CHAMP starts and stops it with the stack and waits for its port.",
  addonCustomAdd: "Add service",
  addonCustomEdit: "Edit",
  addonCustomPurpose: "User-managed",
  addonCustomMissing: "Program not found",
  addonCustomWarning:
    "CHAMP does not download or verify this program. Use only programs you trust, and make them listen on 127.0.0.1.",
  addonCustomId: "Id (a-z, 0-9, -)",
  addonIdTaken: "This id is already in use",
  addonCustomName: "Name",
  addonCustomCommand: "Program (full path)",
  addonCustomArgs: "Arguments",
  addonCustomArgsHelp:
    "{port} and {data_dir} are filled in at start. Quote words that contain spaces.",
  addonCustomWeb: "This port serves a web page",
  envProject: "Project",
  envWholeStack: "Whole stack (no project)",
  envFramework: "Framework",
  envRecommended: "recommended",
  envDetected: "Detected:",
  envPlainPhp: "Plain PHP (no framework found)",
  envNeedsComposer: "composer install has not run yet",
  envTarget: "Put in",
  workersTitle: "Project background tasks",
  addonsTabServices: "Services",
  settingsGroupGeneral: "General",
  settingsGroupPorts: "Ports",
  settingsGroupDatabase: "Database",
  settingsGroupAi: "AI and Log Doctor",
  projectDomainsTitle: "Project domains",
  projectDomainsToggle: "Open each project at <folder>.localhost",
  projectDomainsOnHint:
    "Every folder opens at both http://localhost:{port}/<folder>/ and http://<folder>.localhost — on port 80 when it is free at web-server start, otherwise :{port} (from public/ when it has one). Turn this off if your app misbehaves at the root of its own domain.",
  projectDomainsOffHint:
    "Off: projects open only at http://localhost:{port}/<folder>/. Press Save and CHAMP restarts the web server.",
  workersHelp:
    "Long-running PHP commands such as queue workers. They run with CHAMP's PHP in the project folder and stop with the stack.",
  workerAdd: "Add task",
  workerEmpty: "No background tasks yet",
  workerRemove: "Remove",
  workerPickProject: "Choose a project",
  workerCommand: "Command after php",
  workerCommandHelp:
    "The first word must be a file in the project, for example artisan queue:work or bin/console messenger:consume",
  quickAppTab: "New project",
  quickAppHelp:
    "Create a PHP project folder from a template in one step. It opens right away at http://<name>.localhost",
  quickAppName: "Project name",
  quickAppNameHelp:
    "Lowercase letters, digits, or hyphens, starting with a letter, for example my-shop",
  quickAppNameTaken: "A folder with this name already exists",
  quickAppTemplate: "Template",
  quickAppPackage: "Composer package (vendor/package)",
  quickAppNeedsStack:
    "Services are not running. Start them first to create the database and open the new site right away.",
  quickAppCreateDb: "Also create a database with the same name and fill in the connection",
  quickAppComposerNote:
    "Composer templates need an internet connection. The first one downloads Composer and checks its SHA-256; after that, composer works in CHAMP's terminal too.",
  quickAppCreate: "Create project",
  quickAppCreating: "Creating...",
  quickAppDone: "Project created",
  quickAppOpenSite: "Open site",
  quickAppOpenFolder: "Open folder",
  quickAppTerminal: "Open terminal",
  projectsNew: "New project",
  projectsEmpty:
    "No projects yet. Press New project to start from a template, or put a folder into the projects folder.",
  projectsFilter: "Find a project",
  projectsNoMatch: "No project matches",
  projectsPlainPhp: "PHP",
  projectsStartFirst: "Start the stack to open the site",
  projectOpenSite: "Open site",
  projectOpenFolder: "Open folder",
  projectTerminal: "Terminal in this project",
  projectConfig: "Configuration for this project",
  backupsTab: "Database backups",
  backupsHelp:
    "SQL dumps of the running database, kept in CHAMP's backups folder. Backups you make yourself are never deleted automatically.",
  backupsNotRunning: "Start the stack to back up or restore.",
  backupDatabase: "Database",
  backupAllDatabases: "All databases",
  backupNow: "Back up now",
  backupOpenFolder: "Open backups folder",
  backupEmpty: "No backups yet",
  backupAutoBadge: "Auto",
  backupRestore: "Restore",
  backupRestoreTarget: "Restore into database",
  backupRestoreWarning:
    "The target database is overwritten. If it exists, CHAMP backs up its current data first.",
  backupConfirmRestore: "Confirm restore",
  backupRestored: "Restored into database",
  backupSafetyCopy: "Previous data saved as",
  backupSaved: "Backed up",
  backupDelete: "Delete",
  backupDeleteWarning: "This deletes the file permanently.",
  backupConfirmDelete: "Confirm delete",
  backupOtherEngine:
    "This file was made with the other database engine. Switch the database in Settings before restoring.",
  backupAutoToggle: "Back up every database automatically while the database runs",
  backupInterval: "Every (hours)",
  backupKeep: "Keep per database",
  backupLastAuto: "Last run",
  backupNever: "Never",
  backupAutoFailed: "The last automatic backup did not finish for every database",
  xdebugToggle: "Xdebug (step debugging)",
  xdebugHelp:
    "Connects only when a request asks (XDEBUG_TRIGGER or the browser extension). Have your IDE listen on port {port}.",
  xdebugUnavailable:
    "No Xdebug yet: download the file matching this PHP (version, TS/NTS, x64) from xdebug.org/download and put it in this folder (CHAMP's PHP on macOS/Linux cannot load Xdebug)",
  settingsGroupPhpExtensions: "PHP Extensions",
  phpExtensionsTitle: "PHP Extensions",
  phpExtensionsHelp:
    "Turn extensions of the active PHP version on or off. Each switch is saved at once, per PHP version, and CHAMP restarts PHP. The website (PHP-FPM) and the php / composer commands both use them.",
  phpExtensionsNone:
    "This PHP has no separate extension files (a static macOS/Linux build): its extensions are built in.",
  phpExtensionsFilter: "Filter extensions",
  phpExtensionsDefault: "default",
  phpExtensionsApplying: "Saving and restarting PHP...",
  phpExtensionsUserIni:
    "Your own php.ini values (memory_limit, ...) go in this file, which CHAMP never overwrites:",
  phpExtensionsGenerated: "Generated on every PHP start (do not edit):",
};

export const translations: Record<Language, Translations> = { th, en };

export function getTranslation(lang: Language): Translations {
  return translations[lang];
}
