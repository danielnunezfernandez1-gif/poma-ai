pub mod automations;
pub mod browser;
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
pub mod vigilance;
pub mod web;

use automations::AutomationsService;
use browser::BrowserService;
use chat::ChatService;
use commands::AppState;
use db::Database;
use files::FilesService;
use guardian::GuardianEngine;
use providers::ollama::OllamaProvider;
use providers::registry::ProviderRegistry;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use system::{evaluate_alerts, AlertThresholds, SystemMonitor};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_notification::NotificationExt;
use vigilance::VigilanceService;

/// Synchronizes all enabled `hotkey:<combo>` automations with the OS global shortcut manager.
/// Returns a list of shortcuts that could not be registered (e.g. reserved by OS) without crashing.
pub fn sync_global_hotkeys(app: &AppHandle, db: &Arc<Database>) -> Vec<String> {
    let mut warnings = Vec::new();
    let _ = app.global_shortcut().unregister_all();

    let Ok(defs) = db.list_automations() else {
        return warnings;
    };

    for def in defs.into_iter().filter(|d| d.enabled) {
        let Some(raw_combo) = def.trigger_spec.trim().strip_prefix("hotkey:") else {
            continue;
        };
        let norm = automations::normalize_hotkey_combo(raw_combo);
        if norm.is_empty() {
            continue;
        }
        let app_clone = app.clone();
        let def_id = def.id.clone();
        let def_name = def.name.clone();
        let res = app.global_shortcut().on_shortcut(norm.as_str(), move |_app, _sc, event| {
            if event.state == ShortcutState::Pressed {
                let handle = app_clone.clone();
                let id = def_id.clone();
                let name = def_name.clone();
                tauri::async_runtime::spawn(async move {
                    let state = handle.state::<AppState>();
                    match state.automations.run_automation(Some(&handle), &id).await {
                        Ok(run_res) => {
                            let _ = handle.emit("poma://automation-ran", &run_res);
                        }
                        Err(e) => {
                            let _ = handle.emit(
                                "poma://automation-ran",
                                &serde_json::json!({
                                    "automation_id": id,
                                    "name": name,
                                    "ok": false,
                                    "summary": format!("Error: {e}"),
                                    "step_outputs": [],
                                }),
                            );
                        }
                    }
                });
            }
        });
        if let Err(e) = res {
            warnings.push(format!("{norm}: {e}"));
        }
    }
    warnings
}

