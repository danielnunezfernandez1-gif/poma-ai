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
        "version": env!("CARGO_PKG_VERSION"),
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

#[tauri::command]
pub async fn start_ollama_service(state: State<'_, AppState>) -> PomaResult<String> {
    let base_url = state
        .db
        .get_provider("ollama-local")?
        .map(|p| p.base_url)
        .unwrap_or_else(|| "http://localhost:11434".into());
    crate::providers::ollama::OllamaProvider::start_local_service(&base_url).await
}

// --- Chat Projects & Conversations ---
#[tauri::command]
pub fn list_projects(state: State<'_, AppState>) -> PomaResult<Vec<crate::db::ChatProject>> {
    state.chat.list_projects()
}

#[tauri::command]
pub fn create_project(
    state: State<'_, AppState>,
    name: String,
    description: Option<String>,
) -> PomaResult<crate::db::ChatProject> {
    state.chat.create_project(name, description)
}

#[tauri::command]
pub fn rename_project(state: State<'_, AppState>, id: String, name: String) -> PomaResult<()> {
    state.chat.rename_project(&id, &name)
}

#[tauri::command]
pub fn delete_project(state: State<'_, AppState>, id: String) -> PomaResult<()> {
    state.chat.delete_project(&id)
}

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
    project_id: Option<String>,
) -> PomaResult<ConversationRecord> {
    state
        .chat
        .create_conversation(title, provider_id, model_id, project_id)
}

#[tauri::command]
pub fn rename_conversation(
    state: State<'_, AppState>,
    conversation_id: String,
    title: String,
) -> PomaResult<()> {
    state.chat.rename_conversation(&conversation_id, &title)
}

#[tauri::command]
pub fn move_conversation_to_project(
    state: State<'_, AppState>,
    conversation_id: String,
    project_id: Option<String>,
) -> PomaResult<()> {
    state
        .chat
        .move_conversation_to_project(&conversation_id, project_id)
}

#[tauri::command]
pub fn list_folder_access_requests(
    state: State<'_, AppState>,
    only_pending: Option<bool>,
) -> PomaResult<Vec<crate::db::FolderAccessRequestRecord>> {
    state
        .db
        .list_folder_access_requests(only_pending.unwrap_or(false))
}

#[tauri::command]
pub async fn resolve_folder_access_request(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: String,
    approved_paths: Vec<String>,
    read_only: Option<bool>,
) -> PomaResult<crate::db::FolderAccessRequestRecord> {
    state
        .chat
        .resolve_folder_access_request(app, request_id, approved_paths, read_only.unwrap_or(true))
        .await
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

// --- Poma System & Optimizer (async + spawn_blocking so UI never freezes) ---
#[tauri::command]
pub async fn get_system_snapshot(
    state: State<'_, AppState>,
    include_processes: Option<bool>,
    include_software: Option<bool>,
) -> PomaResult<SystemSnapshot> {
    let sys = state.system.clone();
    let inc_p = include_processes.unwrap_or(true);
    let inc_s = include_software.unwrap_or(false);
    tokio::task::spawn_blocking(move || sys.snapshot(inc_p, inc_s))
        .await
        .map_err(|e| crate::error::PomaError::Io(format!("System task error: {e}")))
}

#[tauri::command]
pub async fn run_optimizer_analysis(
    state: State<'_, AppState>,
) -> PomaResult<(SystemSnapshot, Vec<OptimizationFinding>)> {
    let sys = state.system.clone();
    tokio::task::spawn_blocking(move || {
        let snap = sys.snapshot(true, true);
        let findings = analyze_snapshot(&snap);
        (snap, findings)
    })
    .await
    .map_err(|e| crate::error::PomaError::Io(format!("Optimizer task error: {e}")))
}

#[tauri::command]
pub fn request_optimizer_fix(
    state: State<'_, AppState>,
    action_id: String,
    target: Option<String>,
) -> PomaResult<PendingAuthorization> {
    crate::optimizer::request_optimizer_fix(&state.guardian, &action_id, target.as_deref())
}

#[tauri::command]
pub fn execute_optimizer_fix(
    state: State<'_, AppState>,
    auth_id: String,
    action_id: String,
    target: Option<String>,
) -> PomaResult<crate::optimizer::OptimizerFixResult> {
    crate::optimizer::execute_optimizer_fix(
        &state.db,
        &state.guardian,
        &auth_id,
        &action_id,
        target.as_deref(),
    )
}

#[tauri::command]
pub async fn evaluate_system_alerts(
    state: State<'_, AppState>,
) -> PomaResult<Vec<crate::system::SystemAlert>> {
    let settings = state.db.get_all_settings()?;
    let thresholds = crate::system::AlertThresholds::from_settings(&settings);
    let sys = state.system.clone();
    tokio::task::spawn_blocking(move || {
        let snap = sys.snapshot(false, false);
        crate::system::evaluate_alerts(&snap, &thresholds)
    })
    .await
    .map_err(|e| crate::error::PomaError::Io(format!("Alerts task error: {e}")))
}

// --- Autostart (Windows / Linux login) ---
#[tauri::command]
pub fn get_autostart_enabled(app: AppHandle) -> PomaResult<bool> {
    use tauri_plugin_autostart::ManagerExt;
    app.autolaunch()
        .is_enabled()
        .map_err(|e| crate::error::PomaError::Io(format!("No se pudo consultar autostart: {e}")))
}

#[tauri::command]
pub fn set_autostart_enabled(app: AppHandle, enabled: bool) -> PomaResult<bool> {
    use tauri_plugin_autostart::ManagerExt;
    let mgr = app.autolaunch();
    if enabled {
        mgr.enable()
            .map_err(|e| crate::error::PomaError::Io(format!("No se pudo activar inicio automático: {e}")))?;
    } else {
        mgr.disable()
            .map_err(|e| crate::error::PomaError::Io(format!("No se pudo desactivar inicio automático: {e}")))?;
    }
    mgr.is_enabled()
        .map_err(|e| crate::error::PomaError::Io(format!("No se pudo verificar autostart: {e}")))
}

// --- Poma Automations (v0.2.0 full engine) ---
#[tauri::command]
pub fn get_automations_overview(state: State<'_, AppState>) -> PomaResult<AutomationCapabilityInfo> {
    state.automations.get_overview()
}

#[tauri::command]
pub fn create_automation(
    state: State<'_, AppState>,
    name: String,
    description: String,
    trigger_spec: String,
    steps: Vec<crate::automations::AutomationStep>,
    enabled: bool,
) -> PomaResult<crate::db::AutomationDefinition> {
    state
        .automations
        .create_automation(&name, &description, &trigger_spec, steps, enabled)
}

#[tauri::command]
pub fn toggle_automation(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> PomaResult<crate::db::AutomationDefinition> {
    state.automations.toggle_automation(&id, enabled)
}

#[tauri::command]
pub fn delete_automation(state: State<'_, AppState>, id: String) -> PomaResult<()> {
    state.automations.delete_automation(&id)
}

#[tauri::command]
pub async fn run_automation_now(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> PomaResult<crate::automations::AutomationRunResult> {
    state.automations.run_automation(Some(&app), &id).await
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
