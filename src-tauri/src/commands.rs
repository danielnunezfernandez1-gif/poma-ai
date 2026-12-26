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
use crate::providers::ollama::{OllamaProvider, OllamaPullManager, OllamaPullProgress};
use crate::providers::registry::{ExternalProviderDescriptor, ProviderRegistry};
use crate::providers::{ModelInfo, ProviderStatus};
use crate::system::{LhmStatus, SystemMonitor, SystemSnapshot};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_dialog::DialogExt;

pub struct AppState {
    pub db: Arc<Database>,
    pub guardian: Arc<GuardianEngine>,
    pub registry: Arc<ProviderRegistry>,
    pub chat: Arc<ChatService>,
    pub files: Arc<FilesService>,
    pub system: Arc<SystemMonitor>,
    pub vigilance: Arc<crate::vigilance::VigilanceService>,
    pub browser: Arc<crate::browser::BrowserService>,
    pub automations: Arc<AutomationsService>,
    pub ollama_pulls: Arc<OllamaPullManager>,
    pub app_data_dir: PathBuf,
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
    folder_id: Option<String>,
) -> PomaResult<ConversationRecord> {
    let t = title.unwrap_or_else(|| "Nueva conversación".to_string());
    state.db.create_conversation_in_folder(
        &t,
        &provider_id,
        &model_id,
        crate::chat::DEFAULT_SYSTEM_PROMPT,
        project_id.as_deref(),
        folder_id.as_deref(),
    )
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
    app: AppHandle,
    state: State<'_, AppState>,
    conversation_id: String,
) -> PomaResult<Option<String>> {
    let cancelled_turn = state.chat.cancel_generation(&conversation_id)?;
    let _ = app.emit(
        "poma://chat-cancelled",
        &serde_json::json!({
            "conversation_id": conversation_id,
            "turn_id": cancelled_turn,
        }),
    );
    Ok(cancelled_turn)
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

#[tauri::command]
pub fn request_create_directory(
    state: State<'_, AppState>,
    dir_path: String,
) -> PomaResult<PendingAuthorization> {
    state.files.request_create_directory(&dir_path)
}

#[tauri::command]
pub fn execute_create_directory(
    state: State<'_, AppState>,
    auth_id: String,
    dir_path: String,
) -> PomaResult<()> {
    state.files.execute_create_directory(&auth_id, &dir_path)
}

#[tauri::command]
pub fn request_move_file(
    state: State<'_, AppState>,
    src_path: String,
    dst_path: String,
) -> PomaResult<PendingAuthorization> {
    state.files.request_move_file(&src_path, &dst_path)
}

#[tauri::command]
pub fn execute_move_file(
    state: State<'_, AppState>,
    auth_id: String,
    src_path: String,
    dst_path: String,
) -> PomaResult<Option<String>> {
    state.files.execute_move_file(&auth_id, &src_path, &dst_path)
}

#[tauri::command]
pub fn request_batch_move(
    state: State<'_, AppState>,
    sources: Vec<String>,
    destination_dir: String,
    create_destination_dir: Option<bool>,
) -> PomaResult<PendingAuthorization> {
    state
        .files
        .request_batch_move(&sources, &destination_dir, create_destination_dir.unwrap_or(false))
}

#[tauri::command]
pub fn execute_batch_move(
    state: State<'_, AppState>,
    auth_id: String,
    sources: Vec<String>,
    destination_dir: String,
    create_destination_dir: Option<bool>,
) -> PomaResult<crate::files::BatchFileResult> {
    state.files.execute_batch_move(
        &auth_id,
        &sources,
        &destination_dir,
        create_destination_dir.unwrap_or(false),
    )
}

#[tauri::command]
pub fn request_batch_copy(
    state: State<'_, AppState>,
    sources: Vec<String>,
    destination_dir: String,
    create_destination_dir: Option<bool>,
) -> PomaResult<PendingAuthorization> {
    state
        .files
        .request_batch_copy(&sources, &destination_dir, create_destination_dir.unwrap_or(false))
}

#[tauri::command]
pub fn execute_batch_copy(
    state: State<'_, AppState>,
    auth_id: String,
    sources: Vec<String>,
    destination_dir: String,
    create_destination_dir: Option<bool>,
) -> PomaResult<crate::files::BatchFileResult> {
    state.files.execute_batch_copy(
        &auth_id,
        &sources,
        &destination_dir,
        create_destination_dir.unwrap_or(false),
    )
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
    state.db.set_tool_permission(&tool_name, &mode)?;
    if mode == "deny" || mode == "ask" {
        state.guardian.revoke_tool_scopes(&tool_name);
    }
    Ok(())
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
    remember_for_folder: Option<bool>,
) -> PomaResult<PendingAuthorization> {
    state.guardian.approve_authorization_with_scope(
        &auth_id,
        &operation_hash,
        remember_for_folder.unwrap_or(false),
    )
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
pub fn list_telemetry_logs(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> PomaResult<Vec<AuditLogEntry>> {
    state.db.list_telemetry_logs(limit.unwrap_or(100))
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
    if inc_s {
        crate::system::invalidate_thermal_cache();
    }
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

// --- v0.4.0 Ollama Stop & Model Manager ---
#[tauri::command]
pub async fn stop_ollama_service() -> PomaResult<String> {
    OllamaProvider::stop_local_service().await
}

#[tauri::command]
pub async fn pull_ollama_model(
    app: AppHandle,
    state: State<'_, AppState>,
    model_name: String,
) -> PomaResult<OllamaPullProgress> {
    let base_url = state
        .db
        .get_provider("ollama-local")?
        .map(|p| p.base_url)
        .unwrap_or_else(|| "http://localhost:11434".into());
    state
        .ollama_pulls
        .pull_model(&app, &base_url, &model_name)
        .await
}

#[tauri::command]
pub fn pause_ollama_pull(state: State<'_, AppState>, model_name: String) -> bool {
    state.ollama_pulls.pause(&model_name)
}

#[tauri::command]
pub fn cancel_ollama_pull(state: State<'_, AppState>, model_name: String) -> bool {
    state.ollama_pulls.cancel(&model_name)
}

#[tauri::command]
pub async fn delete_ollama_model(
    state: State<'_, AppState>,
    model_name: String,
) -> PomaResult<String> {
    let base_url = state
        .db
        .get_provider("ollama-local")?
        .map(|p| p.base_url)
        .unwrap_or_else(|| "http://localhost:11434".into());
    let msg = OllamaProvider::delete_local_model(&base_url, &model_name).await?;
    let hash = crate::guardian::policy::compute_operation_hash(
        "ollama",
        "delete_model",
        &model_name,
        &serde_json::json!({ "model": model_name }).to_string(),
    );
    let _ = state.db.insert_audit(
        "user",
        "ollama",
        "delete_model",
        Some(&model_name),
        &hash,
        "medium",
        "executed",
        &msg,
        None,
        None,
    );
    Ok(msg)
}

// --- v0.4.0 Nested Project Folders ---
#[tauri::command]
pub fn list_project_folders(state: State<'_, AppState>) -> PomaResult<Vec<crate::db::ProjectFolder>> {
    state.db.list_project_folders()
}

#[tauri::command]
pub fn create_project_folder(
    state: State<'_, AppState>,
    project_id: String,
    name: String,
) -> PomaResult<crate::db::ProjectFolder> {
    state.db.create_project_folder(&project_id, &name)
}

#[tauri::command]
pub fn rename_project_folder(
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> PomaResult<()> {
    state.db.rename_project_folder(&id, &name)
}

#[tauri::command]
pub fn delete_project_folder(state: State<'_, AppState>, id: String) -> PomaResult<()> {
    state.db.delete_project_folder(&id)
}

#[tauri::command]
pub fn move_conversation_to_folder(
    state: State<'_, AppState>,
    conversation_id: String,
    project_id: Option<String>,
    folder_id: Option<String>,
) -> PomaResult<()> {
    state
        .db
        .set_conversation_folder(&conversation_id, project_id.as_deref(), folder_id.as_deref())
}

// --- v0.4.0 LibreHardwareMonitor Lifecycle ---
#[tauri::command]
pub async fn get_lhm_status(state: State<'_, AppState>) -> PomaResult<LhmStatus> {
    let custom = state.db.get_setting("lhm_exe_path")?.unwrap_or_default();
    tokio::task::spawn_blocking(move || crate::system::get_lhm_status(Some(&custom)))
        .await
        .map_err(|e| crate::error::PomaError::Io(format!("Task error: {e}")))
}

#[tauri::command]
pub async fn start_lhm_service(state: State<'_, AppState>) -> PomaResult<String> {
    let custom = state.db.get_setting("lhm_exe_path")?.unwrap_or_default();
    tokio::task::spawn_blocking(move || crate::system::start_lhm_service(Some(&custom)))
        .await
        .map_err(|e| crate::error::PomaError::Io(format!("Task error: {e}")))?
}

#[tauri::command]
pub async fn stop_lhm_service() -> PomaResult<String> {
    tokio::task::spawn_blocking(crate::system::stop_lhm_service)
        .await
        .map_err(|e| crate::error::PomaError::Io(format!("Task error: {e}")))?
}

#[tauri::command]
pub async fn pick_lhm_exe_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
) -> PomaResult<Option<String>> {
    let picked = tokio::task::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("Seleccionar LibreHardwareMonitor.exe")
            .add_filter("Ejecutable Windows", &["exe"])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| crate::error::PomaError::Io(format!("Dialog error: {e}")))?;

    if let Some(fp) = picked {
        if let Ok(path) = fp.into_path() {
            let s = path.to_string_lossy().to_string();
            state.db.set_setting("lhm_exe_path", &s)?;
            return Ok(Some(s));
        }
    }
    Ok(None)
}

// --- v0.4.0 Native Dialogs & Custom MP3 Notification Sounds ---
#[tauri::command]
pub async fn pick_folder_dialog(app: AppHandle) -> PomaResult<Option<String>> {
    let picked = tokio::task::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("Seleccionar carpeta para Poma Guardian")
            .blocking_pick_folder()
    })
    .await
    .map_err(|e| crate::error::PomaError::Io(format!("Dialog error: {e}")))?;

    if let Some(fp) = picked {
        if let Ok(path) = fp.into_path() {
            return Ok(Some(path.to_string_lossy().to_string()));
        }
    }
    Ok(None)
}

#[tauri::command]
pub async fn pick_mp3_file_dialog(app: AppHandle) -> PomaResult<Option<String>> {
    let picked = tokio::task::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("Seleccionar sonido de notificación (.mp3)")
            .add_filter("Audio MP3", &["mp3"])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| crate::error::PomaError::Io(format!("Dialog error: {e}")))?;

    if let Some(fp) = picked {
        if let Ok(path) = fp.into_path() {
            return Ok(Some(path.to_string_lossy().to_string()));
        }
    }
    Ok(None)
}

