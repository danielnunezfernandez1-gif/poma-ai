use crate::error::{PomaError, PomaResult};
use crate::guardian::{GuardianEngine, PendingAuthorization};
use crate::system::SystemSnapshot;
use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime};
use sysinfo::{Pid, ProcessesToUpdate, System};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingCategory {
    Confirmed,
    Possible,
    General,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizerFixAction {
    pub action_id: String, // "clean_temp_safe" | "open_startup_settings" | "open_storage_settings" | "open_task_manager" | "terminate_process"
    pub label: String,
    pub target: Option<String>,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationFinding {
    pub id: String,
    pub category: FindingCategory,
    pub severity: String, // "high" | "medium" | "low"
    pub title: String,
    pub diagnosis: String,
    pub evidence: String,
    pub proposed_change: String,
    pub expected_benefit: String,
    pub risks: String,
    pub reversible: bool,
    pub requires_authorization: bool,
    pub fix_action: Option<OptimizerFixAction>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizerFixResult {
    pub action_id: String,
    pub summary: String,
    pub freed_bytes: u64,
    pub items_affected: usize,
}

const CRITICAL_PROCESSES: &[&str] = &[
    "system",
    "registry",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "svchost.exe",
    "winlogon.exe",
    "dwm.exe",
    "explorer.exe",
    "fontdrvhost.exe",
    "ntoskrnl.exe",
    "systemd",
    "init",
    "poma-ai",
    "poma-ai.exe",
];

pub fn is_critical_process(name: &str) -> bool {
    let lower = name.trim().to_lowercase();
    CRITICAL_PROCESSES.iter().any(|c| *c == lower)
}

/// Evidence-based diagnostic analyzer. Never applies changes automatically.
pub fn analyze_snapshot(snap: &SystemSnapshot) -> Vec<OptimizationFinding> {
    let mut findings = Vec::new();

    // Confirmed high RAM pressure
    if snap.memory.usage_percent >= 85.0 {
        let used_gb = snap.memory.used_bytes as f64 / 1_073_741_824.0;
        let total_gb = snap.memory.total_bytes as f64 / 1_073_741_824.0;
        let top_user_proc = snap
            .top_processes
            .iter()
            .find(|p| !is_critical_process(&p.name));

        let fix_action = if let Some(p) = top_user_proc {
            Some(OptimizerFixAction {
                action_id: "terminate_process".into(),
                label: format!("Autorizar y cerrar {} (PID {})", p.name, p.pid),
                target: Some(format!("{}:{}", p.pid, p.name)),
                description: format!(
                    "Cierra el proceso de usuario '{}' (PID {}, {:.0} MB) para liberar memoria RAM.",
                    p.name,
                    p.pid,
                    p.memory_bytes as f64 / 1_048_576.0
                ),
            })
        } else {
            Some(OptimizerFixAction {
                action_id: "open_task_manager".into(),
                label: "Abrir Administrador de tareas".into(),
                target: None,
                description: "Abre el Administrador de tareas del sistema para revisar memoria.".into(),
            })
        };

        findings.push(OptimizationFinding {
            id: "ram-high-pressure".into(),
            category: FindingCategory::Confirmed,
            severity: "high".into(),
            title: "Presión elevada de memoria RAM".into(),
            diagnosis: "El consumo actual de memoria RAM supera el umbral del 85%.".into(),
            evidence: format!(
                "Uso medido: {:.1}% ({:.1} GB de {:.1} GB).",
                snap.memory.usage_percent, used_gb, total_gb
            ),
            proposed_change: "Revisar los procesos principales por consumo de RAM y cerrar únicamente aplicaciones de usuario no necesarias.".into(),
            expected_benefit: "Mayor fluidez general, menor uso de archivo de paginación/swap y mejor margen para modelos locales.".into(),
            risks: "Cerrar una aplicación con trabajo sin guardar puede provocar pérdida de datos.".into(),
            reversible: true,
            requires_authorization: true,
            fix_action,
        });
    } else if snap.memory.usage_percent >= 70.0 {
        findings.push(OptimizationFinding {
            id: "ram-moderate-pressure".into(),
            category: FindingCategory::Possible,
            severity: "medium".into(),
            title: "Uso moderado-alto de memoria RAM".into(),
            diagnosis: "La memoria RAM se encuentra entre el 70% y el 85%.".into(),
            evidence: format!("Uso medido: {:.1}%.", snap.memory.usage_percent),
            proposed_change: "Considerar cuantizaciones más ligeras (p. ej. Q4_K_M) o abrir el Administrador de tareas para revisar procesos residentes.".into(),
            expected_benefit: "Reducción de picos de memoria durante inferencia local.".into(),
            risks: "Un modelo más pequeño puede reducir ligeramente la precisión en tareas complejas.".into(),
            reversible: true,
            requires_authorization: true,
            fix_action: Some(OptimizerFixAction {
                action_id: "open_task_manager".into(),
                label: "Autorizar y abrir Administrador de tareas".into(),
                target: None,
                description: "Abre el Administrador de tareas de Windows para revisar consumo de memoria.".into(),
            }),
        });
    }

    // Confirmed disk space exhaustion
    for disk in &snap.disks {
        if disk.usage_percent >= 90.0 {
            let avail_gb = disk.available_bytes as f64 / 1_073_741_824.0;
            findings.push(OptimizationFinding {
                id: format!("disk-critical-{}", disk.mount_point),
                category: FindingCategory::Confirmed,
                severity: "high".into(),
                title: format!("Espacio crítico en {}", disk.mount_point),
                diagnosis: "La unidad tiene menos del 10% de espacio disponible.".into(),
                evidence: format!("Uso: {:.1}% ({:.1} GB libres).", disk.usage_percent, avail_gb),
                proposed_change: "Limpiar archivos temporales antiguos del usuario (más de 24 h en TEMP) y revisar espacio en almacenamiento.".into(),
                expected_benefit: "Libera espacio de forma segura y evita fallos en actualizaciones o lentitud en SSD.".into(),
                risks: "Solo elimina archivos temporales caducados (>24 h) del directorio TEMP del usuario; archivos en uso se omiten.".into(),
                reversible: false,
                requires_authorization: true,
                fix_action: Some(OptimizerFixAction {
                    action_id: "clean_temp_safe".into(),
                    label: "Autorizar y limpiar temporales seguros".into(),
                    target: Some(disk.mount_point.clone()),
                    description: "Elimina archivos temporales de más de 24 horas en la carpeta TEMP del usuario actual.".into(),
                }),
            });
        } else if disk.usage_percent >= 80.0 {
            findings.push(OptimizationFinding {
                id: format!("disk-warning-{}", disk.mount_point),
                category: FindingCategory::Possible,
                severity: "medium".into(),
                title: format!("Espacio reducido en {}", disk.mount_point),
                diagnosis: "El volumen supera el 80% de ocupación.".into(),
                evidence: format!("Uso medido: {:.1}%.", disk.usage_percent),
                proposed_change: "Ejecutar limpieza segura de archivos temporales antiguos del usuario.".into(),
                expected_benefit: "Mantiene el rendimiento óptimo de escritura en unidades NVMe/SSD.".into(),
                risks: "Solo afecta a archivos temporales antiguos en TEMP; nunca borra documentos personales.".into(),
                reversible: false,
                requires_authorization: true,
                fix_action: Some(OptimizerFixAction {
                    action_id: "clean_temp_safe".into(),
                    label: "Autorizar y limpiar temporales seguros".into(),
                    target: Some(disk.mount_point.clone()),
                    description: "Limpia archivos temporales caducados (>24 h) en la carpeta TEMP del usuario.".into(),
                }),
            });
        }
    }

    // CPU pressure
    if snap.cpu.usage_percent >= 85.0 {
        let top = snap
            .top_processes
            .iter()
            .max_by(|a, b| a.cpu_percent.partial_cmp(&b.cpu_percent).unwrap_or(std::cmp::Ordering::Equal));
        let top_label = top
            .map(|p| format!("{} ({:.1}%)", p.name, p.cpu_percent))
            .unwrap_or_else(|| "sin detalle de procesos".into());
        let fix_action = top.filter(|p| !is_critical_process(&p.name)).map(|p| OptimizerFixAction {
            action_id: "terminate_process".into(),
            label: format!("Autorizar y cerrar {} (PID {})", p.name, p.pid),
            target: Some(format!("{}:{}", p.pid, p.name)),
            description: format!("Detiene el proceso de usuario '{}' que consume {:.1}% de CPU.", p.name, p.cpu_percent),
        });
        findings.push(OptimizationFinding {
            id: "cpu-high-usage".into(),
            category: FindingCategory::Confirmed,
            severity: "medium".into(),
            title: "Carga elevada de CPU".into(),
            diagnosis: "La CPU supera el 85% de uso total en este muestreo.".into(),
            evidence: format!("CPU total: {:.1}%. Proceso destacado: {}.", snap.cpu.usage_percent, top_label),
            proposed_change: "Confirmar si hay una compilación o inferencia activa antes de detener el proceso.".into(),
            expected_benefit: "Menor temperatura, ruido de ventiladores y consumo energético.".into(),
            risks: "No cerrar procesos críticos del sistema operativo.".into(),
            reversible: true,
            requires_authorization: true,
            fix_action,
        });
    }

    // GPU temperature check (only when real sensor reported)
    for gpu in &snap.gpus {
        if let Some(temp) = gpu.temperature_c {
            if temp >= 83.0 {
                findings.push(OptimizationFinding {
                    id: format!("gpu-temp-{}", gpu.name),
                    category: FindingCategory::Confirmed,
                    severity: "high".into(),
                    title: format!("Temperatura elevada en GPU {}", gpu.name),
                    diagnosis: "El sensor térmico de la GPU registra una temperatura alta.".into(),
                    evidence: format!("Temperatura medida: {:.0} °C.", temp),
                    proposed_change: "Comprobar ventilación, curva de ventiladores y carga sostenida.".into(),
                    expected_benefit: "Evita thermal throttling y protege la vida útil del hardware.".into(),
                    risks: "Ajustes térmicos inadecuados deben hacerse solo con herramientas oficiales del fabricante.".into(),
                    reversible: true,
                    requires_authorization: false,
                    fix_action: None,
                });
            }
        }
    }

    // General startup hygiene recommendation (only active/enabled user startup apps)
    if snap.software.startup_items.len() >= 8 {
        let sample = snap
            .software
            .startup_items
            .iter()
            .take(8)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        findings.push(OptimizationFinding {
            id: "startup-many-items".into(),
            category: FindingCategory::Possible,
            severity: "low".into(),
            title: "Múltiples aplicaciones de inicio activas".into(),
            diagnosis: "Se detectaron 8 o más aplicaciones habilitadas en el arranque del usuario.".into(),
            evidence: format!(
                "{} elemento(s) activo(s) en inicio: {}.",
                snap.software.startup_items.len(),
                sample
            ),
            proposed_change: "Abrir la configuración oficial de aplicaciones de inicio de Windows para desactivar las innecesarias.".into(),
            expected_benefit: "Arranque más rápido y menor memoria ocupada en reposo.".into(),
            risks: "Deshabilitar utilidades de audio/drivers o antivirus puede afectar funciones del equipo.".into(),
            reversible: true,
            requires_authorization: true,
            fix_action: Some(OptimizerFixAction {
                action_id: "open_startup_settings".into(),
                label: "Autorizar y abrir Aplicaciones de inicio".into(),
                target: None,
                description: "Abre el panel oficial de Aplicaciones de inicio en Configuración de Windows.".into(),
            }),
        });
    }

    // Only report temp files when real cleanable (>24h) temp files actually exist (no false positives!)
    let (cleanable_count, cleanable_bytes) = count_cleanable_temp_files();
    if cleanable_count > 0 && cleanable_bytes >= 1_048_576 {
        findings.push(OptimizationFinding {
            id: "general-temp-hygiene".into(),
            category: FindingCategory::General,
            severity: "low".into(),
            title: "Archivos temporales antiguos recuperables".into(),
            diagnosis: "Se han detectado archivos temporales con más de 24 horas en tu carpeta TEMP.".into(),
            evidence: format!(
                "{} archivo(s) temporal(es) antiguo(s) ocupando {:.2} MB.",
                cleanable_count,
                cleanable_bytes as f64 / 1_048_576.0
            ),
            proposed_change: "Limpiar únicamente archivos temporales con más de 24 horas en el directorio TEMP del usuario.".into(),
            expected_benefit: "Recupera espacio de disco de forma segura y controlada por Poma Guardian.".into(),
            risks: "Solo borra archivos temporales antiguos; cualquier archivo en uso se respeta.".into(),
            reversible: false,
            requires_authorization: true,
            fix_action: Some(OptimizerFixAction {
                action_id: "clean_temp_safe".into(),
                label: "Autorizar y limpiar temporales".into(),
                target: None,
                description: format!(
                    "Elimina {} archivo(s) temporal(es) (>24 h, {:.2} MB) en TEMP.",
                    cleanable_count,
                    cleanable_bytes as f64 / 1_048_576.0
                ),
            }),
        });
    }

    findings
}

pub fn count_cleanable_temp_files() -> (usize, u64) {
    let temp_dir = std::env::temp_dir();
    let cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(24 * 3600))
        .unwrap_or(SystemTime::UNIX_EPOCH);

    let mut count = 0usize;
    let mut bytes = 0u64;
    if let Ok(entries) = std::fs::read_dir(&temp_dir) {
        for entry in entries.flatten().take(500) {
            let Ok(meta) = entry.metadata() else { continue };
            if !meta.is_file() {
                continue;
            }
            let modified = meta.modified().unwrap_or(SystemTime::now());
            if modified <= cutoff {
                count += 1;
                bytes = bytes.saturating_add(meta.len());
            }
        }
    }
    (count, bytes)
}

pub fn request_optimizer_fix(
    guardian: &GuardianEngine,
    action_id: &str,
    target: Option<&str>,
) -> PomaResult<PendingAuthorization> {
    use crate::guardian::policy::RiskLevel;

    let (summary, consequences, risk) = match action_id {
        "clean_temp_safe" => (
            "Limpiar archivos temporales caducados (>24 h) del usuario".to_string(),
            vec![
                "Elimina únicamente archivos con más de 24 horas dentro de la carpeta TEMP del usuario.".to_string(),
                "Los archivos en uso se omiten y tus documentos personales no se tocan.".to_string(),
            ],
            RiskLevel::Medium,
        ),
        "open_startup_settings" => (
            "Abrir Aplicaciones de inicio del sistema".to_string(),
            vec!["Abre el panel oficial de configuración de arranque sin modificar el registro automáticamente.".to_string()],
            RiskLevel::Low,
        ),
        "open_storage_settings" => (
            "Abrir Configuración de almacenamiento".to_string(),
            vec!["Abre el panel oficial de almacenamiento del sistema.".to_string()],
            RiskLevel::Low,
        ),
        "open_task_manager" => (
            "Abrir Administrador de tareas".to_string(),
            vec!["Abre el Administrador de tareas oficial del sistema.".to_string()],
            RiskLevel::Low,
        ),
        "terminate_process" => {
            let label = target.unwrap_or("desconocido");
            let proc_name = label.split_once(':').map(|(_, n)| n).unwrap_or(label);
            if is_critical_process(proc_name) {
                return Err(PomaError::GuardianDenied(format!(
                    "Poma Guardian prohíbe cerrar el proceso crítico '{}'.",
                    proc_name
                )));
            }
            (
                format!("Cerrar proceso de usuario '{}'", label),
                vec![
                    "Finaliza el proceso seleccionado.".to_string(),
                    "Si el programa tiene trabajo sin guardar podrían perderse cambios.".to_string(),
                ],
                RiskLevel::High,
            )
        }
        other => {
            return Err(PomaError::Validation(format!(
                "Acción de optimización desconocida: {other}"
            )));
        }
    };

    let target_str = target.unwrap_or("system");
    let params_json = serde_json::json!({
        "action_id": action_id,
        "target": target_str,
    })
    .to_string();

    guardian.request_authorization(
        "optimizer.apply",
        action_id,
        target_str,
        &summary,
        consequences,
        None,
        risk,
        params_json,
    )
}

pub fn execute_clean_temp_safe() -> OptimizerFixResult {
    let temp_dir = std::env::temp_dir();
    let cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(24 * 3600))
        .unwrap_or(SystemTime::UNIX_EPOCH);

    let mut freed_bytes: u64 = 0;
    let mut items_affected: usize = 0;

    if let Ok(entries) = std::fs::read_dir(&temp_dir) {
        for entry in entries.flatten().take(500) {
            let path = entry.path();
            let Ok(meta) = entry.metadata() else { continue };
            if !meta.is_file() {
                continue;
            }
            let modified = meta.modified().unwrap_or(SystemTime::now());
            if modified > cutoff {
                continue;
            }
            let size = meta.len();
            if std::fs::remove_file(&path).is_ok() {
                freed_bytes = freed_bytes.saturating_add(size);
                items_affected += 1;
            }
        }
    }

    OptimizerFixResult {
        action_id: "clean_temp_safe".into(),
        summary: format!(
            "Limpieza completada en {}: {} archivo(s) temporal(es) eliminado(s), {:.2} MB liberados.",
            temp_dir.display(),
            items_affected,
            freed_bytes as f64 / 1_048_576.0
        ),
        freed_bytes,
        items_affected,
    }
}

pub fn execute_optimizer_fix(
    db: &crate::db::Database,
    guardian: &GuardianEngine,
    auth_id: &str,
    action_id: &str,
    target: Option<&str>,
) -> PomaResult<OptimizerFixResult> {
    let target_str = target.unwrap_or("system");
    let params_json = serde_json::json!({
        "action_id": action_id,
        "target": target_str,
    })
    .to_string();

    let op_hash = guardian.consume_authorization(
        auth_id,
        "optimizer.apply",
        action_id,
        target_str,
        &params_json,
    )?;

    let result = match action_id {
        "clean_temp_safe" => execute_clean_temp_safe(),
        "open_startup_settings" => {
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                let _ = std::process::Command::new("cmd")
                    .args(["/C", "start", "", "ms-settings:startupapps"])
                    .creation_flags(0x08000000)
                    .spawn();
            }
            OptimizerFixResult {
                action_id: action_id.into(),
                summary: "Se abrió la configuración de Aplicaciones de inicio del sistema.".into(),
                freed_bytes: 0,
                items_affected: 1,
            }
        }
        "open_storage_settings" => {
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                let _ = std::process::Command::new("cmd")
                    .args(["/C", "start", "", "ms-settings:storagesense"])
                    .creation_flags(0x08000000)
                    .spawn();
            }
            OptimizerFixResult {
                action_id: action_id.into(),
                summary: "Se abrió la configuración de Almacenamiento del sistema.".into(),
                freed_bytes: 0,
                items_affected: 1,
            }
        }
        "open_task_manager" => {
            #[cfg(target_os = "windows")]
            {
                let _ = std::process::Command::new("taskmgr").spawn();
            }
            OptimizerFixResult {
                action_id: action_id.into(),
                summary: "Se abrió el Administrador de tareas.".into(),
                freed_bytes: 0,
                items_affected: 1,
            }
        }
        "terminate_process" => {
            let raw = target.ok_or_else(|| PomaError::Validation("Falta PID de proceso.".into()))?;
            let (pid_str, proc_name) = raw.split_once(':').unwrap_or((raw, ""));
            if is_critical_process(proc_name) {
                return Err(PomaError::GuardianDenied(format!(
                    "Proceso crítico bloqueado: {proc_name}"
                )));
            }
            let pid_num: u32 = pid_str
                .parse()
                .map_err(|_| PomaError::Validation("PID de proceso inválido.".into()))?;
            let mut sys = System::new();
            sys.refresh_processes(ProcessesToUpdate::All, true);
            let pid = Pid::from_u32(pid_num);
            if let Some(p) = sys.process(pid) {
                let real_name = p.name().to_string_lossy().into_owned();
                if is_critical_process(&real_name) {
                    return Err(PomaError::GuardianDenied(format!(
                        "Proceso crítico bloqueado: {real_name}"
                    )));
                }
                let killed = p.kill();
                OptimizerFixResult {
                    action_id: action_id.into(),
                    summary: if killed {
                        format!("Proceso '{}' (PID {}) finalizado correctamente.", real_name, pid_num)
                    } else {
                        format!("No se pudo finalizar '{}' (PID {}). Puede requerir privilegios adicionales.", real_name, pid_num)
                    },
                    freed_bytes: if killed { p.memory() } else { 0 },
                    items_affected: if killed { 1 } else { 0 },
                }
            } else {
                OptimizerFixResult {
                    action_id: action_id.into(),
                    summary: format!("El proceso PID {pid_num} ya no está en ejecución."),
                    freed_bytes: 0,
                    items_affected: 0,
                }
            }
        }
        other => {
            return Err(PomaError::Validation(format!(
                "Acción de optimización desconocida: {other}"
            )));
        }
    };

    let _ = db.insert_audit(
        "user",
        "optimizer.apply",
        action_id,
        Some(target_str),
        &op_hash,
        "medium",
        "executed",
        &result.summary,
        Some(&params_json),
        None,
    );

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::{CpuMetrics, DiskMetrics, MemoryMetrics, SoftwareSummary};

    #[test]
    fn test_optimizer_flags_confirmed_ram_and_disk() {
        let snap = SystemSnapshot {
            timestamp: "".into(),
            platform: "windows".into(),
            cpu: CpuMetrics {
                brand: "CPU".into(),
                core_count: 8,
                usage_percent: 20.0,
                frequency_mhz: None,
                temperature_c: None,
            },
            gpus: vec![],
            memory: MemoryMetrics {
                used_bytes: 90,
                available_bytes: 10,
                total_bytes: 100,
                swap_used_bytes: 0,
                swap_total_bytes: 0,
                usage_percent: 90.0,
                temperature_c: None,
            },
            disks: vec![DiskMetrics {
                name: "C:".into(),
                mount_point: "C:\\".into(),
                file_system: "NTFS".into(),
                total_bytes: 100,
                available_bytes: 5,
                usage_percent: 95.0,
                is_removable: false,
            }],
            top_processes: vec![],
            process_count: 50,
            software: SoftwareSummary {
                os_name: "Win".into(),
                os_version: "11".into(),
                kernel_version: "".into(),
                host_name: "PC".into(),
                uptime_seconds: 10,
                startup_items: vec![],
                installed_apps_count: None,
                installed_apps_sample: vec![],
                note: "".into(),
            },
        };
        let findings = analyze_snapshot(&snap);
        assert!(findings.iter().any(|f| f.id == "ram-high-pressure" && f.fix_action.is_some()));
        assert!(findings.iter().any(|f| f.id.starts_with("disk-critical-") && f.fix_action.is_some()));
    }

    #[test]
    fn test_critical_processes_protected() {
        assert!(is_critical_process("csrss.exe"));
        assert!(is_critical_process("LSASS.EXE"));
        assert!(is_critical_process("explorer.exe"));
        assert!(is_critical_process("poma-ai.exe"));
        assert!(!is_critical_process("notepad.exe"));
    }
}
