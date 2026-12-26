import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import type {
  AiActionRequestEvent,
  AiWriteRequestEvent,
  AppOverview,
  AuditLogEntry,
  AuthorizedBrowserProfile,
  AuthorizedFolder,
  AutomationCapabilityInfo,
  AutomationDefinition,
  AutomationRunResult,
  AutomationStep,
  BackupRecord,
  BridgeStatus,
  BrowserAccessRequestRecord,
  BrowserActionRequestEvent,
  BrowserExtensionInfo,
  BrowserOptimizationReport,
  ChatActivityEvent,
  ChatCancelledEvent,
  ChatDoneEvent,
  ChatProject,
  ChatStatusEvent,
  ChatStreamChunk,
  ConversationRecord,
  DiscoveredBrowserProfile,
  DiscoveryResponse,
  FileEntry,
  FileReadResult,
  FolderAccessRequestRecord,
  HotkeyConflictReport,
  LhmStatus,
  MessageRecord,
  OllamaPullProgress,
  OnlineCatalogModel,
  OptimizationFinding,
  OptimizerFixResult,
  PendingAuthorization,
  PlaySoundEvent,
  ProjectAnalysis,
  ProjectFolder,
  ProviderConfig,
  SystemAlert,
  SystemSnapshot,
  ThermalSensorInfo,
  ToolPermission,
  UpdateCheckResult,
  UpdateInstallResult,
  UpdateProgressEvent,
  VersionInfo,
  VigilanceReport,
} from "./types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauriRuntime()) {
    throw new Error("Backend nativo de Tauri no disponible en esta vista previa del navegador.");
  }
  return invoke<T>(cmd, args);
}