#[tauri::command]
pub fn import_notification_sound(
    state: State<'_, AppState>,
    source_path: String,
) -> PomaResult<String> {
    let src = std::path::PathBuf::from(source_path.trim());
    if !src.exists() || !src.is_file() {
        return Err(crate::error::PomaError::NotFound(
            "El archivo de audio seleccionado no existe.".into(),
        ));
    }
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    if ext != "mp3" {
        return Err(crate::error::PomaError::Validation(
            "Solo se admiten archivos .mp3 para sonidos de notificación.".into(),
        ));
    }
    let meta = std::fs::metadata(&src)?;
    if meta.len() > 8 * 1024 * 1024 {
        return Err(crate::error::PomaError::Validation(
            "El archivo .mp3 supera el límite de 8 MB.".into(),
        ));
    }
    let sounds_dir = state.app_data_dir.join("sounds");
    std::fs::create_dir_all(&sounds_dir)?;
    let stem = src
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("sonido")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(24)
        .collect::<String>();
    let stored_name = format!(
        "{}-{}.mp3",
        if stem.is_empty() { "sonido" } else { &stem },
        &uuid::Uuid::new_v4().to_string()[..8]
    );
    let dest = sounds_dir.join(&stored_name);
    std::fs::copy(&src, &dest)?;
    Ok(stored_name)
}

