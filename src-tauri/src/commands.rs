use crate::automations::{AutomationCapabilityInfo, AutomationsService};
use crate::chat::ChatService;
use crate::db::{
    AuditLogEntry, AuthorizedFolder, BackupRecord, ConversationRecord, Database, MessageRecord,
    ProviderConfig, ToolPermission,
};
use crate::error::PomaResult;
use crate::files::{FileEntry, FileReadResult, FilesService, ProjectAnalysis};
use crate::guardian::{GuardianEngine, PendingAuthorization};
use crate::optimizer::{analyze_snapshot, OptimizationFinding};
use crate::providers::registry::{ExternalProviderDescriptor, ProviderRegistry};
use crate::providers::{ModelInfo, ProviderStatus};
use crate::system::{SystemMonitor, SystemSnapshot};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tauri::{AppHandle, State};

pub struct AppState {
    pub db: Arc<Database>,
    pub guardian: Arc<GuardianEngine>,
    pub registry: Arc<ProviderRegistry>,
    pub chat: Arc<ChatService>,
    pub files: Arc<FilesService>,
    pub system: Arc<SystemMonitor>,
    pub automations: Arc<AutomationsService>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryResponse {
    pub statuses: Vec<ProviderStatus>,
    pub models: Vec<ModelInfo>,
    pub external_adapters: Vec<ExternalProviderDescriptor>,
}

// --- General / Persistence ---
#[tauri::command]
pub fn get_app_overview(state: State<'_, AppState>) -> PomaResult<serde_json::Value> {
    let counts = state.db.counts()?;
    let settings = state.db.get_all_settings()?;
    Ok(serde_json::json!({
        "name": "Poma AI",
        "version": "0.1.0",
        "platform": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "counts": counts,
        "settings": settings,
    }))
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> PomaResult<HashMap<String, String>> {
    state.db.get_all_settings()
}

#[tauri::command]
pub fn set_setting(state: State<'_, AppState>, key: String, value: String) -> PomaResult<()> {
    state.db.set_setting(&key, &value)
}

#[tauri::command]
pub fn export_app_data(state: State<'_, AppState>) -> PomaResult<String> {
    state.db.export_all_json()
}

#[tauri::command]
pub fn wipe_app_data(state: State<'_, AppState>) -> PomaResult<()> {
    state.db.wipe_all_data()
}

// --- Providers & Ollama ---
#[tauri::command]
pub fn list_providers(state: State<'_, AppState>) -> PomaResult<Vec<ProviderConfig>> {
    state.registry.list_configs()
}

#[tauri::command]
pub fn update_provider_url(
    state: State<'_, AppState>,
    provider_id: String,
    base_url: String,
) -> PomaResult<ProviderConfig> {
    state.db.update_provider_url(&provider_id, &base_url)
}

#[tauri::command]
pub async fn discover_providers_and_models(
    state: State<'_, AppState>,
) -> PomaResult<DiscoveryResponse> {
    let (statuses, models) = state.registry.discover_all_models().await?;
    Ok(DiscoveryResponse {
        statuses,
        models,
        external_adapters: ProviderRegistry::planned_external_providers(),
    })
}

#[tauri::command]
pub fn select_default_model(
    state: State<'_, AppState>,
    provider_id: String,
    model_id: String,
) -> PomaResult<()> {
    state.db.set_setting("last_selected_provider", &provider_id)?;
    state.db.set_setting("last_selected_model", &model_id)?;
    Ok(())
}

// --- Chat ---
#[tauri::command]
pub fn list_conversations(state: State<'_, AppState>) -> PomaResult<Vec<ConversationRecord>> {
    state.chat.list_conversations()
}

#[tauri::command]
pub fn create_conversation(
    state: State<'_, AppState>,
    title: Option<String>,
    provider_id: String,
    model_id: String,
) -> PomaResult<ConversationRecord> {
    state.chat.create_conversation(title, provider_id, model_id)
}

#[tauri::command]
pub fn get_messages(
    state: State<'_, AppState>,
    conversation_id: String,
) -> PomaResult<Vec<MessageRecord>> {
    state.chat.get_messages(&conversation_id)
}

#[tauri::command]
pub fn switch_conversation_model(
    state: State<'_, AppState>,
    conversation_id: String,
    provider_id: String,
    model_id: String,
) -> PomaResult<()> {
    state.chat.switch_model(&conversation_id, &provider_id, &model_id)
}

#[tauri::command]
pub fn delete_conversation(
    state: State<'_, AppState>,
    conversation_id: String,
) -> PomaResult<()> {
    state.chat.delete_conversation(&conversation_id)
}

#[tauri::command]
pub fn cancel_chat_generation(
    state: State<'_, AppState>,
    conversation_id: String,
) -> PomaResult<()> {
    state.chat.cancel_generation(&conversation_id)
}

#[tauri::command]
pub async fn send_chat_message(
    app: AppHandle,
    state: State<'_, AppState>,
    conversation_id: String,
    content: String,
    provider_id: String,
    model_id: String,
    regenerate: bool,
) -> PomaResult<MessageRecord> {
    state
        .chat
        .send_message(app, conversation_id, content, provider_id, model_id, regenerate)
        .await
}

// --- Poma Files ---
#[tauri::command]
pub fn list_authorized_folders(state: State<'_, AppState>) -> PomaResult<Vec<AuthorizedFolder>> {
    state.files.list_authorized_folders()
}

#[tauri::command]
pub fn authorize_folder(
    state: State<'_, AppState>,
    path: String,
    label: String,
    read_only: bool,
) -> PomaResult<AuthorizedFolder> {
    state.files.authorize_folder(&path, &label, read_only)
}

#[tauri::command]
pub fn remove_authorized_folder(state: State<'_, AppState>, id: String) -> PomaResult<()> {
    state.files.remove_authorized_folder(&id)
}

#[tauri::command]
pub fn list_directory(state: State<'_, AppState>, dir_path: String) -> PomaResult<Vec<FileEntry>> {
    state.files.list_directory(&dir_path)
}

#[tauri::command]
pub fn search_files(
    state: State<'_, AppState>,
    root_path: String,
    query: String,
    limit: Option<usize>,
) -> PomaResult<Vec<FileEntry>> {
    state.files.search_files(&root_path, &query, limit.unwrap_or(50))
}

#[tauri::command]
pub fn read_authorized_file(
    state: State<'_, AppState>,
    file_path: String,
) -> PomaResult<FileReadResult> {
    state.files.read_file(&file_path)
}

#[tauri::command]
pub fn analyze_project_dir(
    state: State<'_, AppState>,
    root_path: String,
) -> PomaResult<ProjectAnalysis> {
    state.files.analyze_project(&root_path)
}

#[tauri::command]
pub fn request_write_file(
    state: State<'_, AppState>,
    file_path: String,
    content: String,
) -> PomaResult<PendingAuthorization> {
    state.files.request_write_file(&file_path, &content)
}

#[tauri::command]
pub fn execute_write_file(
    state: State<'_, AppState>,
    auth_id: String,
    file_path: String,
    content: String,
) -> PomaResult<Option<String>> {
    state.files.execute_write_file(&auth_id, &file_path, &content)
}

#[tauri::command]
pub fn request_delete_file(
    state: State<'_, AppState>,
    file_path: String,
) -> PomaResult<PendingAuthorization> {
    state.files.request_delete_file(&file_path)
}

#[tauri::command]
pub fn execute_delete_file(
    state: State<'_, AppState>,
    auth_id: String,
    file_path: String,
) -> PomaResult<String> {
    state.files.execute_delete_file(&auth_id, &file_path)
}

// --- Poma Guardian ---
#[tauri::command]
pub fn list_tool_permissions(state: State<'_, AppState>) -> PomaResult<Vec<ToolPermission>> {
    state.db.list_tool_permissions()
}

#[tauri::command]
pub fn set_tool_permission(
    state: State<'_, AppState>,
    tool_name: String,
    mode: String,
) -> PomaResult<()> {
    state.db.set_tool_permission(&tool_name, &mode)
}

#[tauri::command]
pub fn list_pending_authorizations(
    state: State<'_, AppState>,
) -> PomaResult<Vec<PendingAuthorization>> {
    state.guardian.list_pending()
}

#[tauri::command]
pub fn approve_authorization(
    state: State<'_, AppState>,
    auth_id: String,
    operation_hash: String,
) -> PomaResult<PendingAuthorization> {
    state.guardian.approve_authorization(&auth_id, &operation_hash)
}

#[tauri::command]
pub fn deny_authorization(state: State<'_, AppState>, auth_id: String) -> PomaResult<()> {
    state.guardian.deny_authorization(&auth_id)
}

#[tauri::command]
pub fn list_audit_logs(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> PomaResult<Vec<AuditLogEntry>> {
    state.db.list_audit_logs(limit.unwrap_or(150))
}

#[tauri::command]
pub fn list_backups(state: State<'_, AppState>, limit: Option<i64>) -> PomaResult<Vec<BackupRecord>> {
    state.db.list_backups(limit.unwrap_or(100))
}

#[tauri::command]
pub fn restore_backup(state: State<'_, AppState>, backup_id: String) -> PomaResult<BackupRecord> {
    state.guardian.restore_backup(&backup_id)
}

// --- Poma System & Optimizer ---
#[tauri::command]
pub fn get_system_snapshot(
    state: State<'_, AppState>,
    include_processes: Option<bool>,
    include_software: Option<bool>,
) -> SystemSnapshot {
    state.system.snapshot(
        include_processes.unwrap_or(true),
        include_software.unwrap_or(false),
    )
}

#[tauri::command]
pub fn run_optimizer_analysis(
    state: State<'_, AppState>,
) -> (SystemSnapshot, Vec<OptimizationFinding>) {
    let snap = state.system.snapshot(true, true);
    let findings = analyze_snapshot(&snap);
    (snap, findings)
}

// --- Poma Automations (v0.1.0 architecture) ---
#[tauri::command]
pub fn get_automations_overview(state: State<'_, AppState>) -> PomaResult<AutomationCapabilityInfo> {
    state.automations.get_overview()
}

// --- Version & In-App Auto-Updater ---
#[tauri::command]
pub fn get_version_info(
    app: AppHandle,
    state: State<'_, AppState>,
) -> crate::updater::VersionInfo {
    crate::updater::get_version_info(&app, &state.db)
}

#[tauri::command]
pub fn save_updater_endpoint(
    app: AppHandle,
    state: State<'_, AppState>,
    endpoint: String,
) -> PomaResult<crate::updater::VersionInfo> {
    crate::updater::save_updater_endpoint(&app, &state.db, &endpoint)
}

#[tauri::command]
pub async fn check_for_updates(
    app: AppHandle,
    state: State<'_, AppState>,
) -> PomaResult<crate::updater::UpdateCheckResult> {
    crate::updater::check_for_updates(&app, &state.db).await
}

#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    state: State<'_, AppState>,
) -> PomaResult<crate::updater::UpdateInstallResult> {
    crate::updater::install_update(&app, &state.db).await
}

#[tauri::command]
pub fn relaunch_app(app: AppHandle) {
    app.restart();
}
