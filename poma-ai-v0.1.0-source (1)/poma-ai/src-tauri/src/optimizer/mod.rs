use crate::system::SystemSnapshot;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingCategory {
    Confirmed,
    Possible,
    General,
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
}

/// Evidence-based diagnostic analyzer. Never applies changes automatically.
pub fn analyze_snapshot(snap: &SystemSnapshot) -> Vec<OptimizationFinding> {
    let mut findings = Vec::new();

    // Confirmed high RAM pressure
    if snap.memory.usage_percent >= 85.0 {
        let used_gb = snap.memory.used_bytes as f64 / 1_073_741_824.0;
        let total_gb = snap.memory.total_bytes as f64 / 1_073_741_824.0;
        findings.push(OptimizationFinding {
            id: "ram-high-pressure".into(),
            category: FindingCategory::Confirmed,
            severity: "high".into(),
            title: "Presión elevada de memoria RAM".into(),
            diagnosis: "El consumo actual de memoria RAM supera el umbral del 85%.".into(),
            evidence: format!("Uso medido: {:.1}% ({:.1} GB de {:.1} GB).", snap.memory.usage_percent, used_gb, total_gb),
            proposed_change: "Revisar los procesos principales por consumo de RAM y cerrar únicamente aplicaciones de usuario no necesarias.".into(),
            expected_benefit: "Mayor fluidez general, menor uso de archivo de paginación/swap y mejor margen para modelos locales.".into(),
            risks: "Cerrar una aplicación con trabajo sin guardar puede provocar pérdida de datos.".into(),
            reversible: true,
            requires_authorization: true,
        });
    } else if snap.memory.usage_percent >= 70.0 {
        findings.push(OptimizationFinding {
            id: "ram-moderate-pressure".into(),
            category: FindingCategory::Possible,
            severity: "medium".into(),
            title: "Uso moderado-alto de memoria RAM".into(),
            diagnosis: "La memoria RAM se encuentra entre el 70% y el 85%.".into(),
            evidence: format!("Uso medido: {:.1}%.", snap.memory.usage_percent),
            proposed_change: "Considerar cuantizaciones más ligeras (p. ej. Q4_K_M) o modelos más compactos en Ollama si notas lentitud.".into(),
            expected_benefit: "Reducción de picos de memoria durante inferencia local.".into(),
            risks: "Un modelo más pequeño puede reducir ligeramente la precisión en tareas complejas.".into(),
            reversible: true,
            requires_authorization: false,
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
                proposed_change: "Auditar archivos temporales o modelos de IA en desuso y mover datos a otra unidad con permiso explícito.".into(),
                expected_benefit: "Evita fallos en actualizaciones, lentitud en SSD y errores de escritura.".into(),
                risks: "Eliminar archivos erróneos es irreversible si no existe copia de seguridad.".into(),
                reversible: false,
                requires_authorization: true,
            });
        } else if disk.usage_percent >= 80.0 {
            findings.push(OptimizationFinding {
                id: format!("disk-warning-{}", disk.mount_point),
                category: FindingCategory::Possible,
                severity: "medium".into(),
                title: format!("Espacio reducido en {}", disk.mount_point),
                diagnosis: "El volumen supera el 80% de ocupación.".into(),
                evidence: format!("Uso medido: {:.1}%.", disk.usage_percent),
                proposed_change: "Planificar limpieza periódica de cachés y revisar descargas antiguas.".into(),
                expected_benefit: "Mantiene el rendimiento óptimo de escritura en unidades NVMe/SSD.".into(),
                risks: "Ninguno al auditar; revisar siempre antes de borrar.".into(),
                reversible: true,
                requires_authorization: true,
            });
        }
    }

    // CPU pressure
    if snap.cpu.usage_percent >= 85.0 {
        let top = snap
            .top_processes
            .iter()
            .max_by(|a, b| a.cpu_percent.partial_cmp(&b.cpu_percent).unwrap_or(std::cmp::Ordering::Equal))
            .map(|p| format!("{} ({:.1}%)", p.name, p.cpu_percent))
            .unwrap_or_else(|| "sin detalle de procesos".into());
        findings.push(OptimizationFinding {
            id: "cpu-high-usage".into(),
            category: FindingCategory::Confirmed,
            severity: "medium".into(),
            title: "Carga elevada de CPU".into(),
            diagnosis: "La CPU supera el 85% de uso total en este muestreo.".into(),
            evidence: format!("CPU total: {:.1}%. Proceso destacado: {}.", snap.cpu.usage_percent, top),
            proposed_change: "Confirmar si hay una compilación o inferencia activa antes de tomar medidas.".into(),
            expected_benefit: "Menor temperatura, ruido de ventiladores y consumo energético.".into(),
            risks: "No cerrar procesos críticos del sistema operativo.".into(),
            reversible: true,
            requires_authorization: true,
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
                });
            }
        }
    }

    // General startup hygiene recommendation
    if snap.software.startup_items.len() >= 10 {
        findings.push(OptimizationFinding {
            id: "startup-many-items".into(),
            category: FindingCategory::Possible,
            severity: "low".into(),
            title: "Múltiples aplicaciones de inicio detectadas".into(),
            diagnosis: "Se detectaron 10 o más elementos configurados en el arranque.".into(),
            evidence: format!("{} elementos registrados en inicio.", snap.software.startup_items.len()),
            proposed_change: "Revisar cuáles no son esenciales desde el Administrador de tareas de Windows.".into(),
            expected_benefit: "Arranque más rápido y menor memoria ocupada en reposo.".into(),
            risks: "Deshabilitar utilidades de audio/drivers o antivirus puede afectar funciones del equipo.".into(),
            reversible: true,
            requires_authorization: true,
        });
    }

    // Always include a grounded general best practice for lightweight operation
    findings.push(OptimizationFinding {
        id: "general-ollama-monitoring".into(),
        category: FindingCategory::General,
        severity: "low".into(),
        title: "Monitorización bajo demanda activa".into(),
        diagnosis: "Poma AI solo consulta métricas intensivas mientras la vista Sistema está abierta.".into(),
        evidence: format!("{} procesos reportados en la última lectura.", snap.process_count),
        proposed_change: "Mantener intervalos de actualización de 3–5 segundos para minimizar el impacto de CPU.".into(),
        expected_benefit: "Consumo de CPU cercano a 0% en reposo.".into(),
        risks: "Ninguno.".into(),
        reversible: true,
        requires_authorization: false,
    });

    findings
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
            cpu: CpuMetrics { brand: "CPU".into(), core_count: 8, usage_percent: 20.0, frequency_mhz: None, temperature_c: None },
            gpus: vec![],
            memory: MemoryMetrics { used_bytes: 90, available_bytes: 10, total_bytes: 100, swap_used_bytes: 0, swap_total_bytes: 0, usage_percent: 90.0 },
            disks: vec![DiskMetrics { name: "C:".into(), mount_point: "C:\\".into(), file_system: "NTFS".into(), total_bytes: 100, available_bytes: 5, usage_percent: 95.0, is_removable: false }],
            top_processes: vec![],
            process_count: 50,
            software: SoftwareSummary { os_name: "Win".into(), os_version: "11".into(), kernel_version: "".into(), host_name: "PC".into(), uptime_seconds: 10, startup_items: vec![], installed_apps_count: None, installed_apps_sample: vec![], note: "".into() },
        };
        let findings = analyze_snapshot(&snap);
        assert!(findings.iter().any(|f| f.id == "ram-high-pressure"));
        assert!(findings.iter().any(|f| f.id.starts_with("disk-critical-")));
    }
}