#[tauri::command]
pub fn load_sound_data_url(
    state: State<'_, AppState>,
    stored_name: String,
) -> PomaResult<String> {
    let clean = std::path::Path::new(stored_name.trim())
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| crate::error::PomaError::Validation("Nombre de sonido inválido.".into()))?;
    let path = state.app_data_dir.join("sounds").join(clean);
    if !path.exists() {
        return Err(crate::error::PomaError::NotFound(
            "Archivo de sonido no encontrado.".into(),
        ));
    }
    let bytes = std::fs::read(&path)?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(format!("data:audio/mpeg;base64,{b64}"))
}

// --- v0.5.0: Chat Activity History ---
#[tauri::command]
pub fn list_chat_activity(
    state: State<'_, AppState>,
    conversation_id: String,
    limit: Option<i64>,
) -> PomaResult<Vec<crate::db::ChatActivityEvent>> {
    state.db.list_chat_activity(&conversation_id, limit.unwrap_or(150))
}

#[tauri::command]
pub fn list_recent_chat_activity(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> PomaResult<Vec<crate::db::ChatActivityEvent>> {
    state.db.list_recent_chat_activity(limit.unwrap_or(200))
}

// --- v0.5.0: Poma Vigilance Patterns & Diagnostics ---
#[tauri::command]
pub fn get_vigilance_report(
    state: State<'_, AppState>,
) -> PomaResult<crate::vigilance::VigilanceReport> {
    state.vigilance.build_report(&state.db)
}

#[tauri::command]
pub fn clear_vigilance_history(state: State<'_, AppState>) -> PomaResult<()> {
    state.db.clear_vigilance_history()
}

// --- v0.5.0: Thermal Diagnostics (LHM sensors) ---
#[tauri::command]
pub async fn get_thermal_diagnostics() -> PomaResult<Vec<crate::system::ThermalSensorInfo>> {
    tokio::task::spawn_blocking(crate::system::get_thermal_diagnostics)
        .await
        .map_err(|e| crate::error::PomaError::Io(format!("Task error: {e}")))
}

// --- v0.5.0: Ollama Live Online Catalog Search ---
#[tauri::command]
pub async fn search_ollama_library(
    state: State<'_, AppState>,
    query: String,
) -> PomaResult<Vec<crate::providers::ollama::OnlineCatalogModel>> {
    let cache_key = format!("search:{}", query.trim().to_lowercase());
    if let Ok(Some(cached)) = state.db.get_ollama_catalog_cache(&cache_key, 43_200) {
        if let Ok(parsed) = serde_json::from_str::<Vec<crate::providers::ollama::OnlineCatalogModel>>(&cached) {
            return Ok(parsed);
        }
    }
    let items = OllamaProvider::search_library_online(&query).await?;
    if let Ok(json) = serde_json::to_string(&items) {
        let _ = state.db.set_ollama_catalog_cache(&cache_key, &json);
    }
    Ok(items)
}

// --- v0.5.0: Hotkey Conflict Checker & Global Shortcut Sync ---
#[tauri::command]
pub fn check_hotkey_conflicts(
    state: State<'_, AppState>,
    combo: String,
    ignore_id: Option<String>,
) -> PomaResult<crate::automations::HotkeyConflictReport> {
    Ok(crate::automations::check_hotkey_conflicts(
        &state.db,
        &combo,
        ignore_id.as_deref(),
    ))
}

#[tauri::command]
pub fn sync_automation_hotkeys(
    app: AppHandle,
    state: State<'_, AppState>,
) -> PomaResult<Vec<String>> {
    Ok(crate::sync_global_hotkeys(&app, &state.db))
}

// --- v0.5.0: Web Research (Guardian-gated) ---
#[tauri::command]
pub async fn web_search_command(
    state: State<'_, AppState>,
    query: String,
    max_results: Option<usize>,
) -> PomaResult<Vec<crate::web::WebSearchResult>> {
    state.guardian.ensure_tool_allowed("web.search")?;
    crate::web::web_search(&query, max_results.unwrap_or(5)).await
}

// --- v0.5.0: Browser Profiles, Permissions, Actions, Extensions & Optimization ---
#[tauri::command]
pub fn discover_browser_profiles(
    state: State<'_, AppState>,
) -> PomaResult<Vec<crate::browser::profiles::DiscoveredBrowserProfile>> {
    Ok(crate::browser::profiles::discover_browser_profiles(&state.app_data_dir))
}

#[tauri::command]
pub fn list_authorized_browser_profiles(
    state: State<'_, AppState>,
) -> PomaResult<Vec<crate::db::AuthorizedBrowserProfile>> {
    state.db.list_authorized_browser_profiles()
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn authorize_browser_profile(
    state: State<'_, AppState>,
    browser_kind: String,
    browser_name: String,
    profile_id: String,
    profile_name: String,
    profile_path: String,
    is_managed: bool,
    can_read: bool,
    can_interact: bool,
    can_extensions: bool,
    can_optimize: bool,
) -> PomaResult<crate::db::AuthorizedBrowserProfile> {
    state.db.upsert_authorized_browser_profile(
        &browser_kind,
        &browser_name,
        &profile_id,
        &profile_name,
        &profile_path,
        is_managed,
        can_read,
        can_interact,
        can_extensions,
        can_optimize,
    )
}

#[tauri::command]
pub fn remove_authorized_browser_profile(
    state: State<'_, AppState>,
    id: String,
) -> PomaResult<()> {
    state.db.remove_authorized_browser_profile(&id)
}

#[tauri::command]
pub fn list_browser_access_requests(
    state: State<'_, AppState>,
    only_pending: Option<bool>,
) -> PomaResult<Vec<crate::db::BrowserAccessRequestRecord>> {
    state.db.list_browser_access_requests(only_pending.unwrap_or(false))
}

#[tauri::command]
pub fn resolve_browser_access_request(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: String,
    approved: bool,
    can_read: Option<bool>,
    can_interact: Option<bool>,
    can_extensions: Option<bool>,
    can_optimize: Option<bool>,
) -> PomaResult<Option<crate::db::BrowserAccessRequestRecord>> {
    let resolved = state.db.resolve_browser_access_request(&request_id, approved)?;
    if let Some(ref r) = resolved {
        if approved {
            let _ = state.db.upsert_authorized_browser_profile(
                &r.browser_kind,
                &r.browser_kind,
                &r.profile_id,
                &r.profile_name,
                &r.profile_path,
                r.profile_id == "poma-managed",
                can_read.unwrap_or(true),
                can_interact.unwrap_or(false),
                can_extensions.unwrap_or(false),
                can_optimize.unwrap_or(false),
            );
        }
        let _ = app.emit("poma://browser-access-resolved", r);
    }
    Ok(resolved)
}

#[tauri::command]
pub fn get_browser_bridge_status(
    state: State<'_, AppState>,
) -> PomaResult<crate::browser::bridge::BridgeStatus> {
    Ok(state.browser.bridge.status())
}

#[tauri::command]
pub fn list_browser_extensions(
    profile_path: String,
) -> PomaResult<Vec<crate::browser::extensions::BrowserExtensionInfo>> {
    Ok(crate::browser::extensions::list_profile_extensions(
        std::path::Path::new(&profile_path),
    ))
}

#[tauri::command]
pub fn analyze_browser_profile(
    profile_path: String,
) -> PomaResult<crate::browser::extensions::BrowserOptimizationReport> {
    Ok(crate::browser::extensions::analyze_browser_optimization(
        std::path::Path::new(&profile_path),
    ))
}

#[tauri::command]
pub fn clean_browser_profile_caches(
    state: State<'_, AppState>,
    browser_kind: String,
    profile_path: String,
) -> PomaResult<u64> {
    state.guardian.ensure_tool_allowed("browser.optimize")?;
    if crate::browser::is_browser_process_running(&browser_kind) {
        return Err(crate::error::PomaError::Validation(
            "Cierra el navegador antes de limpiar sus cachés para evitar archivos bloqueados.".into(),
        ));
    }
    crate::browser::extensions::clean_browser_safe_caches(std::path::Path::new(&profile_path))
}

#[tauri::command]
pub fn get_extension_store_search_url(browser_kind: String, query: String) -> PomaResult<String> {
    Ok(crate::browser::extensions::store_search_url(&browser_kind, &query))
}

#[tauri::command]
pub async fn execute_browser_action(
    state: State<'_, AppState>,
    auth_id: String,
    browser_kind: String,
    profile_path: String,
    action: String,
    url: String,
    selector: String,
    text: String,
) -> PomaResult<String> {
    let auth_profiles = state.db.list_authorized_browser_profiles()?;
    let Some(prof) = auth_profiles.iter().find(|p| p.profile_path == profile_path && p.can_interact) else {
        return Err(crate::error::PomaError::GuardianDenied(
            "Este perfil de navegador no tiene permiso para interactuar.".into(),
        ));
    };
    let params_json = serde_json::json!({
        "profile_id": prof.id,
        "browser": prof.browser_name,
        "action": action,
        "url": url,
        "selector": selector,
        "text": text,
    })
    .to_string();
    let target_label = if url.is_empty() { prof.profile_name.clone() } else { url.clone() };
    let _hash = state.guardian.consume_authorization(
        &auth_id,
        "browser.interact",
        &action,
        &target_label,
        &params_json,
    )?;
    let port = state.browser.cdp.ensure_session(
        &browser_kind,
        std::path::Path::new(&profile_path),
        None,
    )?;
    state
        .browser
        .cdp
        .perform_action(
            port,
            &crate::browser::cdp::CdpActionSpec {
                action,
                url: if url.is_empty() { None } else { Some(url) },
                selector: if selector.is_empty() { None } else { Some(selector) },
                text: if text.is_empty() { None } else { Some(text) },
            },
        )
        .await
}

#[tauri::command]
pub fn close_managed_browser_sessions(state: State<'_, AppState>) -> PomaResult<()> {
    state.browser.close_all_sessions();
    Ok(())
}

