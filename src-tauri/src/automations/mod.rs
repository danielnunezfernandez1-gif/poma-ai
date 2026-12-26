use crate::db::{AutomationDefinition, Database};
use crate::error::{PomaError, PomaResult};
use crate::guardian::path_guard::resolve_authorized_path;
use crate::guardian::policy::compute_operation_hash;
use crate::guardian::GuardianEngine;
use crate::optimizer::{analyze_snapshot, execute_clean_temp_safe};
use crate::providers::ollama::OllamaProvider;
use crate::providers::registry::ProviderRegistry;
use crate::providers::{tokio_util_compat::CancelFlag, ChatMessagePayload, ChatRequest};
use crate::system::{SystemMonitor, SystemSnapshot};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomationStep {
    /// "optimizer_scan" | "clean_temp_safe" | "notify" | "ai_prompt" | "start_ollama" | "save_system_report" | "open_url"
    pub action: String,
    #[serde(default)]
    pub param: String,
    /// Optional per-automation notification sound: "default" | "off" | "custom"
    #[serde(default)]
    pub sound_mode: Option<String>,
    /// Optional stored custom MP3 filename/path when sound_mode == "custom"
    #[serde(default)]
    pub sound_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomationCapabilityInfo {
    pub version_target: String,
    pub execution_enabled: bool,
    pub supported_triggers: Vec<String>,
    pub supported_actions: Vec<String>,
    pub security_requirement: String,
    pub definitions: Vec<AutomationDefinition>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomationRunResult {
    pub automation_id: String,
    pub name: String,
    pub ok: bool,
    pub summary: String,
    pub step_outputs: Vec<String>,
}

/// Evaluates customizable threshold triggers like:
/// `threshold:cpu>85`, `threshold:cpu_temp>80`, `threshold:ram>90`,
/// `threshold:gpu>90`, `threshold:gpu_vram>85`, `threshold:gpu_temp>82`, `threshold:disk>90`
pub fn matches_threshold_spec(spec: &str, snap: &SystemSnapshot) -> bool {
    let lower = spec.trim().to_lowercase();
    let Some(rest) = lower.strip_prefix("threshold:") else {
        return false;
    };
    let Some((metric, val_str)) = rest.split_once('>') else {
        return false;
    };
    let Ok(threshold) = val_str.trim().parse::<f32>() else {
        return false;
    };
    match metric.trim() {
        "cpu" => snap.cpu.usage_percent >= threshold,
        "cpu_temp" => snap.cpu.temperature_c.map(|t| t >= threshold).unwrap_or(false),
        "ram" => snap.memory.usage_percent >= threshold,
        "gpu" => snap
            .gpus
            .iter()
            .any(|g| g.usage_percent.map(|u| u >= threshold).unwrap_or(false)),
        "gpu_vram" => snap
            .gpus
            .iter()
            .any(|g| g.vram_usage_percent.map(|u| u >= threshold).unwrap_or(false)),
        "gpu_temp" => snap
            .gpus
            .iter()
            .any(|g| g.temperature_c.map(|t| t >= threshold).unwrap_or(false)),
        "disk" => snap.disks.iter().any(|d| d.usage_percent >= threshold),
        _ => false,
    }
}

/// Matches multi-day schedule specs like `schedule:mon,wed,fri@09:30` against local time.
pub fn matches_schedule_spec(spec: &str, local_now: &chrono::DateTime<chrono::Local>) -> bool {
    use chrono::Datelike;
    let lower = spec.trim().to_lowercase();
    let Some(rest) = lower.strip_prefix("schedule:") else {
        return false;
    };
    let Some((days_part, time_part)) = rest.split_once('@') else {
        return false;
    };
    let hhmm = local_now.format("%H:%M").to_string();
    if time_part.trim() != hhmm {
        return false;
    }
    let today_token = match local_now.weekday() {
        chrono::Weekday::Mon => "mon",
        chrono::Weekday::Tue => "tue",
        chrono::Weekday::Wed => "wed",
        chrono::Weekday::Thu => "thu",
        chrono::Weekday::Fri => "fri",
        chrono::Weekday::Sat => "sat",
        chrono::Weekday::Sun => "sun",
    };
    days_part
        .split(',')
        .map(str::trim)
        .any(|d| d == today_token || d == "all" || d == "*")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotkeyConflictReport {
    pub normalized: String,
    pub conflicts: Vec<String>,
}

pub fn normalize_hotkey_combo(raw: &str) -> String {
    let stripped = raw.trim().strip_prefix("hotkey:").unwrap_or(raw.trim());
    let mut parts: Vec<String> = Vec::new();
    let mut main_key = String::new();
    for tok in stripped.split('+').map(|s| s.trim()).filter(|s| !s.is_empty()) {
        match tok.to_lowercase().as_str() {
            "ctrl" | "control" => {
                if !parts.contains(&"Ctrl".to_string()) {
                    parts.push("Ctrl".into());
                }
            }
            "alt" | "option" => {
                if !parts.contains(&"Alt".to_string()) {
                    parts.push("Alt".into());
                }
            }
            "shift" => {
                if !parts.contains(&"Shift".to_string()) {
                    parts.push("Shift".into());
                }
            }
            "super" | "meta" | "win" | "windows" | "cmd" => {
                if !parts.contains(&"Super".to_string()) {
                    parts.push("Super".into());
                }
            }
            other => {
                main_key = if other.len() == 1 {
                    other.to_uppercase()
                } else {
                    let mut chars = other.chars();
                    match chars.next() {
                        Some(f) => f.to_uppercase().collect::<String>() + chars.as_str(),
                        None => String::new(),
                    }
                };
            }
        }
    }
    if !main_key.is_empty() {
        parts.push(main_key);
    }
    parts.join("+")
}

pub fn check_hotkey_conflicts(
    db: &Database,
    raw_combo: &str,
    ignore_id: Option<&str>,
) -> HotkeyConflictReport {
    let norm = normalize_hotkey_combo(raw_combo);
    let lower = norm.to_lowercase();
    let mut conflicts = Vec::new();

    // 1. Existing Poma Auto rules
    if let Ok(defs) = db.list_automations() {
        for def in defs {
            if ignore_id == Some(def.id.as_str()) {
                continue;
            }
            if let Some(existing_raw) = def.trigger_spec.trim().strip_prefix("hotkey:") {
                if normalize_hotkey_combo(existing_raw).eq_ignore_ascii_case(&norm) {
                    conflicts.push(format!(
                        "Ya está asignada a la automatización '{}'.",
                        def.name
                    ));
                }
            }
        }
    }

    // 2. Well-known Windows / system / common editor & browser shortcuts (warn only, never block!)
    let system_shortcuts: &[(&str, &str)] = &[
        ("ctrl+c", "Copiar (sistema / apps)"),
        ("ctrl+v", "Pegar (sistema / apps)"),
        ("ctrl+x", "Cortar (sistema / apps)"),
        ("ctrl+z", "Deshacer (sistema / apps)"),
        ("ctrl+y", "Rehacer (sistema / apps)"),
        ("ctrl+a", "Seleccionar todo (sistema / apps)"),
        ("ctrl+s", "Guardar (apps)"),
        ("ctrl+f", "Buscar (apps / navegador)"),
        ("ctrl+p", "Imprimir (apps / navegador)"),
        ("ctrl+w", "Cerrar pestaña (navegador / apps)"),
        ("ctrl+t", "Nueva pestaña (navegador)"),
        ("ctrl+n", "Nueva ventana (sistema / apps)"),
        ("ctrl+tab", "Cambiar pestaña"),
        ("alt+tab", "Cambiar ventana (Windows)"),
        ("alt+f4", "Cerrar ventana activa (Windows)"),
        ("ctrl+shift+esc", "Administrador de tareas (Windows)"),
        ("ctrl+alt+del", "Pantalla de seguridad (reservado por Windows)"),
        ("super+l", "Bloquear equipo (reservado por Windows)"),
        ("super+d", "Mostrar escritorio (Windows)"),
        ("super+e", "Explorador de archivos (Windows)"),
        ("super+r", "Ejecutar (Windows)"),
        ("super+s", "Búsqueda de Windows"),
        ("super+v", "Historial del portapapeles (Windows)"),
        ("super+g", "Xbox Game Bar (Windows)"),
        ("super+shift+s", "Recorte de pantalla (Windows)"),
        ("super+tab", "Vista de tareas (Windows)"),
        ("f1", "Ayuda"),
        ("f5", "Actualizar"),
        ("f11", "Pantalla completa"),
        ("f12", "Herramientas de desarrollador"),
    ];
    for (pat, label) in system_shortcuts {
        if lower == *pat {
            conflicts.push(format!("Coincide con un atajo común: {label}."));
        }
    }

    HotkeyConflictReport {
        normalized: norm,
        conflicts,
    }
}

pub struct AutomationsService {
    db: Arc<Database>,
    guardian: Arc<GuardianEngine>,
    system: Arc<SystemMonitor>,
    registry: Arc<ProviderRegistry>,
}

impl AutomationsService {
    pub fn new(
        db: Arc<Database>,
        guardian: Arc<GuardianEngine>,
        system: Arc<SystemMonitor>,
        registry: Arc<ProviderRegistry>,
    ) -> Self {
        Self {
            db,
            guardian,
            system,
            registry,
        }
    }

    pub fn get_overview(&self) -> PomaResult<AutomationCapabilityInfo> {
        Ok(AutomationCapabilityInfo {
            version_target: env!("CARGO_PKG_VERSION").into(),
            execution_enabled: true,
            supported_triggers: vec![
                "manual".into(),
                "interval:<minutos>".into(),
                "daily:<HH:MM>".into(),
                "schedule:<mon,tue,...>@<HH:MM>".into(),
                "hotkey:<Ctrl+Alt+Tecla>".into(),
                "threshold:<cpu|cpu_temp|ram|gpu|gpu_vram|gpu_temp|disk>><valor>".into(),
            ],
            supported_actions: vec![
                "optimizer_scan".into(),
                "clean_temp_safe".into(),
                "notify".into(),
                "ai_prompt".into(),
                "start_ollama".into(),
                "save_system_report".into(),
                "open_url".into(),
            ],
            security_requirement:
                "Todas las reglas de Poma Auto respetan la política automations.run de Poma Guardian y quedan registradas en el historial de auditoría."
                    .into(),
            definitions: self.db.list_automations()?,
        })
    }

    pub fn create_automation(
        &self,
        name: &str,
        description: &str,
        trigger_spec: &str,
        steps: Vec<AutomationStep>,
        enabled: bool,
    ) -> PomaResult<AutomationDefinition> {
        if steps.is_empty() {
            return Err(PomaError::Validation(
                "Añade al menos una acción a la regla de Poma Auto.".into(),
            ));
        }
        for s in &steps {
            if !matches!(
                s.action.as_str(),
                "optimizer_scan"
                    | "clean_temp_safe"
                    | "notify"
                    | "ai_prompt"
                    | "start_ollama"
                    | "save_system_report"
                    | "open_url"
            ) {
                return Err(PomaError::Validation(format!(
                    "Acción no soportada en Poma Auto: {}",
                    s.action
                )));
            }
        }
        let steps_json = serde_json::to_string(&steps)?;
        self.db
            .create_automation(name, description, trigger_spec, &steps_json, enabled)
    }

    pub fn toggle_automation(&self, id: &str, enabled: bool) -> PomaResult<AutomationDefinition> {
        self.db.set_automation_enabled(id, enabled)
    }

    pub fn delete_automation(&self, id: &str) -> PomaResult<()> {
        self.db.delete_automation(id)
    }

    pub async fn run_automation(
        &self,
        app: Option<&AppHandle>,
        id: &str,
    ) -> PomaResult<AutomationRunResult> {
        self.guardian.ensure_tool_allowed("automations.run")?;
        let def = self
            .db
            .get_automation(id)?
            .ok_or_else(|| PomaError::NotFound(format!("Automation {id}")))?;
        let steps: Vec<AutomationStep> = serde_json::from_str(&def.steps_json).unwrap_or_default();

        let mut outputs = Vec::new();
        for step in &steps {
            match step.action.as_str() {
                "optimizer_scan" => {
                    let sys = self.system.clone();
                    let (snap, findings) = tokio::task::spawn_blocking(move || {
                        let s = sys.snapshot(true, false);
                        let f = analyze_snapshot(&s);
                        (s, f)
                    })
                    .await
                    .map_err(|e| PomaError::Io(format!("Task error: {e}")))?;

                    let confirmed = findings
                        .iter()
                        .filter(|f| matches!(f.category, crate::optimizer::FindingCategory::Confirmed))
                        .count();
                    let text = format!(
                        "Diagnóstico: CPU {:.0}%, RAM {:.0}%, {} hallazgo(s) ({} confirmado(s)).",
                        snap.cpu.usage_percent,
                        snap.memory.usage_percent,
                        findings.len(),
                        confirmed
                    );
                    outputs.push(text);
                }
                "clean_temp_safe" => {
                    let res = tokio::task::spawn_blocking(execute_clean_temp_safe)
                        .await
                        .map_err(|e| PomaError::Io(format!("Task error: {e}")))?;
                    outputs.push(res.summary);
                }
                "notify" => {
                    let msg = if step.param.trim().is_empty() {
                        format!("Poma Auto ejecutó '{}'.", def.name)
                    } else {
                        step.param.trim().to_string()
                    };
                    if let Some(handle) = app {
                        let _ = handle
                            .notification()
                            .builder()
                            .title(&format!("Poma Auto · {}", def.name))
                            .body(&msg)
                            .show();
                        let mode = step
                            .sound_mode
                            .as_deref()
                            .filter(|s| !s.is_empty())
                            .unwrap_or("default");
                        let _ = handle.emit(
                            "poma://play-sound",
                            serde_json::json!({
                                "mode": mode,
                                "path": step.sound_path,
                            }),
                        );
                    }
                    outputs.push(format!("Notificación enviada al equipo: {msg}"));
                }
                "start_ollama" => {
                    let base_url = self
                        .db
                        .get_provider("ollama-local")?
                        .map(|p| p.base_url)
                        .unwrap_or_else(|| "http://localhost:11434".into());
                    match OllamaProvider::start_local_service(&base_url).await {
                        Ok(m) => outputs.push(m),
                        Err(e) => outputs.push(format!("No se pudo iniciar Ollama: {e}")),
                    }
                }
                "save_system_report" => {
                    let folders = self.db.list_authorized_folders()?;
                    let target_folder = if !step.param.trim().is_empty() {
                        Some(PathBuf::from(step.param.trim()))
                    } else {
                        folders
                            .iter()
                            .find(|f| !f.read_only)
                            .map(|f| PathBuf::from(&f.path))
                    };
                    if let Some(dir) = target_folder {
                        let ts = Utc::now().format("%Y%m%d-%H%M%S");
                        let report_path = dir.join(format!("poma-report-{ts}.md"));
                        let raw_path = report_path.to_string_lossy().into_owned();
                        match resolve_authorized_path(&raw_path, &folders, true) {
                            Ok((canonical, _)) => {
                                let sys = self.system.clone();
                                let snap = tokio::task::spawn_blocking(move || sys.snapshot(true, false))
                                    .await
                                    .map_err(|e| PomaError::Io(format!("Task error: {e}")))?;
                                let md = format!(
                                    "# Informe Poma System ({})\n\n- **CPU:** {:.1}% ({} hilos)\n- **RAM:** {:.1}%\n- **Procesos:** {}\n- **Discos:** {}\n",
                                    snap.timestamp,
                                    snap.cpu.usage_percent,
                                    snap.cpu.core_count,
                                    snap.memory.usage_percent,
                                    snap.process_count,
                                    snap.disks.len()
                                );
                                std::fs::write(&canonical, md)?;
                                outputs.push(format!("Informe guardado en {}", canonical.display()));
                            }
                            Err(e) => outputs.push(format!("Informe bloqueado por Poma Guardian: {e}")),
                        }
                    } else {
                        outputs.push(
                            "Informe omitido: autoriza una carpeta con permiso de escritura en Poma Guardian.".into(),
                        );
                    }
                }
                "open_url" => {
                    let url = step.param.trim();
                    if url.starts_with("https://") || url.starts_with("http://localhost") {
                        #[cfg(target_os = "windows")]
                        {
                            use std::os::windows::process::CommandExt;
                            let _ = std::process::Command::new("cmd")
                                .args(["/C", "start", "", url])
                                .creation_flags(0x08000000)
                                .spawn();
                        }
                        #[cfg(target_os = "linux")]
                        {
                            let _ = std::process::Command::new("xdg-open").arg(url).spawn();
                        }
                        outputs.push(format!("URL abierta: {url}"));
                    } else {
                        outputs.push("URL omitida: solo se permiten direcciones HTTPS o localhost.".into());
                    }
                }
                "ai_prompt" => {
                    let prompt = if step.param.trim().is_empty() {
                        "Resume brevemente el estado actual de mi equipo.".to_string()
                    } else {
                        step.param.trim().to_string()
                    };
                    let settings = self.db.get_all_settings().unwrap_or_default();
                    let provider_id = settings
                        .get("last_selected_provider")
                        .cloned()
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "ollama-local".into());
                    let model_id = settings.get("last_selected_model").cloned().unwrap_or_default();
                    if model_id.is_empty() {
                        outputs.push("IA omitida: no hay ningún modelo seleccionado en Ollama.".into());
                    } else if let Ok(provider) = self.registry.get_provider(&provider_id) {
                        let req = ChatRequest {
                            model: model_id.clone(),
                            messages: vec![ChatMessagePayload {
                                role: "user".into(),
                                content: prompt,
                                tool_calls: None,
                                tool_name: None,
                            }],
                            temperature: Some(0.4),
                            tools: None,
                            think: None,
                            keep_alive: None,
                        };
                        let cancel = CancelFlag::new();
                        match provider.stream_chat(req, cancel, Box::new(|_, _, _, _| {})).await {
                            Ok(res) => {
                                let preview: String = res.content.chars().take(240).collect();
                                outputs.push(format!("IA ({model_id}): {preview}"));
                            }
                            Err(e) => outputs.push(format!("Error IA ({model_id}): {e}")),
                        }
                    } else {
                        outputs.push("IA omitida: proveedor no disponible.".into());
                    }
                }
                other => outputs.push(format!("Acción desconocida omitida: {other}")),
            }
        }

        let summary = if outputs.is_empty() {
            "Regla ejecutada sin pasos.".to_string()
        } else {
            outputs.join(" | ")
        };

        let _ = self.db.record_automation_run(id, "ok", &summary);
        let op_hash = compute_operation_hash("automations.run", &def.name, "automation", &def.steps_json);
        let _ = self.db.insert_audit(
            "automation",
            "automations.run",
            &def.name,
            None,
            &op_hash,
            "low",
            "executed",
            &summary,
            Some(&def.steps_json),
            None,
        );

        Ok(AutomationRunResult {
            automation_id: def.id,
            name: def.name,
            ok: true,
            summary,
            step_outputs: outputs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_automation_create_and_run_optimizer_scan() {
        let dir = tempdir().unwrap();
        let db = Arc::new(Database::open(&dir.path().join("auto.sqlite")).unwrap());
        let guardian = Arc::new(GuardianEngine::new(db.clone(), dir.path()).unwrap());
        let system = Arc::new(SystemMonitor::new());
        let registry = Arc::new(ProviderRegistry::new(db.clone()));
        let svc = AutomationsService::new(db.clone(), guardian, system, registry);

        let def = svc
            .create_automation(
                "Chequeo rápido",
                "Analiza el estado del equipo",
                "manual",
                vec![AutomationStep {
                    action: "optimizer_scan".into(),
                    param: "".into(),
                    sound_mode: None,
                    sound_path: None,
                }],
                true,
            )
            .unwrap();

        let res = svc.run_automation(None, &def.id).await.unwrap();
        assert!(res.ok);
        assert!(res.summary.contains("Diagnóstico:"));

        let reloaded = db.get_automation(&def.id).unwrap().unwrap();
        assert!(reloaded.last_run_at.is_some());
    }

    #[test]
    fn test_matches_custom_threshold_spec() {
        let monitor = SystemMonitor::new();
        let mut snap = monitor.snapshot(false, false);
        snap.cpu.usage_percent = 82.0;
        snap.memory.usage_percent = 91.0;
        assert!(matches_threshold_spec("threshold:cpu>80", &snap));
        assert!(!matches_threshold_spec("threshold:cpu>90", &snap));
        assert!(matches_threshold_spec("threshold:ram>90", &snap));
    }

    #[test]
    fn test_matches_schedule_spec_multiday() {
        use chrono::TimeZone;
        // 2026-12-28 is a Monday
        let mon_0930 = chrono::Local.with_ymd_and_hms(2026, 12, 28, 9, 30, 0).unwrap();
        let tue_0930 = chrono::Local.with_ymd_and_hms(2026, 12, 29, 9, 30, 0).unwrap();
        let mon_1000 = chrono::Local.with_ymd_and_hms(2026, 12, 28, 10, 0, 0).unwrap();

        assert!(matches_schedule_spec("schedule:mon,wed,fri@09:30", &mon_0930));
        assert!(!matches_schedule_spec("schedule:mon,wed,fri@09:30", &tue_0930));
        assert!(!matches_schedule_spec("schedule:mon,wed,fri@09:30", &mon_1000));
    }

    #[test]
    fn test_check_hotkey_conflicts_warns_without_blocking() {
        let dir = tempdir().unwrap();
        let db = Database::open(&dir.path().join("hotkey.sqlite")).unwrap();
        db.create_automation(
            "Limpieza rápida",
            "",
            "hotkey:Ctrl+Alt+P",
            "[]",
            true,
        )
        .unwrap();

        let dup = check_hotkey_conflicts(&db, "ctrl+alt+p", None);
        assert!(!dup.conflicts.is_empty());
        assert!(dup.conflicts.iter().any(|c| c.contains("Limpieza rápida")));

        let sys_conflict = check_hotkey_conflicts(&db, "Ctrl+Alt+Del", None);
        assert!(!sys_conflict.conflicts.is_empty());
    }
}
