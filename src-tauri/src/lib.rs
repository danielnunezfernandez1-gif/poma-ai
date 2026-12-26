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
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use system::{evaluate_alerts, AlertThresholds, SystemMonitor};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_notification::NotificationExt;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--background"]),
        ))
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
            let automations = Arc::new(AutomationsService::new(
                db.clone(),
                guardian.clone(),
                system.clone(),
                registry.clone(),
            ));

            // If launched silently at OS startup with --background, hide main window
            if std::env::args().any(|a| a == "--background") {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.hide();
                }
            }

            // Lightweight system tray icon for background monitoring mode
            if let (Ok(open_item), Ok(quit_item)) = (
                MenuItem::with_id(app, "tray_open", "Abrir Poma AI", true, None::<&str>),
                MenuItem::with_id(app, "tray_quit", "Salir completamente", true, None::<&str>),
            ) {
                if let Ok(menu) = Menu::with_items(app, &[&open_item, &quit_item]) {
                    let mut tray_builder = TrayIconBuilder::new()
                        .menu(&menu)
                        .tooltip("Poma AI — Control Local")
                        .on_menu_event(|app_handle, event| match event.id.as_ref() {
                            "tray_open" => {
                                if let Some(w) = app_handle.get_webview_window("main") {
                                    let _ = w.show();
                                    let _ = w.set_focus();
                                }
                            }
                            "tray_quit" => {
                                app_handle.exit(0);
                            }
                            _ => {}
                        })
                        .on_tray_icon_event(|tray, event| {
                            if let TrayIconEvent::Click {
                                button: MouseButton::Left,
                                button_state: MouseButtonState::Up,
                                ..
                            } = event
                            {
                                if let Some(w) = tray.app_handle().get_webview_window("main") {
                                    let _ = w.show();
                                    let _ = w.set_focus();
                                }
                            }
                        });
                    if let Some(icon) = app.default_window_icon() {
                        tray_builder = tray_builder.icon(icon.clone());
                    }
                    let _ = tray_builder.build(app);
                }
            }

            // Spawn low-resource background monitor + automation scheduler
            let bg_app = app.handle().clone();
            let bg_db = db.clone();
            let bg_sys = system.clone();
            let bg_auto = automations.clone();
            tauri::async_runtime::spawn(async move {
                let mut last_notified: HashMap<String, Instant> = HashMap::new();
                let mut last_auto_run: HashMap<String, Instant> = HashMap::new();

                loop {
                    let settings = bg_db.get_all_settings().unwrap_or_default();
                    let bg_enabled = settings
                        .get("background_monitoring_enabled")
                        .map(|v| v == "true")
                        .unwrap_or(false);
                    let notify_enabled = settings
                        .get("alert_notifications_enabled")
                        .map(|v| v != "false")
                        .unwrap_or(true);
                    let interval_ms: u64 = settings
                        .get("background_interval_ms")
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(15_000)
                        .clamp(5_000, 120_000);

                    if bg_enabled {
                        // Ultra-lightweight snapshot: no process table or installed software scan
                        let snap = bg_sys.snapshot(false, false);
                        let thresholds = AlertThresholds::from_settings(&settings);
                        let alerts = evaluate_alerts(&snap, &thresholds);
                        let _ = bg_app.emit("poma://system-alerts", &alerts);

                        if notify_enabled {
                            let now = Instant::now();
                            for alert in &alerts {
                                let key = format!("{}:{}", alert.component, alert.metric);
                                let cooled_down = last_notified
                                    .get(&key)
                                    .map(|t| now.duration_since(*t) >= Duration::from_secs(60))
                                    .unwrap_or(true);
                                if cooled_down {
                                    last_notified.insert(key, now);
                                    let _ = bg_app
                                        .notification()
                                        .builder()
                                        .title(&alert.title)
                                        .body(&alert.message)
                                        .show();
                                }
                            }
                        }

                        // Evaluate active threshold/interval automations
                        if let Ok(defs) = bg_db.list_automations() {
                            let now = Instant::now();
                            for def in defs.into_iter().filter(|d| d.enabled) {
                                let spec = def.trigger_spec.trim().to_lowercase();
                                let should_run = if let Some(mins_str) = spec.strip_prefix("interval:") {
                                    let mins = mins_str.trim().parse::<u64>().unwrap_or(60).max(1);
                                    last_auto_run
                                        .get(&def.id)
                                        .map(|t| now.duration_since(*t) >= Duration::from_secs(mins * 60))
                                        .unwrap_or(false)
                                } else if spec == "threshold:cpu>90" {
                                    snap.cpu.usage_percent >= 90.0
                                        && last_auto_run
                                            .get(&def.id)
                                            .map(|t| now.duration_since(*t) >= Duration::from_secs(300))
                                            .unwrap_or(true)
                                } else if spec == "threshold:ram>90" {
                                    snap.memory.usage_percent >= 90.0
                                        && last_auto_run
                                            .get(&def.id)
                                            .map(|t| now.duration_since(*t) >= Duration::from_secs(300))
                                            .unwrap_or(true)
                                } else if spec == "threshold:disk>90" {
                                    snap.disks.iter().any(|d| d.usage_percent >= 90.0)
                                        && last_auto_run
                                            .get(&def.id)
                                            .map(|t| now.duration_since(*t) >= Duration::from_secs(600))
                                            .unwrap_or(true)
                                } else {
                                    false
                                };

                                if !last_auto_run.contains_key(&def.id) && spec.starts_with("interval:") {
                                    last_auto_run.insert(def.id.clone(), now);
                                }

                                if should_run {
                                    last_auto_run.insert(def.id.clone(), now);
                                    if let Ok(res) = bg_auto.run_automation(&def.id).await {
                                        let _ = bg_app.emit("poma://automation-ran", &res);
                                        if notify_enabled {
                                            let _ = bg_app
                                                .notification()
                                                .builder()
                                                .title(&format!("Poma Automation: {}", res.name))
                                                .body(&res.summary)
                                                .show();
                                        }
                                    }
                                }
                            }
                        }

                        tokio::time::sleep(Duration::from_millis(interval_ms)).await;
                    } else {
                        tokio::time::sleep(Duration::from_secs(10)).await;
                    }
                }
            });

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
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                let minimize = state
                    .db
                    .get_setting("minimize_to_tray")
                    .ok()
                    .flatten()
                    .map(|v| v == "true")
                    .unwrap_or(false);
                if minimize {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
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
            commands::start_ollama_service,
            commands::list_projects,
            commands::create_project,
            commands::rename_project,
            commands::delete_project,
            commands::list_conversations,
            commands::create_conversation,
            commands::rename_conversation,
            commands::move_conversation_to_project,
            commands::get_messages,
            commands::switch_conversation_model,
            commands::delete_conversation,
            commands::cancel_chat_generation,
            commands::send_chat_message,
            commands::list_folder_access_requests,
            commands::resolve_folder_access_request,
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
            commands::evaluate_system_alerts,
            commands::run_optimizer_analysis,
            commands::request_optimizer_fix,
            commands::execute_optimizer_fix,
            commands::get_autostart_enabled,
            commands::set_autostart_enabled,
            commands::get_automations_overview,
            commands::create_automation,
            commands::toggle_automation,
            commands::delete_automation,
            commands::run_automation_now,
            commands::get_version_info,
            commands::save_updater_endpoint,
            commands::check_for_updates,
            commands::install_update,
            commands::relaunch_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Poma AI");
}
