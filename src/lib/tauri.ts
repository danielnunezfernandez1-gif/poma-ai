import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import type {
  AppOverview,
  AuditLogEntry,
  AuthorizedFolder,
  AutomationCapabilityInfo,
  BackupRecord,
  ChatStreamChunk,
  ConversationRecord,
  DiscoveryResponse,
  FileEntry,
  FileReadResult,
  MessageRecord,
  OptimizationFinding,
  PendingAuthorization,
  ProjectAnalysis,
  ProviderConfig,
  SystemSnapshot,
  ToolPermission,
  UpdateCheckResult,
  UpdateInstallResult,
  UpdateProgressEvent,
  VersionInfo,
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

  listConversations: () => call<ConversationRecord[]>("list_conversations"),
  createConversation: (title: string | null, providerId: string, modelId: string) =>
    call<ConversationRecord>("create_conversation", { title, providerId, modelId }),
  getMessages: (conversationId: string) =>
    call<MessageRecord[]>("get_messages", { conversationId }),
  switchConversationModel: (conversationId: string, providerId: string, modelId: string) =>
    call<void>("switch_conversation_model", { conversationId, providerId, modelId }),
  deleteConversation: (conversationId: string) =>
    call<void>("delete_conversation", { conversationId }),
  cancelChatGeneration: (conversationId: string) =>
    call<void>("cancel_chat_generation", { conversationId }),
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

  listToolPermissions: () => call<ToolPermission[]>("list_tool_permissions"),
  setToolPermission: (toolName: string, mode: "ask" | "deny") =>
    call<void>("set_tool_permission", { toolName, mode }),
  listPendingAuthorizations: () => call<PendingAuthorization[]>("list_pending_authorizations"),
  approveAuthorization: (authId: string, operationHash: string) =>
    call<PendingAuthorization>("approve_authorization", { authId, operationHash }),
  denyAuthorization: (authId: string) => call<void>("deny_authorization", { authId }),
  listAuditLogs: (limit = 150) => call<AuditLogEntry[]>("list_audit_logs", { limit }),
  listBackups: (limit = 100) => call<BackupRecord[]>("list_backups", { limit }),
  restoreBackup: (backupId: string) => call<BackupRecord>("restore_backup", { backupId }),

  getSystemSnapshot: (includeProcesses = true, includeSoftware = false) =>
    call<SystemSnapshot>("get_system_snapshot", { includeProcesses, includeSoftware }),
  runOptimizerAnalysis: () =>
    call<[SystemSnapshot, OptimizationFinding[]]>("run_optimizer_analysis"),

  getAutomationsOverview: () => call<AutomationCapabilityInfo>("get_automations_overview"),

  openExternalUrl: async (url: string) => {
    if (isTauriRuntime()) {
      await openUrl(url);
    } else {
      window.open(url, "_blank", "noopener,noreferrer");
    }
  },

  onChatChunk: (cb: (chunk: ChatStreamChunk) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<ChatStreamChunk>("poma://chat-chunk", (e) => cb(e.payload));
  },

  onChatError: (cb: (payload: { conversation_id: string; error: string }) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen("poma://chat-error", (e) => cb(e.payload as { conversation_id: string; error: string }));
  },

  onChatCancelled: (cb: (payload: { conversation_id: string }) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen("poma://chat-cancelled", (e) => cb(e.payload as { conversation_id: string }));
  },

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