export const api = {
  getAppOverview: () => call<AppOverview>("get_app_overview"),
  getSettings: () => call<Record<string, string>>("get_settings"),
  setSetting: (key: string, value: string) => call<void>("set_setting", { key, value }),
  exportAppData: () => call<string>("export_app_data"),
  wipeAppData: () => call<void>("wipe_app_data"),

  listProviders: () => call<ProviderConfig[]>("list_providers"),
  updateProviderUrl: (providerId: string, baseUrl: string) =>
    call<ProviderConfig>("update_provider_url", { providerId, baseUrl }),
  discoverProvidersAndModels: () => call<DiscoveryResponse>("discover_providers_and_models"),
  selectDefaultModel: (providerId: string, modelId: string) =>
    call<void>("select_default_model", { providerId, modelId }),
  startOllamaService: () => call<string>("start_ollama_service"),
  stopOllamaService: () => call<string>("stop_ollama_service"),
  pullOllamaModel: (modelName: string) =>
    call<OllamaPullProgress>("pull_ollama_model", { modelName }),
  pauseOllamaPull: (modelName: string) =>
    call<boolean>("pause_ollama_pull", { modelName }),
  cancelOllamaPull: (modelName: string) =>
    call<boolean>("cancel_ollama_pull", { modelName }),
  deleteOllamaModel: (modelName: string) =>
    call<string>("delete_ollama_model", { modelName }),

  // Chat projects, nested project folders & conversations
  listProjects: () => call<ChatProject[]>("list_projects"),
  createProject: (name: string, description?: string) =>
    call<ChatProject>("create_project", { name, description: description ?? null }),
  renameProject: (id: string, name: string) => call<void>("rename_project", { id, name }),
  deleteProject: (id: string) => call<void>("delete_project", { id }),

  listProjectFolders: () => call<ProjectFolder[]>("list_project_folders"),
  createProjectFolder: (projectId: string, name: string) =>
    call<ProjectFolder>("create_project_folder", { projectId, name }),
  renameProjectFolder: (id: string, name: string) =>
    call<void>("rename_project_folder", { id, name }),
  deleteProjectFolder: (id: string) => call<void>("delete_project_folder", { id }),

  listConversations: () => call<ConversationRecord[]>("list_conversations"),
  createConversation: (
    title: string | null,
    providerId: string,
    modelId: string,
    projectId?: string | null,
    folderId?: string | null
  ) =>
    call<ConversationRecord>("create_conversation", {
      title,
      providerId,
      modelId,
      projectId: projectId ?? null,
      folderId: folderId ?? null,
    }),
  renameConversation: (conversationId: string, title: string) =>
    call<void>("rename_conversation", { conversationId, title }),
  moveConversationToProject: (conversationId: string, projectId: string | null) =>
    call<void>("move_conversation_to_project", { conversationId, projectId }),
  moveConversationToFolder: (
    conversationId: string,
    projectId: string | null,
    folderId: string | null
  ) =>
    call<void>("move_conversation_to_folder", { conversationId, projectId, folderId }),
  getMessages: (conversationId: string) =>
    call<MessageRecord[]>("get_messages", { conversationId }),
  switchConversationModel: (conversationId: string, providerId: string, modelId: string) =>
    call<void>("switch_conversation_model", { conversationId, providerId, modelId }),
  deleteConversation: (conversationId: string) =>
    call<void>("delete_conversation", { conversationId }),
  cancelChatGeneration: (conversationId: string) =>
    call<string | null>("cancel_chat_generation", { conversationId }),
  sendChatMessage: (
    conversationId: string,
    content: string,
    providerId: string,
    modelId: string,
    regenerate: boolean
  ) =>
    call<MessageRecord>("send_chat_message", {
      conversationId,
      content,
      providerId,
      modelId,
      regenerate,
    }),

  // Poma Guardian folder access requests & files
  listFolderAccessRequests: (onlyPending = false) =>
    call<FolderAccessRequestRecord[]>("list_folder_access_requests", { onlyPending }),
  resolveFolderAccessRequest: (
    requestId: string,
    approvedPaths: string[],
    readOnly = true
  ) =>
    call<FolderAccessRequestRecord>("resolve_folder_access_request", {
      requestId,
      approvedPaths,
      readOnly,
    }),

  listAuthorizedFolders: () => call<AuthorizedFolder[]>("list_authorized_folders"),
  authorizeFolder: (path: string, label: string, readOnly: boolean) =>
    call<AuthorizedFolder>("authorize_folder", { path, label, readOnly }),
  removeAuthorizedFolder: (id: string) => call<void>("remove_authorized_folder", { id }),
  listDirectory: (dirPath: string) => call<FileEntry[]>("list_directory", { dirPath }),
  searchFiles: (rootPath: string, query: string, limit = 80) =>
    call<FileEntry[]>("search_files", { rootPath, query, limit }),
  readAuthorizedFile: (filePath: string) => call<FileReadResult>("read_authorized_file", { filePath }),
  analyzeProjectDir: (rootPath: string) => call<ProjectAnalysis>("analyze_project_dir", { rootPath }),
  requestWriteFile: (filePath: string, content: string) =>
    call<PendingAuthorization>("request_write_file", { filePath, content }),
  executeWriteFile: (authId: string, filePath: string, content: string) =>
    call<string | null>("execute_write_file", { authId, filePath, content }),
  requestDeleteFile: (filePath: string) =>
    call<PendingAuthorization>("request_delete_file", { filePath }),
  executeDeleteFile: (authId: string, filePath: string) =>
    call<string>("execute_delete_file", { authId, filePath }),
  executeCreateDirectory: (authId: string, dirPath: string) =>
    call<void>("execute_create_directory", { authId, dirPath }),
  executeMoveFile: (authId: string, srcPath: string, dstPath: string) =>
    call<string | null>("execute_move_file", { authId, srcPath, dstPath }),
  executeBatchMove: (
    authId: string,
    sources: string[],
    destinationDir: string,
    createDestinationDir = false
  ) =>
    call<unknown>("execute_batch_move", {
      authId,
      sources,
      destinationDir,
      createDestinationDir,
    }),
  executeBatchCopy: (
    authId: string,
    sources: string[],
    destinationDir: string,
    createDestinationDir = false
  ) =>
    call<unknown>("execute_batch_copy", {
      authId,
      sources,
      destinationDir,
      createDestinationDir,
    }),

  listToolPermissions: () => call<ToolPermission[]>("list_tool_permissions"),
  setToolPermission: (toolName: string, mode: "ask" | "allow" | "deny") =>
    call<void>("set_tool_permission", { toolName, mode }),
  listPendingAuthorizations: () => call<PendingAuthorization[]>("list_pending_authorizations"),
  approveAuthorization: (authId: string, operationHash: string, rememberForFolder = false) =>
    call<PendingAuthorization>("approve_authorization", {
      authId,
      operationHash,
      rememberForFolder,
    }),
  denyAuthorization: (authId: string) => call<void>("deny_authorization", { authId }),
  listAuditLogs: (limit = 150) => call<AuditLogEntry[]>("list_audit_logs", { limit }),
  listTelemetryLogs: (limit = 100) => call<AuditLogEntry[]>("list_telemetry_logs", { limit }),
  listBackups: (limit = 100) => call<BackupRecord[]>("list_backups", { limit }),
  restoreBackup: (backupId: string) => call<BackupRecord>("restore_backup", { backupId }),

  // Poma System, Alerts, Optimizer & Autostart
  getSystemSnapshot: (includeProcesses = true, includeSoftware = false) =>
    call<SystemSnapshot>("get_system_snapshot", { includeProcesses, includeSoftware }),
  evaluateSystemAlerts: () => call<SystemAlert[]>("evaluate_system_alerts"),
  runOptimizerAnalysis: () =>
    call<[SystemSnapshot, OptimizationFinding[]]>("run_optimizer_analysis"),
  requestOptimizerFix: (actionId: string, target?: string | null) =>
    call<PendingAuthorization>("request_optimizer_fix", { actionId, target: target ?? null }),
  executeOptimizerFix: (authId: string, actionId: string, target?: string | null) =>
    call<OptimizerFixResult>("execute_optimizer_fix", { authId, actionId, target: target ?? null }),

  getAutostartEnabled: () => call<boolean>("get_autostart_enabled"),
  setAutostartEnabled: (enabled: boolean) => call<boolean>("set_autostart_enabled", { enabled }),

  // Poma Automations v0.2.0
  getAutomationsOverview: () => call<AutomationCapabilityInfo>("get_automations_overview"),
  createAutomation: (
    name: string,
    description: string,
    triggerSpec: string,
    steps: AutomationStep[],
    enabled: boolean
  ) =>
    call<AutomationDefinition>("create_automation", {
      name,
      description,
      triggerSpec,
      steps,
      enabled,
    }),
  toggleAutomation: (id: string, enabled: boolean) =>
    call<AutomationDefinition>("toggle_automation", { id, enabled }),
  deleteAutomation: (id: string) => call<void>("delete_automation", { id }),
  runAutomationNow: (id: string) => call<AutomationRunResult>("run_automation_now", { id }),

  openExternalUrl: async (url: string) => {
    if (isTauriRuntime()) {
      await openUrl(url);
    } else {
      window.open(url, "_blank", "noopener,noreferrer");
    }
  },

  // Events
  onChatChunk: (cb: (chunk: ChatStreamChunk) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<ChatStreamChunk>("poma://chat-chunk", (e) => cb(e.payload));
  },
  onChatStatus: (cb: (ev: ChatStatusEvent) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<ChatStatusEvent>("poma://chat-status", (e) => cb(e.payload));
  },
  onChatDone: (cb: (ev: ChatDoneEvent) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<ChatDoneEvent>("poma://chat-done", (e) => cb(e.payload));
  },
  onChatActivity: (cb: (ev: ChatActivityEvent) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<ChatActivityEvent>("poma://chat-activity", (e) => cb(e.payload));
  },
  onChatError: (cb: (payload: { conversation_id: string; turn_id?: string | null; error: string }) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen("poma://chat-error", (e) => cb(e.payload as { conversation_id: string; turn_id?: string | null; error: string }));
  },
  onChatCancelled: (cb: (payload: ChatCancelledEvent) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen("poma://chat-cancelled", (e) => cb(e.payload as ChatCancelledEvent));
  },
  onSystemAlerts: (cb: (alerts: SystemAlert[]) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<SystemAlert[]>("poma://system-alerts", (e) => cb(e.payload));
  },
  onFolderAccessRequest: (cb: (req: FolderAccessRequestRecord) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<FolderAccessRequestRecord>("poma://folder-access-request", (e) => cb(e.payload));
  },
  onFolderAccessResolved: (cb: (req: FolderAccessRequestRecord) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<FolderAccessRequestRecord>("poma://folder-access-resolved", (e) => cb(e.payload));
  },
  onBrowserAccessRequest: (cb: (req: BrowserAccessRequestRecord) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<BrowserAccessRequestRecord>("poma://browser-access-request", (e) => cb(e.payload));
  },
  onBrowserAccessResolved: (cb: (req: BrowserAccessRequestRecord) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<BrowserAccessRequestRecord>("poma://browser-access-resolved", (e) => cb(e.payload));
  },
  onBrowserActionRequest: (cb: (ev: BrowserActionRequestEvent) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<BrowserActionRequestEvent>("poma://browser-action-request", (e) => cb(e.payload));
  },
  onVigilanceSpike: (cb: (spikes: unknown[]) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<unknown[]>("poma://vigilance-spike", (e) => cb(e.payload));
  },
  onAutomationRan: (cb: (res: AutomationRunResult) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<AutomationRunResult>("poma://automation-ran", (e) => cb(e.payload));
  },
  onAiWriteRequest: (cb: (ev: AiWriteRequestEvent) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<AiWriteRequestEvent>("poma://ai-write-request", (e) => cb(e.payload));
  },
  onAiActionRequest: (cb: (ev: AiActionRequestEvent) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<AiActionRequestEvent>("poma://ai-action-request", (e) => cb(e.payload));
  },
  onOllamaPullProgress: (cb: (ev: OllamaPullProgress) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<OllamaPullProgress>("poma://ollama-pull-progress", (e) => cb(e.payload));
  },
  onPlaySound: (cb: (ev: PlaySoundEvent) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<PlaySoundEvent>("poma://play-sound", (e) => cb(e.payload));
  },

  // LibreHardwareMonitor lifecycle & thermal diagnostics
  getLhmStatus: () => call<LhmStatus>("get_lhm_status"),
  startLhmService: () => call<string>("start_lhm_service"),
  stopLhmService: () => call<string>("stop_lhm_service"),
  pickLhmExeDialog: () => call<string | null>("pick_lhm_exe_dialog"),
  getThermalDiagnostics: () => call<ThermalSensorInfo[]>("get_thermal_diagnostics"),

  // v0.5.0: Chat Activity, Vigilance Patterns, Ollama Online Catalog, Hotkeys, Browser
  listChatActivity: (conversationId: string, limit = 150) =>
    call<ChatActivityEvent[]>("list_chat_activity", { conversationId, limit }),
  listRecentChatActivity: (limit = 200) =>
    call<ChatActivityEvent[]>("list_recent_chat_activity", { limit }),
  getVigilanceReport: () => call<VigilanceReport>("get_vigilance_report"),
  clearVigilanceHistory: () => call<void>("clear_vigilance_history"),
  searchOllamaLibrary: (query: string) =>
    call<OnlineCatalogModel[]>("search_ollama_library", { query }),
  checkHotkeyConflicts: (combo: string, ignoreId?: string | null) =>
    call<HotkeyConflictReport>("check_hotkey_conflicts", { combo, ignoreId: ignoreId ?? null }),
  syncAutomationHotkeys: () => call<string[]>("sync_automation_hotkeys"),
  discoverBrowserProfiles: () => call<DiscoveredBrowserProfile[]>("discover_browser_profiles"),
  listAuthorizedBrowserProfiles: () =>
    call<AuthorizedBrowserProfile[]>("list_authorized_browser_profiles"),
  authorizeBrowserProfile: (payload: {
    browserKind: string;
    browserName: string;
    profileId: string;
    profileName: string;
    profilePath: string;
    isManaged: boolean;
    canRead: boolean;
    canInteract: boolean;
    canExtensions: boolean;
    canOptimize: boolean;
  }) => call<AuthorizedBrowserProfile>("authorize_browser_profile", payload),
  removeAuthorizedBrowserProfile: (id: string) =>
    call<void>("remove_authorized_browser_profile", { id }),
  listBrowserAccessRequests: (onlyPending = false) =>
    call<BrowserAccessRequestRecord[]>("list_browser_access_requests", { onlyPending }),
  resolveBrowserAccessRequest: (
    requestId: string,
    approved: boolean,
    scopes?: { canRead?: boolean; canInteract?: boolean; canExtensions?: boolean; canOptimize?: boolean }
  ) =>
    call<BrowserAccessRequestRecord | null>("resolve_browser_access_request", {
      requestId,
      approved,
      canRead: scopes?.canRead ?? true,
      canInteract: scopes?.canInteract ?? false,
      canExtensions: scopes?.canExtensions ?? false,
      canOptimize: scopes?.canOptimize ?? false,
    }),
  getBrowserBridgeStatus: () => call<BridgeStatus>("get_browser_bridge_status"),
  listBrowserExtensions: (profilePath: string) =>
    call<BrowserExtensionInfo[]>("list_browser_extensions", { profilePath }),
  analyzeBrowserProfile: (profilePath: string) =>
    call<BrowserOptimizationReport>("analyze_browser_profile", { profilePath }),
  cleanBrowserProfileCaches: (browserKind: string, profilePath: string) =>
    call<number>("clean_browser_profile_caches", { browserKind, profilePath }),
  getExtensionStoreSearchUrl: (browserKind: string, query: string) =>
    call<string>("get_extension_store_search_url", { browserKind, query }),
  executeBrowserAction: (payload: {
    authId: string;
    browserKind: string;
    profilePath: string;
    action: string;
    url: string;
    selector: string;
    text: string;
  }) => call<string>("execute_browser_action", payload),
  closeManagedBrowserSessions: () => call<void>("close_managed_browser_sessions"),

  // Native dialogs & notification sounds
  pickFolderDialog: () => call<string | null>("pick_folder_dialog"),
  pickMp3FileDialog: () => call<string | null>("pick_mp3_file_dialog"),
  importNotificationSound: (sourcePath: string) =>
    call<string>("import_notification_sound", { sourcePath }),
  loadSoundDataUrl: (storedName: string) =>
    call<string>("load_sound_data_url", { storedName }),

  // Version & In-App Auto-Updater
  getVersionInfo: () => call<VersionInfo>("get_version_info"),
  saveUpdaterEndpoint: (endpoint: string) =>
    call<VersionInfo>("save_updater_endpoint", { endpoint }),
  checkForUpdates: () => call<UpdateCheckResult>("check_for_updates"),
  installUpdate: () => call<UpdateInstallResult>("install_update"),
  relaunchApp: () => call<void>("relaunch_app"),
  onUpdateProgress: (cb: (payload: UpdateProgressEvent) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<UpdateProgressEvent>("poma://update-progress", (e) => cb(e.payload));
  },
};