async fn stop_auxiliary_processes() {
    let _ = OllamaProvider::stop_local_service().await;
    let _ = tokio::task::spawn_blocking(system::stop_lhm_service).await;
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Must be registered FIRST so reopening Poma AI focuses the existing single process.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.unminimize();
                let _ = win.show();
                let _ = win.set_focus();
            }
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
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
            let files = Arc::new(FilesService::new(db.clone(), guardian.clone()));
            let browser = Arc::new(BrowserService::new());
            let chat = Arc::new(ChatService::with_browser(
                db.clone(),
                registry.clone(),
                guardian.clone(),
                files.clone(),
                browser.clone(),
                app_data_dir.clone(),
            ));
            let system = Arc::new(SystemMonitor::new());
            let vigilance = Arc::new(VigilanceService::new());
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

            // Lightweight system tray icon for Poma Vigilance background mode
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
                                    let _ = w.unminimize();
                                    let _ = w.show();
                                    let _ = w.set_focus();
                                }
                            }
                            "tray_quit" => {
                                let state = app_handle.state::<AppState>();
                                state.chat.cancel_all_generations();
                                state.browser.close_all_sessions();
                                let close_all = state
                                    .db
                                    .get_setting("close_all_processes_on_exit")
                                    .ok()
                                    .flatten()
                                    .map(|v| v == "true")
                                    .unwrap_or(false);
                                if close_all {
                                    let handle = app_handle.clone();
                                    tauri::async_runtime::spawn(async move {
                                        stop_auxiliary_processes().await;
                                        handle.exit(0);
                                    });
                                } else {
                                    app_handle.exit(0);
                                }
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
                                    let _ = w.unminimize();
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

            // Register saved global shortcuts for Poma Auto
            let _ = sync_global_hotkeys(app.handle(), &db);

            // 1) Low-resource Poma Vigilance loop (monitors + persists samples/spikes + pattern alerts)
            let vig_app = app.handle().clone();
            let vig_db = db.clone();
            let vig_sys = system.clone();
            let vig_svc = vigilance.clone();
            tauri::async_runtime::spawn(async move {
                let mut last_notified: HashMap<String, Instant> = HashMap::new();
                loop {
                    let settings = vig_db.get_all_settings().unwrap_or_default();
                    let vigilance_enabled = settings
                        .get("background_monitoring_enabled")
                        .map(|v| v == "true")
                        .unwrap_or(false);
                    let interval_ms: u64 = settings
                        .get("background_interval_ms")
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(15_000)
                        .clamp(5_000, 120_000);

                    if vigilance_enabled {
                        let sys_clone = vig_sys.clone();
                        let snap_res =
                            tokio::task::spawn_blocking(move || sys_clone.snapshot(false, false))
                                .await;

                        if let Ok(snap) = snap_res {
                            let thresholds = AlertThresholds::from_settings(&settings);
                            let alerts = evaluate_alerts(&snap, &thresholds);
                            let _ = vig_app.emit("poma://system-alerts", &alerts);

                            // Record compact sample & detect spikes (captures Top 5 procs only on spike!)
                            let db_spike = vig_db.clone();
                            let sys_spike = vig_sys.clone();
                            let svc_spike = vig_svc.clone();
                            let snap_spike = snap.clone();
                            let thr_spike = thresholds.clone();
                            if let Ok(spikes) = tokio::task::spawn_blocking(move || {
                                svc_spike.record_sample_and_detect_spikes(
                                    &db_spike,
                                    &sys_spike,
                                    &snap_spike,
                                    &thr_spike,
                                )
                            })
                            .await
                            {
                                if !spikes.is_empty() {
                                    let _ = vig_app.emit("poma://vigilance-spike", &spikes);
                                }
                            }

                            // OS notifications belong strictly to Poma Vigilance
                            let now = Instant::now();
                            for alert in &alerts {
                                let key = format!("{}:{}", alert.component, alert.metric);
                                let cooled_down = last_notified
                                    .get(&key)
                                    .map(|t| now.duration_since(*t) >= Duration::from_secs(60))
                                    .unwrap_or(true);
                                if cooled_down {
                                    last_notified.insert(key, now);
                                    let _ = vig_app
                                        .notification()
                                        .builder()
                                        .title(&format!("Poma Vigilance · {}", alert.title))
                                        .body(&alert.message)
                                        .show();
                                    let sound_mode = settings
                                        .get("vigilance_sound_mode")
                                        .map(|s| s.as_str())
                                        .unwrap_or("default");
                                    let sound_path = settings
                                        .get("vigilance_sound_path")
                                        .filter(|s| !s.is_empty())
                                        .cloned();
                                    let _ = vig_app.emit(
                                        "poma://play-sound",
                                        serde_json::json!({
                                            "mode": sound_mode,
                                            "path": sound_path,
                                        }),
                                    );
                                }
                            }
                        }
                        tokio::time::sleep(Duration::from_millis(interval_ms)).await;
                    } else {
                        tokio::time::sleep(Duration::from_secs(10)).await;
                    }
                }
            });

            // 2) Independent Poma Auto scheduler (works whether Poma Vigilance is on OR off!)
            let auto_app = app.handle().clone();
            let auto_db = db.clone();
            let auto_sys = system.clone();
            let auto_svc = automations.clone();
            tauri::async_runtime::spawn(async move {
                let mut last_auto_run: HashMap<String, Instant> = HashMap::new();
                let mut last_slot_key: HashMap<String, String> = HashMap::new();

                loop {
                    if let Ok(defs) = auto_db.list_automations() {
                        let enabled_defs: Vec<_> = defs.into_iter().filter(|d| d.enabled).collect();
                        if !enabled_defs.is_empty() {
                            let needs_snap = enabled_defs
                                .iter()
                                .any(|d| d.trigger_spec.trim().to_lowercase().starts_with("threshold:"));
                            let maybe_snap = if needs_snap {
                                let s = auto_sys.clone();
                                tokio::task::spawn_blocking(move || s.snapshot(false, false))
                                    .await
                                    .ok()
                            } else {
                                None
                            };

                            let now = Instant::now();
                            let local_now = chrono::Local::now();
                            let hhmm = local_now.format("%H:%M").to_string();
                            let slot_key = local_now.format("%Y-%m-%d:%H:%M").to_string();

                            for def in enabled_defs {
                                let spec = def.trigger_spec.trim().to_lowercase();
                                let should_run = if let Some(mins_str) = spec.strip_prefix("interval:") {
                                    let mins = mins_str.trim().parse::<u64>().unwrap_or(60).max(1);
                                    if !last_auto_run.contains_key(&def.id) {
                                        last_auto_run.insert(def.id.clone(), now);
                                        false
                                    } else {
                                        last_auto_run
                                            .get(&def.id)
                                            .map(|t| now.duration_since(*t) >= Duration::from_secs(mins * 60))
                                            .unwrap_or(false)
                                    }
                                } else if let Some(target_hhmm) = spec.strip_prefix("daily:") {
                                    target_hhmm.trim() == hhmm
                                        && last_slot_key.get(&def.id).map(|k| k != &slot_key).unwrap_or(true)
                                } else if spec.starts_with("schedule:") {
                                    automations::matches_schedule_spec(&spec, &local_now)
                                        && last_slot_key.get(&def.id).map(|k| k != &slot_key).unwrap_or(true)
                                } else if spec.starts_with("threshold:") {
                                    maybe_snap
                                        .as_ref()
                                        .map(|s| automations::matches_threshold_spec(&spec, s))
                                        .unwrap_or(false)
                                        && last_auto_run
                                            .get(&def.id)
                                            .map(|t| now.duration_since(*t) >= Duration::from_secs(300))
                                            .unwrap_or(true)
                                } else {
                                    false
                                };

                                if should_run {
                                    last_auto_run.insert(def.id.clone(), now);
                                    if spec.starts_with("daily:") || spec.starts_with("schedule:") {
                                        last_slot_key.insert(def.id.clone(), slot_key.clone());
                                    }
                                    if let Ok(res) = auto_svc.run_automation(Some(&auto_app), &def.id).await {
                                        let _ = auto_app.emit("poma://automation-ran", &res);
                                    }
                                }
                            }
                        }
                    }
                    tokio::time::sleep(Duration::from_secs(10)).await;
                }
            });

            let ollama_pulls = Arc::new(providers::ollama::OllamaPullManager::new());

            app.manage(AppState {
                db,
                guardian,
                registry,
                chat,
                files,
                system,
                vigilance,
                browser,
                automations,
                ollama_pulls,
                app_data_dir,
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                let vigilance_on = state
                    .db
                    .get_setting("background_monitoring_enabled")
                    .ok()
                    .flatten()
                    .map(|v| v == "true")
                    .unwrap_or(false);
                let close_all = state
                    .db
                    .get_setting("close_all_processes_on_exit")
                    .ok()
                    .flatten()
                    .map(|v| v == "true")
                    .unwrap_or(false);

                state.chat.cancel_all_generations();
                state.browser.close_all_sessions();

                if vigilance_on {
                    // Keep ONLY the single Poma Vigilance background process alive
                    api.prevent_close();
                    let _ = window.hide();
                    if close_all {
                        tauri::async_runtime::spawn(async move {
                            stop_auxiliary_processes().await;
                        });
                    }
                } else if close_all {
                    // Stop Ollama + LHM before terminating Poma AI completely
                    api.prevent_close();
                    let handle = window.app_handle().clone();
                    tauri::async_runtime::spawn(async move {
                        stop_auxiliary_processes().await;
                        handle.exit(0);
                    });
                } else {
                    window.app_handle().exit(0);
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
            commands::stop_ollama_service,
            commands::pull_ollama_model,
            commands::pause_ollama_pull,
            commands::cancel_ollama_pull,
            commands::delete_ollama_model,
            commands::search_ollama_library,
            commands::list_projects,
            commands::create_project,
            commands::rename_project,
            commands::delete_project,
            commands::list_project_folders,
            commands::create_project_folder,
            commands::rename_project_folder,
            commands::delete_project_folder,
            commands::list_conversations,
            commands::create_conversation,
            commands::rename_conversation,
            commands::move_conversation_to_project,
            commands::move_conversation_to_folder,
            commands::get_messages,
            commands::switch_conversation_model,
            commands::delete_conversation,
            commands::cancel_chat_generation,
            commands::send_chat_message,
            commands::list_chat_activity,
            commands::list_recent_chat_activity,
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
            commands::request_create_directory,
            commands::execute_create_directory,
            commands::request_move_file,
            commands::execute_move_file,
            commands::request_batch_move,
            commands::execute_batch_move,
            commands::request_batch_copy,
            commands::execute_batch_copy,
            commands::list_tool_permissions,
            commands::set_tool_permission,
            commands::list_pending_authorizations,
            commands::approve_authorization,
            commands::deny_authorization,
            commands::list_audit_logs,
            commands::list_telemetry_logs,
            commands::list_backups,
            commands::restore_backup,
            commands::get_system_snapshot,
            commands::evaluate_system_alerts,
            commands::get_thermal_diagnostics,
            commands::get_lhm_status,
            commands::start_lhm_service,
            commands::stop_lhm_service,
            commands::pick_lhm_exe_dialog,
            commands::get_vigilance_report,
            commands::clear_vigilance_history,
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
            commands::check_hotkey_conflicts,
            commands::sync_automation_hotkeys,
            commands::web_search_command,
            commands::discover_browser_profiles,
            commands::list_authorized_browser_profiles,
            commands::authorize_browser_profile,
            commands::remove_authorized_browser_profile,
            commands::list_browser_access_requests,
            commands::resolve_browser_access_request,
            commands::get_browser_bridge_status,
            commands::list_browser_extensions,
            commands::analyze_browser_profile,
            commands::clean_browser_profile_caches,
            commands::get_extension_store_search_url,
            commands::execute_browser_action,
            commands::close_managed_browser_sessions,
            commands::pick_folder_dialog,
            commands::pick_mp3_file_dialog,
            commands::import_notification_sound,
            commands::load_sound_data_url,
            commands::get_version_info,
            commands::save_updater_endpoint,
            commands::check_for_updates,
            commands::install_update,
            commands::relaunch_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Poma AI");
}
