use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use sysinfo::{Components, Disks, ProcessesToUpdate, System};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuMetrics {
    pub brand: String,
    pub core_count: usize,
    pub usage_percent: f32,
    pub frequency_mhz: Option<u64>,
    pub temperature_c: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuMetrics {
    pub name: String,
    pub usage_percent: Option<f32>,
    pub vram_used_bytes: Option<u64>,
    pub vram_total_bytes: Option<u64>,
    pub vram_usage_percent: Option<f32>,
    pub temperature_c: Option<f32>,
    pub power_watts: Option<f32>,
    pub clock_mhz: Option<u64>,
    pub driver_version: Option<String>,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryMetrics {
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub total_bytes: u64,
    pub swap_used_bytes: u64,
    pub swap_total_bytes: u64,
    pub usage_percent: f32,
    pub temperature_c: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertThresholds {
    pub cpu_usage_pct: f32,
    pub cpu_temp_c: f32,
    pub ram_usage_pct: f32,
    pub gpu_usage_pct: f32,
    pub gpu_vram_pct: f32,
    pub gpu_temp_c: f32,
}

impl Default for AlertThresholds {
    fn default() -> Self {
        Self {
            cpu_usage_pct: 90.0,
            cpu_temp_c: 85.0,
            ram_usage_pct: 90.0,
            gpu_usage_pct: 95.0,
            gpu_vram_pct: 90.0,
            gpu_temp_c: 85.0,
        }
    }
}

impl AlertThresholds {
    pub fn from_settings(settings: &std::collections::HashMap<String, String>) -> Self {
        let mut t = Self::default();
        if let Some(v) = settings.get("alert_cpu_usage_pct").and_then(|s| s.parse().ok()) {
            t.cpu_usage_pct = v;
        }
        if let Some(v) = settings.get("alert_cpu_temp_c").and_then(|s| s.parse().ok()) {
            t.cpu_temp_c = v;
        }
        if let Some(v) = settings.get("alert_ram_usage_pct").and_then(|s| s.parse().ok()) {
            t.ram_usage_pct = v;
        }
        if let Some(v) = settings.get("alert_gpu_usage_pct").and_then(|s| s.parse().ok()) {
            t.gpu_usage_pct = v;
        }
        if let Some(v) = settings.get("alert_gpu_vram_pct").and_then(|s| s.parse().ok()) {
            t.gpu_vram_pct = v;
        }
        if let Some(v) = settings.get("alert_gpu_temp_c").and_then(|s| s.parse().ok()) {
            t.gpu_temp_c = v;
        }
        t
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemAlert {
    pub component: String, // "cpu" | "ram" | "gpu"
    pub metric: String,    // "usage" | "temperature" | "vram"
    pub value: f32,
    pub threshold: f32,
    pub severity: String,  // "warning" | "critical"
    pub title: String,
    pub message: String,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskMetrics {
    pub name: String,
    pub mount_point: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub usage_percent: f32,
    pub is_removable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
    pub cpu_percent: f32,
    pub memory_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoftwareSummary {
    pub os_name: String,
    pub os_version: String,
    pub kernel_version: String,
    pub host_name: String,
    pub uptime_seconds: u64,
    pub startup_items: Vec<String>,
    pub installed_apps_count: Option<usize>,
    pub installed_apps_sample: Vec<String>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemSnapshot {
    pub timestamp: String,
    pub platform: String,
    pub cpu: CpuMetrics,
    pub gpus: Vec<GpuMetrics>,
    pub memory: MemoryMetrics,
    pub disks: Vec<DiskMetrics>,
    pub top_processes: Vec<ProcessEntry>,
    pub process_count: usize,
    pub software: SoftwareSummary,
}

pub struct SystemMonitor {
    sys: Mutex<System>,
}

impl Default for SystemMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemMonitor {
    pub fn new() -> Self {
        // Lightweight initial handle — refreshes happen only on demand!
        let mut sys = System::new();
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        Self { sys: Mutex::new(sys) }
    }

    pub fn snapshot(&self, include_processes: bool, include_software: bool) -> SystemSnapshot {
        let mut sys = self.sys.lock().unwrap_or_else(|e| e.into_inner());
        sys.refresh_cpu_all();
        sys.refresh_memory();

        let cpus = sys.cpus();
        let brand = cpus
            .first()
            .map(|c| c.brand().trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "CPU".into());
        let core_count = cpus.len();
        let usage_percent = if core_count > 0 {
            cpus.iter().map(|c| c.cpu_usage()).sum::<f32>() / core_count as f32
        } else {
            0.0
        };
        let freq_sum: u64 = cpus.iter().map(|c| c.frequency()).sum();
        let frequency_mhz = if core_count > 0 && freq_sum > 0 {
            Some(freq_sum / core_count as u64)
        } else {
            None
        };

        let (cpu_temp_c, ram_temp_c) = query_cpu_and_ram_temperatures();

        let total_mem = sys.total_memory();
        let used_mem = sys.used_memory();
        let available_mem = sys.available_memory();
        let mem_pct = if total_mem > 0 {
            (used_mem as f32 / total_mem as f32) * 100.0
        } else {
            0.0
        };

        let disks_handle = Disks::new_with_refreshed_list();
        let disks: Vec<DiskMetrics> = disks_handle
            .iter()
            .filter(|d| d.total_space() > 0)
            .map(|d| {
                let total = d.total_space();
                let avail = d.available_space();
                let used = total.saturating_sub(avail);
                DiskMetrics {
                    name: d.name().to_string_lossy().into_owned(),
                    mount_point: d.mount_point().to_string_lossy().into_owned(),
                    file_system: d.file_system().to_string_lossy().into_owned(),
                    total_bytes: total,
                    available_bytes: avail,
                    usage_percent: if total > 0 {
                        (used as f32 / total as f32) * 100.0
                    } else {
                        0.0
                    },
                    is_removable: d.is_removable(),
                }
            })
            .collect();

        let (top_processes, process_count) = if include_processes {
            sys.refresh_processes(ProcessesToUpdate::All, true);
            let mut procs: Vec<ProcessEntry> = sys
                .processes()
                .iter()
                .map(|(pid, p)| ProcessEntry {
                    pid: pid.as_u32(),
                    name: p.name().to_string_lossy().into_owned(),
                    cpu_percent: p.cpu_usage(),
                    memory_bytes: p.memory(),
                })
                .collect();
            let count = procs.len();
            procs.sort_by(|a, b| {
                b.memory_bytes
                    .cmp(&a.memory_bytes)
                    .then_with(|| b.cpu_percent.partial_cmp(&a.cpu_percent).unwrap_or(std::cmp::Ordering::Equal))
            });
            procs.truncate(20);
            (procs, count)
        } else {
            (Vec::new(), sys.processes().len())
        };

        let gpus = query_nvidia_gpus();

        let software = if include_software {
            collect_software_summary()
        } else {
            SoftwareSummary {
                os_name: System::name().unwrap_or_else(|| std::env::consts::OS.into()),
                os_version: System::os_version().unwrap_or_else(|| "Desconocida".into()),
                kernel_version: System::kernel_version().unwrap_or_else(|| "N/D".into()),
                host_name: System::host_name().unwrap_or_else(|| "Local".into()),
                uptime_seconds: System::uptime(),
                startup_items: Vec::new(),
                installed_apps_count: None,
                installed_apps_sample: Vec::new(),
                note: "Carga detallada omitida en muestreo rápido.".into(),
            }
        };

        SystemSnapshot {
            timestamp: Utc::now().to_rfc3339(),
            platform: std::env::consts::OS.into(),
            cpu: CpuMetrics {
                brand,
                core_count,
                usage_percent,
                frequency_mhz,
                temperature_c: cpu_temp_c,
            },
            gpus,
            memory: MemoryMetrics {
                used_bytes: used_mem,
                available_bytes: available_mem,
                total_bytes: total_mem,
                swap_used_bytes: sys.used_swap(),
                swap_total_bytes: sys.total_swap(),
                usage_percent: mem_pct,
                temperature_c: ram_temp_c,
            },
            disks,
            top_processes,
            process_count,
            software,
        }
    }
}

pub fn evaluate_alerts(snap: &SystemSnapshot, thresholds: &AlertThresholds) -> Vec<SystemAlert> {
    let mut alerts = Vec::new();
    let ts = snap.timestamp.clone();

    if snap.cpu.usage_percent >= thresholds.cpu_usage_pct {
        alerts.push(SystemAlert {
            component: "cpu".into(),
            metric: "usage".into(),
            value: snap.cpu.usage_percent,
            threshold: thresholds.cpu_usage_pct,
            severity: if snap.cpu.usage_percent >= 95.0 { "critical" } else { "warning" }.into(),
            title: "Uso elevado de CPU".into(),
            message: format!(
                "El procesador está al {:.1}% (umbral {:.0}%).",
                snap.cpu.usage_percent, thresholds.cpu_usage_pct
            ),
            timestamp: ts.clone(),
        });
    }

    if let Some(temp) = snap.cpu.temperature_c {
        if temp >= thresholds.cpu_temp_c {
            alerts.push(SystemAlert {
                component: "cpu".into(),
                metric: "temperature".into(),
                value: temp,
                threshold: thresholds.cpu_temp_c,
                severity: if temp >= thresholds.cpu_temp_c + 7.0 { "critical" } else { "warning" }.into(),
                title: "Temperatura elevada de CPU".into(),
                message: format!(
                    "La CPU alcanza {:.1} °C (umbral {:.0} °C).",
                    temp, thresholds.cpu_temp_c
                ),
                timestamp: ts.clone(),
            });
        }
    }

    if snap.memory.usage_percent >= thresholds.ram_usage_pct {
        alerts.push(SystemAlert {
            component: "ram".into(),
            metric: "usage".into(),
            value: snap.memory.usage_percent,
            threshold: thresholds.ram_usage_pct,
            severity: if snap.memory.usage_percent >= 95.0 { "critical" } else { "warning" }.into(),
            title: "Memoria RAM casi llena".into(),
            message: format!(
                "La memoria RAM está al {:.1}% (umbral {:.0}%).",
                snap.memory.usage_percent, thresholds.ram_usage_pct
            ),
            timestamp: ts.clone(),
        });
    }

    for gpu in &snap.gpus {
        if let Some(u) = gpu.usage_percent {
            if u >= thresholds.gpu_usage_pct {
                alerts.push(SystemAlert {
                    component: "gpu".into(),
                    metric: "usage".into(),
                    value: u,
                    threshold: thresholds.gpu_usage_pct,
                    severity: "warning".into(),
                    title: format!("Uso alto de GPU ({})", gpu.name),
                    message: format!("GPU al {:.1}% (umbral {:.0}%).", u, thresholds.gpu_usage_pct),
                    timestamp: ts.clone(),
                });
            }
        }
        if let Some(vram_pct) = gpu.vram_usage_percent {
            if vram_pct >= thresholds.gpu_vram_pct {
                alerts.push(SystemAlert {
                    component: "gpu".into(),
                    metric: "vram".into(),
                    value: vram_pct,
                    threshold: thresholds.gpu_vram_pct,
                    severity: if vram_pct >= 95.0 { "critical" } else { "warning" }.into(),
                    title: format!("VRAM casi llena ({})", gpu.name),
                    message: format!("VRAM al {:.1}% (umbral {:.0}%).", vram_pct, thresholds.gpu_vram_pct),
                    timestamp: ts.clone(),
                });
            }
        }
        if let Some(t) = gpu.temperature_c {
            if t >= thresholds.gpu_temp_c {
                alerts.push(SystemAlert {
                    component: "gpu".into(),
                    metric: "temperature".into(),
                    value: t,
                    threshold: thresholds.gpu_temp_c,
                    severity: if t >= thresholds.gpu_temp_c + 5.0 { "critical" } else { "warning" }.into(),
                    title: format!("Temperatura alta de GPU ({})", gpu.name),
                    message: format!("La GPU alcanza {:.1} °C (umbral {:.0} °C).", t, thresholds.gpu_temp_c),
                    timestamp: ts.clone(),
                });
            }
        }
    }

    alerts
}

fn query_cpu_and_ram_temperatures() -> (Option<f32>, Option<f32>) {
    let components = Components::new_with_refreshed_list();
    let mut cpu_temp = components
        .iter()
        .find(|c| {
            let l = c.label().to_lowercase();
            l.contains("cpu")
                || l.contains("package")
                || l.contains("tctl")
                || l.contains("tdie")
                || l.contains("core")
                || l.contains("k10temp")
                || l.contains("coretemp")
        })
        .map(|c| c.temperature())
        .filter(|t| *t > 5.0 && *t < 130.0);

    #[allow(unused_mut)]
    let mut ram_temp = components
        .iter()
        .find(|c| {
            let l = c.label().to_lowercase();
            l.contains("ram") || l.contains("dimm") || l.contains("ddr") || l.contains("spd") || l.contains("memory")
        })
        .map(|c| c.temperature())
        .filter(|t| *t > 5.0 && *t < 120.0);

    #[cfg(target_os = "windows")]
    if cpu_temp.is_none() || ram_temp.is_none() {
        let (win_cpu, win_ram) = query_windows_cpu_and_ram_temps_c();
        if cpu_temp.is_none() {
            cpu_temp = win_cpu;
        }
        if ram_temp.is_none() {
            ram_temp = win_ram;
        }
    }

    #[cfg(target_os = "linux")]
    if cpu_temp.is_none() {
        cpu_temp = query_linux_thermal_zone_c();
    }

    (cpu_temp, ram_temp)
}

#[cfg(target_os = "windows")]
static WIN_THERMAL_CACHE: std::sync::OnceLock<Mutex<Option<(std::time::Instant, (Option<f32>, Option<f32>))>>> =
    std::sync::OnceLock::new();

#[cfg(target_os = "windows")]
pub fn invalidate_thermal_cache() {
    if let Some(cache) = WIN_THERMAL_CACHE.get() {
        if let Ok(mut guard) = cache.lock() {
            *guard = None;
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn invalidate_thermal_cache() {}

fn parse_temp_value_str(raw: &str) -> Option<f32> {
    let cleaned = raw
        .trim()
        .replace("°C", "")
        .replace("°F", "")
        .replace(',', ".");
    let token = cleaned.split_whitespace().next()?;
    let val = token.parse::<f32>().ok()?;
    if val > 5.0 && val < 130.0 {
        Some((val * 10.0).round() / 10.0)
    } else {
        None
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThermalSensorInfo {
    pub hardware: String,
    pub name: String,
    pub value_c: f32,
    pub kind: String, // "cpu" | "ram" | "other"
}

fn walk_lhm_json_full(
    node: &serde_json::Value,
    hw_kind: Option<&str>,
    hw_name: &str,
    in_temps: bool,
    best_cpu: &mut Option<(u8, f32)>,
    best_ram: &mut Option<(u8, f32)>,
    sensors: &mut Option<&mut Vec<ThermalSensorInfo>>,
) {
    let text = node.get("Text").and_then(|v| v.as_str()).unwrap_or("");
    let image = node.get("ImageURL").and_then(|v| v.as_str()).unwrap_or("");
    let lower = text.to_lowercase();
    let img_lower = image.to_lowercase();

    let (next_hw, next_hw_name) = if img_lower.contains("cpu") {
        (Some("cpu"), text)
    } else if img_lower.contains("ram") || img_lower.contains("memory") || img_lower.contains("dimm") {
        (Some("ram"), text)
    } else if img_lower.contains("mainboard") || img_lower.contains("chip") {
        (Some("board"), text)
    } else {
        (hw_kind, hw_name)
    };

    let next_in_temps = in_temps || lower == "temperatures" || lower.contains("temperat");

    if next_in_temps {
        if let Some(val_str) = node.get("Value").and_then(|v| v.as_str()) {
            if let Some(temp) = parse_temp_value_str(val_str) {
                let is_ram_label = lower.contains("dimm")
                    || lower.contains("ddr")
                    || lower.contains("dram")
                    || lower.contains("spd")
                    || lower.contains("memory")
                    || lower.contains("ram")
                    || lower.contains("ts0")
                    || lower.contains("ts1");
                let is_cpu_label = lower.contains("cpu")
                    || lower.contains("package")
                    || lower.contains("tctl")
                    || lower.contains("tdie");

                let mut matched_kind = "other";
                if next_hw == Some("ram") || is_ram_label {
                    matched_kind = "ram";
                    let prio = if lower.contains("dimm") || lower.contains("spd") || lower.contains("ts0") || lower.contains("ts1") {
                        3
                    } else if lower.contains("ddr") || lower.contains("dram") {
                        2
                    } else {
                        1
                    };
                    if best_ram.map(|(p, _)| prio > p).unwrap_or(true) {
                        *best_ram = Some((prio, temp));
                    }
                } else if next_hw == Some("cpu") || is_cpu_label {
                    matched_kind = "cpu";
                    let prio = if lower.contains("package") || lower.contains("tctl") || lower.contains("tdie") {
                        3
                    } else if lower.contains("average") || lower.contains("max") || lower.contains("core") {
                        2
                    } else {
                        1
                    };
                    if best_cpu.map(|(p, _)| prio > p).unwrap_or(true) {
                        *best_cpu = Some((prio, temp));
                    }
                }

                if let Some(list) = sensors.as_deref_mut() {
                    if !text.trim().is_empty() && !lower.contains("temperat") {
                        list.push(ThermalSensorInfo {
                            hardware: next_hw_name.to_string(),
                            name: text.to_string(),
                            value_c: temp,
                            kind: matched_kind.to_string(),
                        });
                    }
                }
            }
        }
    }

    if let Some(children) = node.get("Children").and_then(|v| v.as_array()) {
        for child in children {
            walk_lhm_json_full(child, next_hw, next_hw_name, next_in_temps, best_cpu, best_ram, sensors);
        }
    }
}

fn walk_lhm_json(
    node: &serde_json::Value,
    hw_kind: Option<&str>,
    in_temps: bool,
    best_cpu: &mut Option<(u8, f32)>,
    best_ram: &mut Option<f32>,
) {
    let mut ram_pair = best_ram.map(|v| (1u8, v));
    let mut none_sensors: Option<&mut Vec<ThermalSensorInfo>> = None;
    walk_lhm_json_full(node, hw_kind, "", in_temps, best_cpu, &mut ram_pair, &mut none_sensors);
    *best_ram = ram_pair.map(|(_, v)| v);
}

#[cfg(target_os = "windows")]
fn read_lhm_listener_port() -> u16 {
    if let Some(exe) = find_lhm_exe(None) {
        if let Some(dir) = std::path::Path::new(&exe).parent() {
            let cfg = dir.join("LibreHardwareMonitor.config");
            if let Ok(xml) = std::fs::read_to_string(&cfg) {
                let needle = "key=\"listenerPort\"";
                if let Some(pos) = xml.find(needle) {
                    if let Some(val_pos) = xml[pos..].find("value=\"") {
                        let start = pos + val_pos + 7;
                        if let Some(end) = xml[start..].find('"') {
                            if let Ok(port) = xml[start..start + end].trim().parse::<u16>() {
                                return port;
                            }
                        }
                    }
                }
            }
        }
    }
    8085
}

#[cfg(target_os = "windows")]
fn query_lhm_http_json_detailed() -> (bool, Option<f32>, Option<f32>, Vec<ThermalSensorInfo>) {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpStream};
    use std::time::Duration;

    let port = read_lhm_listener_port();
    let addr: SocketAddr = match format!("127.0.0.1:{port}").parse() {
        Ok(a) => a,
        Err(_) => return (false, None, None, Vec::new()),
    };
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(220)) else {
        return (false, None, None, Vec::new());
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(550)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(200)));
    let req = format!("GET /data.json HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    if stream.write_all(req.as_bytes()).is_err() {
        return (false, None, None, Vec::new());
    }
    let mut raw = Vec::new();
    if stream.read_to_end(&mut raw).is_err() {
        return (false, None, None, Vec::new());
    }
    let text = String::from_utf8_lossy(&raw);
    let Some((_, body)) = text.split_once("\r\n\r\n") else {
        return (false, None, None, Vec::new());
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(body) else {
        return (false, None, None, Vec::new());
    };
    let mut best_cpu: Option<(u8, f32)> = None;
    let mut best_ram: Option<(u8, f32)> = None;
    let mut list = Vec::new();
    let mut list_opt = Some(&mut list);
    walk_lhm_json_full(&json, None, "", false, &mut best_cpu, &mut best_ram, &mut list_opt);
    (true, best_cpu.map(|(_, t)| t), best_ram.map(|(_, t)| t), list)
}

pub fn get_thermal_diagnostics() -> Vec<ThermalSensorInfo> {
    #[cfg(target_os = "windows")]
    {
        let (_, _, _, sensors) = query_lhm_http_json_detailed();
        return sensors;
    }
    #[cfg(target_os = "linux")]
    {
        let mut out = Vec::new();
        let components = Components::new_with_refreshed_list();
        for c in components.iter() {
            let t = c.temperature();
            if t > 5.0 && t < 130.0 {
                let l = c.label().to_lowercase();
                let kind = if l.contains("ram") || l.contains("dimm") || l.contains("ddr") {
                    "ram"
                } else if l.contains("cpu") || l.contains("core") || l.contains("tctl") || l.contains("package") {
                    "cpu"
                } else {
                    "other"
                };
                out.push(ThermalSensorInfo {
                    hardware: "sysinfo".into(),
                    name: c.label().to_string(),
                    value_c: (t * 10.0).round() / 10.0,
                    kind: kind.into(),
                });
            }
        }
        return out;
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        Vec::new()
    }
}

#[cfg(target_os = "windows")]
fn query_windows_cpu_and_ram_temps_c() -> (Option<f32>, Option<f32>) {
    use std::os::windows::process::CommandExt;
    use std::time::{Duration, Instant};

    let cache = WIN_THERMAL_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = cache.lock() {
        if let Some((ts, vals)) = *guard {
            let ttl = if vals.0.is_none() && vals.1.is_none() {
                Duration::from_millis(600)
            } else {
                Duration::from_secs(3)
            };
            if ts.elapsed() < ttl {
                return vals;
            }
        }
    }

    // Fast path 1: LibreHardwareMonitor built-in local JSON server (instant, zero PowerShell!)
    let (lhm_http_ok, mut cpu_temp, mut ram_temp, _) = query_lhm_http_json_detailed();

    // Path 2: WMI namespaces ONLY if LHM HTTP was not reachable (avoids slow PowerShell every cycle
    // when LHM is already answering cleanly and the RAM module simply lacks a physical TSOD sensor).
    if !lhm_http_ok && (cpu_temp.is_none() || ram_temp.is_none()) {
        let ps = r#"
          $cpu = $null; $ram = $null;
          foreach ($ns in @('root\LibreHardwareMonitor', 'root\OpenHardwareMonitor')) {
            $sensors = Get-CimInstance -Namespace $ns -ClassName Sensor -ErrorAction SilentlyContinue;
            if (-not $sensors) {
              $sensors = Get-WmiObject -Namespace $ns -Class Sensor -ErrorAction SilentlyContinue;
            }
            if ($sensors) {
              $temps = @($sensors | Where-Object { $_.SensorType -eq 'Temperature' -and [double]$_.Value -gt 5 -and [double]$_.Value -lt 130 });
              if ($temps.Count -gt 0) {
                $cpuPick = $temps | Where-Object { ($_.Identifier -match 'cpu' -or $_.Name -match 'CPU|Package|Tctl|Tdie') -and $_.Name -match 'Package|Tctl|Tdie|Average|Max' } | Select-Object -First 1;
                if (-not $cpuPick) { $cpuPick = $temps | Where-Object { $_.Identifier -match 'cpu' -or $_.Name -match 'CPU|Core' } | Select-Object -First 1; }
                if ($cpuPick) { $cpu = [string]::Format([System.Globalization.CultureInfo]::InvariantCulture, '{0:0.0}', [double]$cpuPick.Value) }
                $ramPick = $temps | Where-Object { $_.Identifier -match 'ram|memory|dimm' -or $_.Name -match 'DIMM|RAM|Memory|SPD|DDR|DRAM|TS0|TS1' } | Select-Object -First 1;
                if ($ramPick) { $ram = [string]::Format([System.Globalization.CultureInfo]::InvariantCulture, '{0:0.0}', [double]$ramPick.Value) }
                if ($cpu -or $ram) { break }
              }
            }
          }
          if (-not $cpu) {
            $zones = Get-CimInstance -ClassName Win32_PerfFormattedData_Counters_ThermalZoneInformation -ErrorAction SilentlyContinue;
            if ($zones) {
              foreach ($z in $zones) {
                $raw = if ($z.HighPrecisionTemperature -gt 2000) { ($z.HighPrecisionTemperature / 10.0) - 273.15 }
                       elseif ($z.Temperature -gt 200) { $z.Temperature - 273.15 }
                       else { $null };
                if ($null -ne $raw -and $raw -gt 5 -and $raw -lt 130) {
                  $r = [math]::Round($raw, 1);
                  if ([math]::Abs($r - 27.9) -gt 0.15 -and [math]::Abs($r - 27.8) -gt 0.15 -and [math]::Abs($r - 25.0) -gt 0.15) {
                    $cpu = [string]::Format([System.Globalization.CultureInfo]::InvariantCulture, '{0:0.0}', $r); break
                  }
                }
              }
            }
          }
          Write-Output "CPU=$cpu;RAM=$ram"
        "#;
        let mut cmd = std::process::Command::new("powershell");
        cmd.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", ps])
            .stdin(std::process::Stdio::null())
            .creation_flags(0x08000000);
        if let Ok(out) = cmd.output() {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                for part in text.trim().split(';') {
                    if let Some(v) = part.strip_prefix("CPU=") {
                        if cpu_temp.is_none() {
                            cpu_temp = parse_temp_value_str(v);
                        }
                    } else if let Some(v) = part.strip_prefix("RAM=") {
                        if ram_temp.is_none() {
                            ram_temp = parse_temp_value_str(v);
                        }
                    }
                }
            }
        }
    }

    let result = (cpu_temp, ram_temp);
    if result.0.is_some() || result.1.is_some() {
        if let Ok(mut guard) = cache.lock() {
            *guard = Some((Instant::now(), result));
        }
    }
    result
}

#[cfg(target_os = "linux")]
fn query_linux_thermal_zone_c() -> Option<f32> {
    let entries = std::fs::read_dir("/sys/class/thermal").ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name()?.to_string_lossy();
        if !name.starts_with("thermal_zone") {
            continue;
        }
        if let Ok(raw) = std::fs::read_to_string(path.join("temp")) {
            if let Ok(milli) = raw.trim().parse::<f32>() {
                let c = if milli > 200.0 { milli / 1000.0 } else { milli };
                if c > 1.0 && c < 140.0 {
                    return Some(c);
                }
            }
        }
    }
    None
}

/// Real GPU telemetry via official `nvidia-smi` CLI if present; returns empty vec otherwise
/// so we never fabricate GPU metrics.
fn query_nvidia_gpus() -> Vec<GpuMetrics> {
    let mut cmd = std::process::Command::new("nvidia-smi");
    cmd.args([
        "--query-gpu=name,utilization.gpu,memory.used,memory.total,temperature.gpu,power.draw,clocks.gr,driver_version",
        "--format=csv,noheader,nounits",
    ])
    .stdin(std::process::Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let Ok(output) = cmd.output() else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let parse_f32 = |s: &str| s.trim().parse::<f32>().ok();
    let parse_u64 = |s: &str| s.trim().parse::<u64>().ok();

    text.lines()
        .filter_map(|line| {
            let cols: Vec<&str> = line.split(',').collect();
            if cols.len() < 8 {
                return None;
            }
            let used = parse_u64(cols[2]).map(|mb| mb * 1024 * 1024);
            let total = parse_u64(cols[3]).map(|mb| mb * 1024 * 1024);
            let vram_usage_percent = match (used, total) {
                (Some(u), Some(t)) if t > 0 => Some((u as f32 / t as f32) * 100.0),
                _ => None,
            };
            Some(GpuMetrics {
                name: cols[0].trim().to_string(),
                usage_percent: parse_f32(cols[1]),
                vram_used_bytes: used,
                vram_total_bytes: total,
                vram_usage_percent,
                temperature_c: parse_f32(cols[4]),
                power_watts: parse_f32(cols[5]),
                clock_mhz: parse_u64(cols[6]),
                driver_version: Some(cols[7].trim().to_string()).filter(|s| !s.is_empty()),
                source: "nvidia-smi".into(),
            })
        })
        .collect()
}

fn collect_software_summary() -> SoftwareSummary {
    let mut startup_items = Vec::new();
    let mut installed_apps_sample = Vec::new();
    let note: String;

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let run_ps = |script: &str| -> Vec<String> {
            let mut cmd = std::process::Command::new("powershell");
            cmd.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script])
                .stdin(std::process::Stdio::null())
                .creation_flags(0x08000000);
            match cmd.output() {
                Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty())
                    .take(40)
                    .collect(),
                _ => Vec::new(),
            }
        };
        // Only count ACTIVE (enabled) current-user startup apps by cross-checking Windows StartupApproved keys
        // (disabled apps remain in HKCU\...\Run but have an odd first byte like 0x03 in StartupApproved\Run).
        startup_items = run_ps(
            "$items = @(); \
             $approvedRun = Get-ItemProperty -Path 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run' -ErrorAction SilentlyContinue; \
             $reg = Get-ItemProperty -Path 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run' -ErrorAction SilentlyContinue; \
             if ($reg) { \
               foreach ($p in ($reg.PSObject.Properties | Where-Object { $_.Name -notmatch '^PS' })) { \
                 $disabled = $false; \
                 if ($approvedRun -and $approvedRun.PSObject.Properties[$p.Name]) { \
                   $b = $approvedRun.PSObject.Properties[$p.Name].Value; \
                   if ($b -is [byte[]] -and $b.Length -gt 0 -and (($b[0] -band 1) -eq 1)) { $disabled = $true } \
                 }; \
                 if (-not $disabled) { $items += $p.Name } \
               } \
             }; \
             $approvedDir = Get-ItemProperty -Path 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\StartupFolder' -ErrorAction SilentlyContinue; \
             $dir = [Environment]::GetFolderPath('Startup'); \
             if (Test-Path $dir) { \
               foreach ($f in (Get-ChildItem -Path $dir -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -ne 'desktop.ini' })) { \
                 $disabled = $false; \
                 if ($approvedDir -and $approvedDir.PSObject.Properties[$f.Name]) { \
                   $b = $approvedDir.PSObject.Properties[$f.Name].Value; \
                   if ($b -is [byte[]] -and $b.Length -gt 0 -and (($b[0] -band 1) -eq 1)) { $disabled = $true } \
                 }; \
                 if (-not $disabled) { $items += $f.BaseName } \
               } \
             }; \
             $items | Sort-Object -Unique",
        );
        installed_apps_sample = run_ps(
            "Get-ItemProperty HKLM:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\* -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName } | Select-Object -ExpandProperty DisplayName | Sort-Object -Unique",
        );
        note = "Aplicaciones de inicio del usuario actual (HKCU\\Run y carpeta Inicio).".into();
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(home) = std::env::var("HOME") {
            let autostart = std::path::Path::new(&home).join(".config/autostart");
            if let Ok(rd) = std::fs::read_dir(autostart) {
                for e in rd.flatten().take(30) {
                    startup_items.push(e.file_name().to_string_lossy().into_owned());
                }
            }
        }
        if let Ok(rd) = std::fs::read_dir("/usr/share/applications") {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if n.ends_with(".desktop") {
                    installed_apps_sample.push(n.trim_end_matches(".desktop").to_string());
                }
            }
            installed_apps_sample.sort();
            installed_apps_sample.truncate(40);
        }
        note = "Entorno Linux detectado: entradas de inicio (~/.config/autostart) y aplicaciones .desktop.".into();
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        note = "Enumeración de software no disponible en esta plataforma.".into();
    }

    let count = if installed_apps_sample.is_empty() {
        None
    } else {
        Some(installed_apps_sample.len())
    };

    SoftwareSummary {
        os_name: System::name().unwrap_or_else(|| std::env::consts::OS.into()),
        os_version: System::os_version().unwrap_or_else(|| "Desconocida".into()),
        kernel_version: System::kernel_version().unwrap_or_else(|| "N/D".into()),
        host_name: System::host_name().unwrap_or_else(|| "Local".into()),
        uptime_seconds: System::uptime(),
        startup_items,
        installed_apps_count: count,
        installed_apps_sample,
        note,
    }
}

pub const LHM_DOWNLOAD_URL: &str =
    "https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/releases";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LhmStatus {
    pub installed: bool,
    pub running: bool,
    pub exe_path: Option<String>,
    pub download_url: String,
}

fn find_lhm_exe(custom_path: Option<&str>) -> Option<String> {
    if let Some(p) = custom_path.map(str::trim).filter(|s| !s.is_empty()) {
        if std::path::Path::new(p).exists() {
            return Some(p.to_string());
        }
    }

    #[cfg(target_os = "windows")]
    {
        let mut candidates: Vec<String> = Vec::new();
        if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
            candidates.push(format!("{local_app}\\LibreHardwareMonitor\\LibreHardwareMonitor.exe"));
            candidates.push(format!("{local_app}\\Programs\\LibreHardwareMonitor\\LibreHardwareMonitor.exe"));
        }
        if let Ok(pf) = std::env::var("ProgramFiles") {
            candidates.push(format!("{pf}\\LibreHardwareMonitor\\LibreHardwareMonitor.exe"));
        }
        if let Ok(pf86) = std::env::var("ProgramFiles(x86)") {
            candidates.push(format!("{pf86}\\LibreHardwareMonitor\\LibreHardwareMonitor.exe"));
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            candidates.push(format!("{profile}\\Downloads\\LibreHardwareMonitor\\LibreHardwareMonitor.exe"));
            candidates.push(format!("{profile}\\Desktop\\LibreHardwareMonitor\\LibreHardwareMonitor.exe"));
            candidates.push(format!("{profile}\\LibreHardwareMonitor\\LibreHardwareMonitor.exe"));
        }
        candidates.push("C:\\Tools\\LibreHardwareMonitor\\LibreHardwareMonitor.exe".into());
        candidates.push("C:\\Herramientas\\LibreHardwareMonitor\\LibreHardwareMonitor.exe".into());
        candidates.push("C:\\LibreHardwareMonitor\\LibreHardwareMonitor.exe".into());

        for c in candidates {
            if std::path::Path::new(&c).exists() {
                return Some(c);
            }
        }
    }

    None
}

fn is_lhm_running() -> bool {
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    sys.processes().values().any(|p| {
        let name = p.name().to_string_lossy().to_lowercase();
        name.contains("librehardwaremonitor") || name.contains("openhardwaremonitor")
    })
}

pub fn get_lhm_status(custom_path: Option<&str>) -> LhmStatus {
    let exe_path = find_lhm_exe(custom_path);
    let running = is_lhm_running();
    LhmStatus {
        installed: exe_path.is_some() || running,
        running,
        exe_path,
        download_url: LHM_DOWNLOAD_URL.to_string(),
    }
}

fn upsert_lhm_config_key(xml: &str, key: &str, value: &str) -> String {
    let needle = format!("key=\"{key}\"");
    if let Some(pos) = xml.find(&needle) {
        if let Some(line_start) = xml[..pos].rfind('<') {
            if let Some(rel_end) = xml[line_start..].find("/>") {
                let line_end = line_start + rel_end + 2;
                let replacement = format!("<add key=\"{key}\" value=\"{value}\" />");
                let mut out = String::with_capacity(xml.len() + 32);
                out.push_str(&xml[..line_start]);
                out.push_str(&replacement);
                out.push_str(&xml[line_end..]);
                return out;
            }
        }
    }
    if let Some(close_pos) = xml.find("</appSettings>") {
        let insert = format!("    <add key=\"{key}\" value=\"{value}\" />\n  ");
        let mut out = String::with_capacity(xml.len() + insert.len());
        out.push_str(&xml[..close_pos]);
        out.push_str(&insert);
        out.push_str(&xml[close_pos..]);
        return out;
    }
    xml.to_string()
}

fn ensure_lhm_background_config(exe_path: &str) {
    let Some(dir) = std::path::Path::new(exe_path).parent() else {
        return;
    };
    let cfg_path = dir.join("LibreHardwareMonitor.config");
    let base_xml = std::fs::read_to_string(&cfg_path).unwrap_or_else(|_| {
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<configuration>\n  <appSettings>\n  </appSettings>\n</configuration>\n".to_string()
    });
    let mut updated = upsert_lhm_config_key(&base_xml, "startMinMenuItem", "true");
    updated = upsert_lhm_config_key(&updated, "minTrayMenuItem", "true");
    updated = upsert_lhm_config_key(&updated, "runWebServerMenuItem", "true");
    updated = upsert_lhm_config_key(&updated, "listenerPort", "8085");
    updated = upsert_lhm_config_key(&updated, "cpuMenuItem", "true");
    updated = upsert_lhm_config_key(&updated, "ramMenuItem", "true");
    updated = upsert_lhm_config_key(&updated, "mainboardMenuItem", "true");
    let _ = std::fs::write(&cfg_path, updated);
}

pub fn start_lhm_service(custom_path: Option<&str>) -> crate::error::PomaResult<String> {
    invalidate_thermal_cache();
    if is_lhm_running() {
        return Ok("LibreHardwareMonitor ya estaba en ejecución.".to_string());
    }
    let Some(exe) = find_lhm_exe(custom_path) else {
        return Err(crate::error::PomaError::NotFound(
            "No se encontró LibreHardwareMonitor.exe en tu equipo. Descárgalo o selecciona su ubicación.".into(),
        ));
    };

    // Configure LHM to start silently minimized to tray + enable local JSON sensor server
    ensure_lhm_background_config(&exe);

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let escaped = exe.replace('\'', "''");
        let ps = format!("Start-Process -FilePath '{escaped}' -Verb RunAs -WindowStyle Hidden");
        let mut cmd = std::process::Command::new("powershell");
        cmd.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &ps])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .creation_flags(0x08000000);
        cmd.spawn()
            .map_err(|e| crate::error::PomaError::Io(format!("No se pudo iniciar LibreHardwareMonitor: {e}")))?;
        Ok("LibreHardwareMonitor iniciado en segundo plano (acepta el aviso de permisos si Windows lo solicita).".to_string())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = exe;
        Err(crate::error::PomaError::Validation(
            "LibreHardwareMonitor solo está disponible en Windows.".into(),
        ))
    }
}

pub fn stop_lhm_service() -> crate::error::PomaResult<String> {
    invalidate_thermal_cache();
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // 1) Try standard termination first
        for img in ["LibreHardwareMonitor.exe", "OpenHardwareMonitor.exe"] {
            let mut cmd = std::process::Command::new("taskkill");
            cmd.args(["/F", "/IM", img, "/T"])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .creation_flags(0x08000000);
            let _ = cmd.output();
        }
        // 2) Because LHM runs elevated (Administrator), a non-elevated taskkill gets Access Denied;
        //    if still running, invoke elevated taskkill so it actually closes.
        if is_lhm_running() {
            let ps = "Start-Process -FilePath 'taskkill.exe' -ArgumentList '/F','/IM','LibreHardwareMonitor.exe','/T' -Verb RunAs -WindowStyle Hidden -Wait";
            let mut cmd = std::process::Command::new("powershell");
            cmd.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", ps])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .creation_flags(0x08000000);
            let _ = cmd.output();
        }
        if is_lhm_running() {
            return Err(crate::error::PomaError::Io(
                "No se pudo cerrar LibreHardwareMonitor (se requiere aceptar el aviso de permisos de Windows).".into(),
            ));
        }
        Ok("LibreHardwareMonitor cerrado correctamente.".to_string())
    }

    #[cfg(not(target_os = "windows"))]
    {
        Ok("LibreHardwareMonitor no está disponible en esta plataforma.".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_system_snapshot_returns_real_metrics() {
        let mon = SystemMonitor::new();
        let snap = mon.snapshot(true, true);
        assert!(snap.memory.total_bytes > 0);
        assert!(snap.cpu.core_count > 0);
        assert!(snap.cpu.usage_percent >= 0.0);
        assert!(snap.process_count > 0);
    }

    #[test]
    fn test_walk_lhm_json_extracts_cpu_and_ram_temps() {
        let sample = serde_json::json!({
            "Children": [{
                "Text": "MY-PC",
                "Children": [
                    {
                        "Text": "AMD Ryzen 7",
                        "ImageURL": "images_icon/cpu.png",
                        "Children": [{
                            "Text": "Temperatures",
                            "Children": [
                                { "Text": "Core (Tctl/Tdie)", "Value": "54,6 °C" }
                            ]
                        }]
                    },
                    {
                        "Text": "Generic Memory",
                        "ImageURL": "images_icon/ram.png",
                        "Children": [{
                            "Text": "Temperatures",
                            "Children": [
                                { "Text": "DIMM #1", "Value": "38.2 °C" }
                            ]
                        }]
                    }
                ]
            }]
        });
        let mut best_cpu = None;
        let mut best_ram = None;
        walk_lhm_json(&sample, None, false, &mut best_cpu, &mut best_ram);
        assert_eq!(best_cpu.map(|(_, t)| t), Some(54.6));
        assert_eq!(best_ram, Some(38.2));
    }

    #[test]
    fn test_walk_lhm_json_full_detects_superio_ram_and_lists_sensors() {
        let sample = serde_json::json!({
            "Children": [{
                "Text": "MY-PC",
                "Children": [
                    {
                        "Text": "Intel Core i7",
                        "ImageURL": "images_icon/cpu.png",
                        "Children": [{
                            "Text": "Temperatures",
                            "Children": [
                                { "Text": "CPU Package", "Value": "61.0 °C" }
                            ]
                        }]
                    },
                    {
                        "Text": "ITE IT8688E",
                        "ImageURL": "images_icon/mainboard.png",
                        "Children": [{
                            "Text": "Temperatures",
                            "Children": [
                                { "Text": "DDR4 TS0", "Value": "41,5 °C" }
                            ]
                        }]
                    }
                ]
            }]
        });
        let mut best_cpu = None;
        let mut best_ram = None;
        let mut sensors = Vec::new();
        let mut sensors_opt = Some(&mut sensors);
        walk_lhm_json_full(
            &sample,
            None,
            "Root",
            false,
            &mut best_cpu,
            &mut best_ram,
            &mut sensors_opt,
        );
        assert_eq!(best_cpu.map(|(_, t)| t), Some(61.0));
        assert_eq!(best_ram.map(|(_, t)| t), Some(41.5));
        assert_eq!(sensors.len(), 2);
        assert!(sensors.iter().any(|s| s.kind == "cpu" && s.name == "CPU Package"));
        assert!(sensors.iter().any(|s| s.kind == "ram" && s.name == "DDR4 TS0"));
    }
}
