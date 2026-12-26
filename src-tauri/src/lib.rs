pub mod automations;
pub mod chat;
pub mod commands;
pub mod db;
pub mod error;
pub mod files;
pub mod guardian;
pub mod optimizer;
pub mod providers;
pub mod system;
pub mod updater;

use automations::AutomationsService;
use chat::ChatService;
use commands::AppState;
use db::Database;
use files::FilesService;
use guardian::GuardianEngine;
use providers::registry::ProviderRegistry;
use std::sync::Arc;
use system::SystemMonitor;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::current_dir().unwrap_or_default().join("poma-data"));
            std::fs::create_dir_all(&app_data_dir)?;

            let db_path = app_data_dir.join("poma_ai.sqlite");
            let db = Arc::new(Database::open(&db_path).map_err(|e| std::io::Error::other(e.to_string()))?);
            let guardian = Arc::new(
                GuardianEngine::new(db.clone(), &app_data_dir)
                    .map_err(|e| std::io::Error::other(e.to_string()))?,
            );
            let registry = Arc::new(ProviderRegistry::new(db.clone()));
            let chat = Arc::new(ChatService::new(db.clone(), registry.clone()));
            let files = Arc::new(FilesService::new(db.clone(), guardian.clone()));
            let system = Arc::new(SystemMonitor::new());
            let automations = Arc::new(AutomationsService::new(db.clone()));

            app.manage(AppState {
                db,
                guardian,
                registry,
                chat,
                files,
                system,
                automations,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_overview,
            commands::get_settings,
            commands::set_setting,
            commands::export_app_data,
            commands::wipe_app_data,
            commands::list_providers,
            commands::update_provider_url,
            commands::discover_providers_and_models,
            commands::select_default_model,
            commands::list_conversations,
            commands::create_conversation,
            commands::get_messages,
            commands::switch_conversation_model,
            commands::delete_conversation,
            commands::cancel_chat_generation,
            commands::send_chat_message,
            commands::list_authorized_folders,
            commands::authorize_folder,
            commands::remove_authorized_folder,
            commands::list_directory,
            commands::search_files,
            commands::read_authorized_file,
            commands::analyze_project_dir,
            commands::request_write_file,
            commands::execute_write_file,
            commands::request_delete_file,
            commands::execute_delete_file,
            commands::list_tool_permissions,
            commands::set_tool_permission,
            commands::list_pending_authorizations,
            commands::approve_authorization,
            commands::deny_authorization,
            commands::list_audit_logs,
            commands::list_backups,
            commands::restore_backup,
            commands::get_system_snapshot,
            commands::run_optimizer_analysis,
            commands::get_automations_overview,
            commands::get_version_info,
            commands::save_updater_endpoint,
            commands::check_for_updates,
            commands::install_update,
            commands::relaunch_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Poma AI");
}
