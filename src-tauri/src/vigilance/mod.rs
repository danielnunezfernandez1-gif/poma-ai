use crate::db::{Database, VigilanceSample, VigilanceSpike};
use crate::error::PomaResult;
use crate::system::{AlertThresholds, ProcessEntry, SystemMonitor, SystemSnapshot};
use chrono::{DateTime, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VigilancePattern {
    pub id: String,
    pub kind: String, // "recurring_process" | "time_pattern" | "thermal_anomaly" | "ram_leak_trend" | "vram_saturation"
    pub severity: String, // "info" | "warning" | "critical"
    pub title: String,
    pub diagnosis: String,
    pub evidence: String,
    pub recommendation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VigilanceReport {
    pub enabled: bool,
    pub sample_count: usize,
    pub spike_count: usize,
    pub recent_samples: Vec<VigilanceSample>,
    pub recent_spikes: Vec<VigilanceSpike>,
    pub patterns: Vec<VigilancePattern>,
    pub summary: String,
}

pub struct VigilanceService {
    last_spike_at: Mutex<HashMap<String, Instant>>,
}

impl Default for VigilanceService {
    fn default() -> Self {
        Self::new()
    }
}

impl VigilanceService {
    pub fn new() -> Self {
        Self {
            last_spike_at: Mutex::new(HashMap::new()),
        }
    }

    fn should_record_spike(&self, key: &str, cooldown: Duration) -> bool {
        let Ok(mut map) = self.last_spike_at.lock() else {
            return true;
        };
        let now = Instant::now();
        let allowed = map
            .get(key)
            .map(|t| now.duration_since(*t) >= cooldown)
            .unwrap_or(true);
        if allowed {
            map.insert(key.to_string(), now);
        }
        allowed
    }

    /// Persists a lightweight telemetry sample and checks for threshold breaches or abrupt spikes.
    /// Captures Top 5 processes ONLY when a spike actually occurs to keep idle CPU near zero.
    pub fn record_sample_and_detect_spikes(
        &self,
        db: &Database,
        monitor: &SystemMonitor,
        snap: &SystemSnapshot,
        thresholds: &AlertThresholds,
    ) -> Vec<VigilanceSpike> {
        let g0 = snap.gpus.first();
        let recent_before = db.list_vigilance_samples(24).unwrap_or_default();

        let _ = db.insert_vigilance_sample(
            &snap.timestamp,
            snap.cpu.usage_percent,
            snap.cpu.temperature_c,
            snap.memory.usage_percent,
            snap.memory.temperature_c,
            g0.and_then(|g| g.usage_percent),
            g0.and_then(|g| g.vram_usage_percent),
            g0.and_then(|g| g.temperature_c),
        );

        let mean = |vals: Vec<f32>| -> f32 {
            if vals.is_empty() {
                0.0
            } else {
                vals.iter().sum::<f32>() / vals.len() as f32
            }
        };

        let cpu_base = mean(recent_before.iter().map(|s| s.cpu_pct).collect());
        let cpu_temp_base = mean(recent_before.iter().filter_map(|s| s.cpu_temp).collect());
        let ram_base = mean(recent_before.iter().map(|s| s.ram_pct).collect());
        let gpu_base = mean(recent_before.iter().filter_map(|s| s.gpu_pct).collect());
        let vram_base = mean(recent_before.iter().filter_map(|s| s.gpu_vram_pct).collect());
        let gpu_temp_base = mean(recent_before.iter().filter_map(|s| s.gpu_temp).collect());

        let has_baseline = recent_before.len() >= 4;
        let mut candidates: Vec<(&str, &str, f32, f32, &str, String)> = Vec::new();

        // CPU usage
        if snap.cpu.usage_percent >= thresholds.cpu_usage_pct
            || (has_baseline && snap.cpu.usage_percent >= cpu_base + 25.0 && snap.cpu.usage_percent >= 65.0)
        {
            let sev = if snap.cpu.usage_percent >= 95.0 { "critical" } else { "warning" };
            candidates.push((
                "cpu",
                "usage",
                snap.cpu.usage_percent,
                cpu_base,
                sev,
                format!("Pico de uso de CPU: {:.1}% (base {:.1}%)", snap.cpu.usage_percent, cpu_base),
            ));
        }
        // CPU temp
        if let Some(t) = snap.cpu.temperature_c {
            if t >= thresholds.cpu_temp_c
                || (has_baseline && cpu_temp_base > 5.0 && t >= cpu_temp_base + 12.0 && t >= 70.0)
            {
                let sev = if t >= thresholds.cpu_temp_c + 7.0 { "critical" } else { "warning" };
                candidates.push((
                    "cpu",
                    "temperature",
                    t,
                    cpu_temp_base,
                    sev,
                    format!("Pico térmico de CPU: {:.1} °C (base {:.1} °C)", t, cpu_temp_base),
                ));
            }
        }
        // RAM usage
        if snap.memory.usage_percent >= thresholds.ram_usage_pct
            || (has_baseline && snap.memory.usage_percent >= ram_base + 18.0 && snap.memory.usage_percent >= 78.0)
        {
            let sev = if snap.memory.usage_percent >= 95.0 { "critical" } else { "warning" };
            candidates.push((
                "ram",
                "usage",
                snap.memory.usage_percent,
                ram_base,
                sev,
                format!("Pico de uso de RAM: {:.1}% (base {:.1}%)", snap.memory.usage_percent, ram_base),
            ));
        }
        // GPU / VRAM / Temp
        if let Some(g) = g0 {
            if let Some(u) = g.usage_percent {
                if u >= thresholds.gpu_usage_pct || (has_baseline && u >= gpu_base + 30.0 && u >= 75.0) {
                    candidates.push((
                        "gpu",
                        "usage",
                        u,
                        gpu_base,
                        "warning",
                        format!("Pico de GPU: {:.1}% (base {:.1}%)", u, gpu_base),
                    ));
                }
            }
            if let Some(vr) = g.vram_usage_percent {
                if vr >= thresholds.gpu_vram_pct || (has_baseline && vr >= vram_base + 22.0 && vr >= 75.0) {
                    let sev = if vr >= 95.0 { "critical" } else { "warning" };
                    candidates.push((
                        "gpu",
                        "vram",
                        vr,
                        vram_base,
                        sev,
                        format!("Pico de VRAM: {:.1}% (base {:.1}%)", vr, vram_base),
                    ));
                }
            }
            if let Some(gt) = g.temperature_c {
                if gt >= thresholds.gpu_temp_c
                    || (has_baseline && gpu_temp_base > 5.0 && gt >= gpu_temp_base + 12.0 && gt >= 72.0)
                {
                    let sev = if gt >= thresholds.gpu_temp_c + 5.0 { "critical" } else { "warning" };
                    candidates.push((
                        "gpu",
                        "temperature",
                        gt,
                        gpu_temp_base,
                        sev,
                        format!("Pico térmico de GPU: {:.1} °C (base {:.1} °C)", gt, gpu_temp_base),
                    ));
                }
            }
        }

        if candidates.is_empty() {
            return Vec::new();
        }

        // Cooldown gate before taking expensive process snapshot
        let filtered: Vec<_> = candidates
            .into_iter()
            .filter(|(c, m, _, _, _, _)| {
                let key = format!("{c}:{m}");
                self.should_record_spike(&key, Duration::from_secs(90))
            })
            .collect();

        if filtered.is_empty() {
            return Vec::new();
        }

        let procs_snap = monitor.snapshot(true, false);
        let top5: Vec<ProcessEntry> = procs_snap.top_processes.into_iter().take(5).collect();
        let top_json = serde_json::to_string(&top5).unwrap_or_else(|_| "[]".into());
        let top_names = if top5.is_empty() {
            String::new()
        } else {
            let names: Vec<String> = top5.iter().take(3).map(|p| p.name.clone()).collect();
            format!(" · Procesos principales: {}", names.join(", "))
        };

        let mut recorded = Vec::new();
        for (comp, metric, peak, base, sev, mut summary) in filtered {
            summary.push_str(&top_names);
            if let Ok(sp) = db.insert_vigilance_spike(
                &snap.timestamp,
                comp,
                metric,
                peak,
                base,
                sev,
                &top_json,
                &summary,
            ) {
                recorded.push(sp);
            }
        }
        recorded
    }

    pub fn build_report(&self, db: &Database) -> PomaResult<VigilanceReport> {
        let enabled = db
            .get_setting("background_monitoring_enabled")?
            .map(|v| v == "true")
            .unwrap_or(false);
        let samples = db.list_vigilance_samples(240)?;
        let spikes = db.list_vigilance_spikes(80)?;
        let patterns = analyze_patterns(&samples, &spikes);

        let summary = if !enabled {
            "Poma Vigilance está desactivado. Actívalo en Configuración para registrar picos y patrones en segundo plano.".to_string()
        } else if spikes.is_empty() && samples.len() < 5 {
            "Recopilando datos iniciales del equipo. Los patrones aparecerán automáticamente cuando se acumulen muestras o picos.".to_string()
        } else if patterns.is_empty() {
            format!(
                "Estabilidad normal: {} muestras analizadas y {} pico(s) registrados sin patrones anómalos recurrentes.",
                samples.len(),
                spikes.len()
            )
        } else {
            format!(
                "Se han detectado {} patrón(es) relevantes en {} muestras y {} pico(s) recientes.",
                patterns.len(),
                samples.len(),
                spikes.len()
            )
        };

        Ok(VigilanceReport {
            enabled,
            sample_count: samples.len(),
            spike_count: spikes.len(),
            recent_samples: samples.into_iter().rev().take(60).rev().collect(),
            recent_spikes: spikes,
            patterns,
            summary,
        })
    }
}

/// Pure deterministic pattern detector (easy to unit test without hardware or UI).
pub fn analyze_patterns(samples: &[VigilanceSample], spikes: &[VigilanceSpike]) -> Vec<VigilancePattern> {
    let mut patterns = Vec::new();

    // 1. Recurring culprit process across spikes
    let mut proc_counts: HashMap<String, usize> = HashMap::new();
    for sp in spikes {
        if let Ok(procs) = serde_json::from_str::<Vec<ProcessEntry>>(&sp.top_processes_json) {
            if let Some(first) = procs.first() {
                let name = first.name.trim().to_string();
                if !name.is_empty() {
                    *proc_counts.entry(name).or_insert(0) += 1;
                }
            }
        }
    }
    let mut top_culprits: Vec<(String, usize)> = proc_counts.into_iter().filter(|(_, c)| *c >= 3).collect();
    top_culprits.sort_by(|a, b| b.1.cmp(&a.1));
    if let Some((proc_name, count)) = top_culprits.first() {
        patterns.push(VigilancePattern {
            id: format!("proc-{}", proc_name.to_lowercase()),
            kind: "recurring_process".into(),
            severity: if *count >= 6 { "critical" } else { "warning" }.into(),
            title: format!("Proceso recurrente en picos: {proc_name}"),
            diagnosis: format!(
                "El proceso '{proc_name}' aparece como principal consumidor en {count} de los últimos {} picos registrados.",
                spikes.len()
            ),
            evidence: format!("{count} ocurrencias como proceso #1 durante picos de uso o temperatura."),
            recommendation: "Revisa si se trata de una tarea esperada (juegos, renderizado, modelos IA, navegador) o si conviene limitar pestañas/procesos de inicio.".into(),
        });
    }

    // 2. Time-of-day clustering pattern
    let mut hour_counts: HashMap<u32, usize> = HashMap::new();
    for sp in spikes {
        if let Ok(dt) = DateTime::parse_from_rfc3339(&sp.timestamp) {
            *hour_counts.entry(dt.with_timezone(&Utc).hour()).or_insert(0) += 1;
        }
    }
    if let Some((hour, count)) = hour_counts.into_iter().max_by_key(|(_, c)| *c) {
        if count >= 4 && spikes.len() >= 5 && (count as f32 / spikes.len() as f32) >= 0.5 {
            patterns.push(VigilancePattern {
                id: format!("hour-{hour}"),
                kind: "time_pattern".into(),
                severity: "info".into(),
                title: format!("Patrón horario de picos (~{hour:02}:00 UTC)"),
                diagnosis: format!(
                    "El {:.0}% de los picos recientes se concentran en torno a las {hour:02}:00 UTC.",
                    (count as f32 / spikes.len() as f32) * 100.0
                ),
                evidence: format!("{count} de {} picos ocurrieron en la misma franja horaria.", spikes.len()),
                recommendation: "Comprueba si hay copias de seguridad, actualizaciones de Windows, antivirus o automatizaciones programadas en esa hora.".into(),
            });
        }
    }

    // 3. Thermal anomaly under low/medium CPU load
    let high_temp_low_load: Vec<&VigilanceSample> = samples
        .iter()
        .filter(|s| s.cpu_temp.map(|t| t >= 75.0).unwrap_or(false) && s.cpu_pct < 35.0)
        .collect();
    if high_temp_low_load.len() >= 3 {
        let max_t = high_temp_low_load
            .iter()
            .filter_map(|s| s.cpu_temp)
            .fold(0.0f32, f32::max);
        patterns.push(VigilancePattern {
            id: "thermal-low-load".into(),
            kind: "thermal_anomaly".into(),
            severity: if max_t >= 85.0 { "critical" } else { "warning" }.into(),
            title: "Temperatura elevada de CPU con carga baja".into(),
            diagnosis: format!(
                "Se registraron {} muestras con CPU ≥ 75 °C (máx. {max_t:.1} °C) estando por debajo del 35% de uso.",
                high_temp_low_load.len()
            ),
            evidence: format!("{} lecturas anómalas de relación temperatura/carga.", high_temp_low_load.len()),
            recommendation: "Revisa la limpieza de ventiladores/filtros, curva de ventilación, flujo de aire de la caja o estado de la pasta térmica.".into(),
        });
    }

    // 4. Sustained RAM growth trend (possible memory leak)
    if samples.len() >= 12 {
        let chunk = samples.len() / 3;
        let first_avg: f32 = samples[..chunk].iter().map(|s| s.ram_pct).sum::<f32>() / chunk as f32;
        let last_avg: f32 =
            samples[samples.len() - chunk..].iter().map(|s| s.ram_pct).sum::<f32>() / chunk as f32;
        let growth = last_avg - first_avg;
        if growth >= 15.0 && last_avg >= 68.0 {
            patterns.push(VigilancePattern {
                id: "ram-growth-trend".into(),
                kind: "ram_leak_trend".into(),
                severity: if last_avg >= 85.0 { "critical" } else { "warning" }.into(),
                title: "Tendencia sostenida de aumento de memoria RAM".into(),
                diagnosis: format!(
                    "El consumo medio de RAM subió de {first_avg:.1}% a {last_avg:.1}% (+{growth:.1} puntos) a lo largo de la ventana analizada."
                ),
                evidence: format!("Comparativa entre el primer tercio ({first_avg:.1}%) y el último tercio ({last_avg:.1}%) de {} muestras.", samples.len()),
                recommendation: "Posible fuga de memoria o acumulación de pestañas/modelos cargados. Revisa los procesos con mayor RAM en Poma System.".into(),
            });
        }
    }

    // 5. Frequent VRAM saturation
    let vram_spikes = spikes
        .iter()
        .filter(|s| s.component == "gpu" && s.metric == "vram")
        .count();
    if vram_spikes >= 3 {
        patterns.push(VigilancePattern {
            id: "vram-saturation".into(),
            kind: "vram_saturation".into(),
            severity: "warning".into(),
            title: "Saturación frecuente de memoria VRAM".into(),
            diagnosis: format!(
                "Se han producido {vram_spikes} picos de VRAM recientemente. Cuando se llena, el sistema vuelca datos a RAM y baja el rendimiento."
            ),
            evidence: format!("{vram_spikes} alertas de VRAM registradas."),
            recommendation: "Usa modelos locales más ligeros (ej. qwen3:4b o cuantización Q4) o reduce la carga gráfica simultánea.".into(),
        });
    }

    patterns
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_sample(i: i64, cpu: f32, cpu_t: Option<f32>, ram: f32) -> VigilanceSample {
        VigilanceSample {
            id: i,
            timestamp: Utc::now().to_rfc3339(),
            cpu_pct: cpu,
            cpu_temp: cpu_t,
            ram_pct: ram,
            ram_temp: None,
            gpu_pct: None,
            gpu_vram_pct: None,
            gpu_temp: None,
        }
    }

    #[test]
    fn test_analyze_patterns_detects_culprit_thermal_and_ram_trend() {
        let mut samples = Vec::new();
        for i in 0..15 {
            let ram = 45.0 + (i as f32 * 2.5);
            let temp = if i < 4 { Some(81.0) } else { Some(55.0) };
            samples.push(mk_sample(i, 20.0, temp, ram));
        }
        let proc_json = serde_json::to_string(&vec![ProcessEntry {
            pid: 123,
            name: "chrome.exe".into(),
            cpu_percent: 65.0,
            memory_bytes: 2_000_000_000,
        }])
        .unwrap();
        let spikes: Vec<VigilanceSpike> = (0..5)
            .map(|i| VigilanceSpike {
                id: format!("s{i}"),
                timestamp: "2026-12-26T14:10:00Z".into(),
                component: "cpu".into(),
                metric: "usage".into(),
                peak_value: 92.0,
                baseline_value: 25.0,
                severity: "warning".into(),
                top_processes_json: proc_json.clone(),
                summary: "Pico".into(),
            })
            .collect();

        let patterns = analyze_patterns(&samples, &spikes);
        assert!(patterns.iter().any(|p| p.kind == "recurring_process"));
        assert!(patterns.iter().any(|p| p.kind == "thermal_anomaly"));
        assert!(patterns.iter().any(|p| p.kind == "ram_leak_trend"));
        assert!(patterns.iter().any(|p| p.kind == "time_pattern"));
    }
}
