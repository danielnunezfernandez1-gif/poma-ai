import {
  AlertTriangle,
  ChevronDown,
  ChevronRight,
  Cpu,
  ExternalLink,
  FolderSearch,
  HardDrive,
  MemoryStick,
  Monitor,
  Pause,
  Play,
  RefreshCw,
  Square,
  Thermometer,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { MetricSparkline } from "../components/MetricSparkline";
import { formatBytes, formatShortError, formatUptime } from "../lib/format";
import { api } from "../lib/tauri";
import type { LhmStatus, SystemSnapshot, ThermalSensorInfo } from "../lib/types";
import { useApp } from "../store/appStore";

const MAX_POINTS = 36;

export function SystemView() {
  const { monitoringIntervalMs, setMonitoringIntervalMs, nativeReady, systemAlerts, setSystemAlerts, pushToast } = useApp();
  const [snap, setSnap] = useState<SystemSnapshot | null>(null);
  const [lhmStatus, setLhmStatus] = useState<LhmStatus | null>(null);
  const [lhmBusy, setLhmBusy] = useState(false);
  const [showSensors, setShowSensors] = useState(false);
  const [thermalSensors, setThermalSensors] = useState<ThermalSensorInfo[]>([]);
  const lhmTimersRef = useRef<number[]>([]);
  const [cpuHistory, setCpuHistory] = useState<number[]>([]);
  const [cpuTempHistory, setCpuTempHistory] = useState<number[]>([]);
  const [ramHistory, setRamHistory] = useState<number[]>([]);
  const [ramTempHistory, setRamTempHistory] = useState<number[]>([]);
  const [gpuUsageHistory, setGpuUsageHistory] = useState<number[]>([]);
  const [gpuVramHistory, setGpuVramHistory] = useState<number[]>([]);
  const [gpuTempHistory, setGpuTempHistory] = useState<number[]>([]);

  const [openCpu, setOpenCpu] = useState(true);
  const [openRam, setOpenRam] = useState(true);
  const [openGpu, setOpenGpu] = useState(true);

  const [paused, setPaused] = useState(false);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    return () => {
      for (const id of lhmTimersRef.current) {
        window.clearTimeout(id);
      }
      lhmTimersRef.current = [];
    };
  }, []);

  const loadThermalDiagnostics = useCallback(async () => {
    if (!nativeReady) return;
    try {
      const list = await api.getThermalDiagnostics();
      setThermalSensors(list);
    } catch {
      setThermalSensors([]);
    }
  }, [nativeReady]);

  const refreshLhm = useCallback(async () => {
    if (!nativeReady) return;
    try {
      const st = await api.getLhmStatus();
      setLhmStatus(st);
    } catch {
      // ignore
    }
  }, [nativeReady]);

  const poll = useCallback(
    async (withSoftware = false) => {
      if (!nativeReady) return;
      setLoading(true);
      try {
        const [data, alerts] = await Promise.all([
          api.getSystemSnapshot(true, withSoftware),
          api.evaluateSystemAlerts(),
        ]);
        setSnap(data);
        setSystemAlerts(alerts);

        setCpuHistory((prev) => [...prev.slice(-(MAX_POINTS - 1)), data.cpu.usage_percent]);
        if (data.cpu.temperature_c !== null) {
          setCpuTempHistory((prev) => [...prev.slice(-(MAX_POINTS - 1)), data.cpu.temperature_c as number]);
        }
        setRamHistory((prev) => [...prev.slice(-(MAX_POINTS - 1)), data.memory.usage_percent]);
        if (data.memory.temperature_c !== null) {
          setRamTempHistory((prev) => [...prev.slice(-(MAX_POINTS - 1)), data.memory.temperature_c as number]);
        }
        const g0 = data.gpus[0];
        if (g0) {
          if (g0.usage_percent !== null) {
            setGpuUsageHistory((prev) => [...prev.slice(-(MAX_POINTS - 1)), g0.usage_percent as number]);
          }
          if (g0.vram_usage_percent !== null) {
            setGpuVramHistory((prev) => [...prev.slice(-(MAX_POINTS - 1)), g0.vram_usage_percent as number]);
          }
          if (g0.temperature_c !== null) {
            setGpuTempHistory((prev) => [...prev.slice(-(MAX_POINTS - 1)), g0.temperature_c as number]);
          }
        }
      } finally {
        setLoading(false);
      }
    },
    [nativeReady, setSystemAlerts]
  );

  useEffect(() => {
    void poll(true);
    void refreshLhm();
  }, [poll, refreshLhm]);

  useEffect(() => {
    if (paused || !nativeReady) return;
    const id = window.setInterval(() => {
      if (document.visibilityState === "visible") {
        void poll(false);
      }
    }, monitoringIntervalMs);
    return () => window.clearInterval(id);
  }, [paused, monitoringIntervalMs, poll, nativeReady]);

  const handleStartLhm = async () => {
    setLhmBusy(true);
    for (const id of lhmTimersRef.current) {
      window.clearTimeout(id);
    }
    lhmTimersRef.current = [];
    try {
      const msg = await api.startLhmService();
      pushToast("success", msg);
      for (const delayMs of [1000, 2500, 4500, 7000, 10000]) {
        const id = window.setTimeout(() => {
          void refreshLhm();
          void poll(false);
          if (showSensors) {
            void loadThermalDiagnostics();
          }
        }, delayMs);
        lhmTimersRef.current.push(id);
      }
    } catch (err) {
      pushToast("error", formatShortError(err));
    } finally {
      setLhmBusy(false);
    }
  };

  const handleStopLhm = async () => {
    setLhmBusy(true);
    try {
      const msg = await api.stopLhmService();
      pushToast("info", msg);
      await refreshLhm();
    } catch (err) {
      pushToast("error", formatShortError(err));
    } finally {
      setLhmBusy(false);
    }
  };

  const handleLocateLhm = async () => {
    try {
      const picked = await api.pickLhmExeDialog();
      if (picked) {
        pushToast("success", "Ubicación de LibreHardwareMonitor guardada.");
        await refreshLhm();
      }
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const cpuAlert = systemAlerts.find((a) => a.component === "cpu");
  const ramAlert = systemAlerts.find((a) => a.component === "ram");
  const gpuAlert = systemAlerts.find((a) => a.component === "gpu");

  return (
    <div className="mx-auto max-w-6xl space-y-5">
      {/* Alert banner */}
      {systemAlerts.length > 0 && (
        <div className="rounded-xl border border-red-500/40 bg-red-950/35 p-4 space-y-1.5">
          <div className="flex items-center gap-2 text-sm font-semibold text-red-200">
            <span className="relative flex h-2.5 w-2.5 shrink-0">
              <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-red-400 opacity-80" />
              <span className="relative inline-flex h-2.5 w-2.5 rounded-full bg-red-500" />
            </span>
            <AlertTriangle className="h-4 w-4 text-red-400" />
            Alertas activas de rendimiento / temperatura ({systemAlerts.length})
          </div>
          <ul className="space-y-1 pl-6 text-xs text-red-100/90 list-disc">
            {systemAlerts.map((a, idx) => (
              <li key={`${a.component}-${a.metric}-${idx}`}>
                <strong>{a.title}:</strong> {a.message}
              </li>
            ))}
          </ul>
        </div>
      )}

      {/* LibreHardwareMonitor status / download / start / stop */}
      {nativeReady && lhmStatus && (
        <div
          className={`poma-panel px-4 py-3 flex flex-wrap items-center justify-between gap-3 ${
            !lhmStatus.installed ? "border-amber-500/35 bg-amber-950/15" : ""
          }`}
        >
          {!lhmStatus.installed ? (
            <>
              <button
                type="button"
                onClick={() => void api.openExternalUrl(lhmStatus.download_url)}
                className="flex items-center gap-2.5 text-left group min-w-0 flex-1"
              >
                <Thermometer className="h-4 w-4 text-amber-400 shrink-0" />
                <div className="min-w-0">
                  <div className="text-xs font-semibold text-amber-200 group-hover:text-amber-100 flex items-center gap-1.5">
                    LibreHardwareMonitor no está instalado — Toca aquí para descargarlo
                    <ExternalLink className="h-3.5 w-3.5 shrink-0" />
                  </div>
                  <div className="text-2xs text-mist-400">
                    Permite leer temperaturas reales de CPU/RAM en Windows sin dar permisos permanentes de administrador a Poma AI.
                  </div>
                </div>
              </button>
              <button
                type="button"
                onClick={() => void handleLocateLhm()}
                className="poma-btn-secondary !py-1.5 !text-2xs shrink-0"
                title="Si ya lo descargaste en otra carpeta, selecciona LibreHardwareMonitor.exe"
              >
                <FolderSearch className="h-3.5 w-3.5 text-emerald-400" />
                Ya lo tengo (ubicar .exe)
              </button>
            </>
          ) : (
            <>
              <div className="flex items-center gap-2.5 text-xs">
                <Thermometer className="h-4 w-4 text-emerald-400 shrink-0" />
                <div>
                  <div className="font-medium text-mist-100">
                    LibreHardwareMonitor{" "}
                    <span className={lhmStatus.running ? "text-emerald-300" : "text-mist-400"}>
                      ({lhmStatus.running ? "En ejecución" : "Detenido"})
                    </span>
                  </div>
                  <div className="text-2xs text-mist-400">
                    Control directo de sensores térmicos reales de CPU/RAM.
                  </div>
                </div>
              </div>
              <div className="flex items-center gap-2">
                {!lhmStatus.running ? (
                  <button
                    type="button"
                    disabled={lhmBusy}
                    onClick={() => void handleStartLhm()}
                    className="poma-btn-primary !py-1.5 !text-xs"
                  >
                    <Play className="h-3.5 w-3.5" />
                    {lhmBusy ? "Iniciando..." : "Ejecutar LibreHardwareMonitor"}
                  </button>
                ) : (
                  <button
                    type="button"
                    disabled={lhmBusy}
                    onClick={() => void handleStopLhm()}
                    className="poma-btn-danger !py-1.5 !text-xs"
                  >
                    <Square className="h-3 w-3" />
                    {lhmBusy ? "Cerrando..." : "Cerrar LibreHardwareMonitor"}
                  </button>
                )}
              </div>
            </>
          )}
        </div>
      )}

      {/* Controls */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="text-xs text-mist-400">
          {snap ? (
            <>
              {snap.software.os_name} {snap.software.os_version} · Equipo{" "}
              <span className="text-mist-200">{snap.software.host_name}</span> · Activo{" "}
              {formatUptime(snap.software.uptime_seconds)}
            </>
          ) : (
            "Recopilando telemetría real del sistema..."
          )}
        </div>

        <div className="flex items-center gap-2">
          <select
            value={monitoringIntervalMs}
            onChange={(e) => void setMonitoringIntervalMs(Number(e.target.value))}
            className="poma-input !w-auto !py-1.5 !text-xs"
            aria-label="Intervalo de actualización"
          >
            <option value={1500}>Cada 1.5s</option>
            <option value={3000}>Cada 3s</option>
            <option value={5000}>Cada 5s</option>
            <option value={10000}>Cada 10s</option>
          </select>
          <button
            type="button"
            onClick={() => setPaused((p) => !p)}
            className="poma-btn-secondary !py-1.5 !text-xs"
          >
            {paused ? <Play className="h-3.5 w-3.5" /> : <Pause className="h-3.5 w-3.5" />}
            {paused ? "Reanudar" : "Pausar"}
          </button>
          <button
            type="button"
            onClick={() => {
              void poll(true);
              void refreshLhm();
            }}
            disabled={loading}
            className="poma-btn-secondary !py-1.5 !text-xs"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
            Actualizar
          </button>
        </div>
      </div>

      {/* Collapsible CPU Card */}
      <div
        className={`poma-panel p-5 space-y-3 ${
          cpuAlert ? "!border-red-500/50 bg-red-950/15" : ""
        }`}
      >
        <button
          type="button"
          onClick={() => setOpenCpu((v) => !v)}
          className="flex w-full items-start justify-between gap-4 text-left"
        >
          <div className="space-y-1">
            <div className="flex items-center gap-2 text-xs text-mist-400">
              {openCpu ? <ChevronDown className="h-4 w-4" /> : <ChevronRight className="h-4 w-4" />}
              <Cpu className="h-4 w-4 text-emerald-400" />
              Procesador (CPU)
              {cpuAlert && (
                <span className="inline-flex items-center gap-1 rounded-full bg-red-500/20 px-2 py-0.5 text-2xs font-medium text-red-300 border border-red-500/40">
                  <span className="h-1.5 w-1.5 rounded-full bg-red-400 animate-ping" />
                  Alerta
                </span>
              )}
            </div>
            <div className="flex items-baseline gap-4 pl-6">
              <span className="text-2xl font-semibold text-mist-100">
                {snap ? `${snap.cpu.usage_percent.toFixed(1)}%` : "—"}
              </span>
              <span className="inline-flex items-center gap-1 text-sm text-mist-300">
                <Thermometer className="h-3.5 w-3.5 text-amber-400" />
                {snap?.cpu.temperature_c != null
                  ? `${snap.cpu.temperature_c.toFixed(1)} °C`
                  : "Sensor térmico no expuesto"}
              </span>
            </div>
            <div className="pl-6 text-xs text-mist-400 truncate max-w-[480px]">
              {snap?.cpu.brand ?? "—"}
            </div>
          </div>
          <div className="text-right text-xs text-mist-400 space-y-1 shrink-0">
            <div>{snap ? `${snap.cpu.core_count} hilos` : ""}</div>
            <div>{snap?.cpu.frequency_mhz ? `${snap.cpu.frequency_mhz} MHz` : ""}</div>
          </div>
        </button>

        {openCpu && (
          <div className="grid grid-cols-1 gap-4 pt-2 border-t border-emerald-500/10 md:grid-cols-2">
            <div className="space-y-1">
              <div className="text-2xs uppercase tracking-wider text-mist-400">
                Porcentaje de uso (%)
              </div>
              <MetricSparkline values={cpuHistory} max={100} />
            </div>
            <div className="space-y-1">
              <div className="text-2xs uppercase tracking-wider text-mist-400">
                Temperatura CPU (°C)
              </div>
              {cpuTempHistory.length > 0 ? (
                <MetricSparkline values={cpuTempHistory} max={110} color="#f59e0b" />
              ) : (
                <div className="flex h-[56px] items-center rounded-lg border border-emerald-500/10 bg-obsidian-950/60 px-3 text-xs text-mist-500">
                  El hardware/Windows no expone zona térmica sin controlador de sensores.
                </div>
              )}
            </div>
          </div>
        )}
      </div>

      {/* Collapsible RAM Card */}
      <div
        className={`poma-panel p-5 space-y-3 ${
          ramAlert ? "!border-red-500/50 bg-red-950/15" : ""
        }`}
      >
        <button
          type="button"
          onClick={() => setOpenRam((v) => !v)}
          className="flex w-full items-start justify-between gap-4 text-left"
        >
          <div className="space-y-1">
            <div className="flex items-center gap-2 text-xs text-mist-400">
              {openRam ? <ChevronDown className="h-4 w-4" /> : <ChevronRight className="h-4 w-4" />}
              <MemoryStick className="h-4 w-4 text-emerald-400" />
              Memoria RAM
              {ramAlert && (
                <span className="inline-flex items-center gap-1 rounded-full bg-red-500/20 px-2 py-0.5 text-2xs font-medium text-red-300 border border-red-500/40">
                  <span className="h-1.5 w-1.5 rounded-full bg-red-400 animate-ping" />
                  Alerta
                </span>
              )}
            </div>
            <div className="flex items-baseline gap-4 pl-6">
              <span className="text-2xl font-semibold text-mist-100">
                {snap ? `${snap.memory.usage_percent.toFixed(1)}%` : "—"}
              </span>
              <span className="inline-flex items-center gap-1 text-sm text-mist-300">
                <Thermometer className="h-3.5 w-3.5 text-amber-400" />
                {snap?.memory.temperature_c != null
                  ? `${snap.memory.temperature_c.toFixed(1)} °C`
                  : "Sensor DIMM no expuesto"}
              </span>
            </div>
            <div className="pl-6 text-xs text-mist-400">
              {snap
                ? `${formatBytes(snap.memory.used_bytes)} usadas · ${formatBytes(snap.memory.available_bytes)} disponibles`
                : "—"}
            </div>
          </div>
          <div className="text-right text-xs text-mist-400 space-y-1 shrink-0">
            <div>Total: {snap ? formatBytes(snap.memory.total_bytes) : "—"}</div>
            <div>
              Swap:{" "}
              {snap
                ? `${formatBytes(snap.memory.swap_used_bytes)} / ${formatBytes(snap.memory.swap_total_bytes)}`
                : "—"}
            </div>
          </div>
        </button>

        {openRam && (
          <div className="grid grid-cols-1 gap-4 pt-2 border-t border-emerald-500/10 md:grid-cols-2">
            <div className="space-y-1">
              <div className="text-2xs uppercase tracking-wider text-mist-400">
                Uso de RAM (%)
              </div>
              <MetricSparkline values={ramHistory} max={100} color="#34d399" />
            </div>
            <div className="space-y-1">
              <div className="text-2xs uppercase tracking-wider text-mist-400">
                Temperatura RAM (°C)
              </div>
              {ramTempHistory.length > 0 ? (
                <MetricSparkline values={ramTempHistory} max={100} color="#f59e0b" />
              ) : (
                <div className="space-y-1.5">
                  <div className="flex h-[56px] items-center rounded-lg border border-emerald-500/10 bg-obsidian-950/60 px-3 text-xs text-mist-500">
                    Tus módulos RAM o el SO no exponen sensor térmico SPD (no se inventan métricas).
                  </div>
                  {nativeReady && (
                    <div className="space-y-1.5">
                      <button
                        type="button"
                        onClick={() => {
                          const next = !showSensors;
                          setShowSensors(next);
                          if (next) void loadThermalDiagnostics();
                        }}
                        className="text-2xs text-emerald-400 hover:text-emerald-300 underline"
                      >
                        {showSensors ? "Ocultar diagnóstico de sensores LHM" : "Ver sensores térmicos reales detectados (LHM)"}
                      </button>
                      {showSensors && (
                        <div className="max-h-32 overflow-y-auto rounded-lg border border-emerald-500/10 bg-obsidian-950 p-2 text-[11px] space-y-0.5">
                          {thermalSensors.length === 0 ? (
                            <div className="text-mist-500">LHM no expone sensores HTTP en este momento (verifica que esté ejecutándose).</div>
                          ) : (
                            thermalSensors.map((s, i) => (
                              <div key={i} className="flex justify-between gap-2 text-mist-300">
                                <span className="truncate">{s.hardware} · {s.name}</span>
                                <span className="font-mono text-amber-300 shrink-0">{s.value_c.toFixed(1)} °C</span>
                              </div>
                            ))
                          )}
                        </div>
                      )}
                    </div>
                  )}
                </div>
              )}
            </div>
          </div>
        )}
      </div>

      {/* Collapsible GPU Card */}
      <div
        className={`poma-panel p-5 space-y-3 ${
          gpuAlert ? "!border-red-500/50 bg-red-950/15" : ""
        }`}
      >
        <button
          type="button"
          onClick={() => setOpenGpu((v) => !v)}
          className="flex w-full items-start justify-between gap-4 text-left"
        >
          <div className="space-y-1">
            <div className="flex items-center gap-2 text-xs text-mist-400">
              {openGpu ? <ChevronDown className="h-4 w-4" /> : <ChevronRight className="h-4 w-4" />}
              <Monitor className="h-4 w-4 text-emerald-400" />
              Tarjeta gráfica (GPU & VRAM)
              {gpuAlert && (
                <span className="inline-flex items-center gap-1 rounded-full bg-red-500/20 px-2 py-0.5 text-2xs font-medium text-red-300 border border-red-500/40">
                  <span className="h-1.5 w-1.5 rounded-full bg-red-400 animate-ping" />
                  Alerta
                </span>
              )}
            </div>
            {snap && snap.gpus.length > 0 ? (
              <div className="flex flex-wrap items-baseline gap-4 pl-6">
                <span className="text-xl font-semibold text-mist-100">{snap.gpus[0].name}</span>
                <span className="text-sm text-emerald-300">
                  Uso: {snap.gpus[0].usage_percent != null ? `${snap.gpus[0].usage_percent.toFixed(0)}%` : "N/D"}
                </span>
                <span className="text-sm text-cyan-300">
                  VRAM:{" "}
                  {snap.gpus[0].vram_usage_percent != null
                    ? `${snap.gpus[0].vram_usage_percent.toFixed(1)}%`
                    : "N/D"}
                </span>
                <span className="inline-flex items-center gap-1 text-sm text-amber-300">
                  <Thermometer className="h-3.5 w-3.5" />
                  {snap.gpus[0].temperature_c != null ? `${snap.gpus[0].temperature_c.toFixed(0)} °C` : "N/D"}
                </span>
              </div>
            ) : (
              <div className="pl-6 text-xs text-mist-400">
                No se detectó telemetría NVIDIA (nvidia-smi no disponible en este equipo).
              </div>
            )}
          </div>
          {snap && snap.gpus.length > 0 && (
            <div className="text-right text-xs text-mist-400 space-y-1 shrink-0">
              <div>
                {snap.gpus[0].vram_used_bytes != null && snap.gpus[0].vram_total_bytes != null
                  ? `${formatBytes(snap.gpus[0].vram_used_bytes)} / ${formatBytes(snap.gpus[0].vram_total_bytes)}`
                  : ""}
              </div>
              <div>
                {snap.gpus[0].power_watts != null ? `${snap.gpus[0].power_watts.toFixed(0)} W` : ""}
                {snap.gpus[0].clock_mhz != null ? ` · ${snap.gpus[0].clock_mhz} MHz` : ""}
              </div>
            </div>
          )}
        </button>

        {openGpu && snap && snap.gpus.length > 0 && (
          <div className="grid grid-cols-1 gap-4 pt-2 border-t border-emerald-500/10 md:grid-cols-3">
            <div className="space-y-1">
              <div className="text-2xs uppercase tracking-wider text-mist-400">Uso GPU (%)</div>
              <MetricSparkline values={gpuUsageHistory} max={100} color="#10b981" />
            </div>
            <div className="space-y-1">
              <div className="text-2xs uppercase tracking-wider text-mist-400">Uso VRAM (%)</div>
              <MetricSparkline values={gpuVramHistory} max={100} color="#22d3ee" />
            </div>
            <div className="space-y-1">
              <div className="text-2xs uppercase tracking-wider text-mist-400">Temperatura GPU (°C)</div>
              <MetricSparkline values={gpuTempHistory} max={105} color="#f59e0b" />
            </div>
          </div>
        )}
      </div>

      {/* Disks + Processes + Software */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <div className="poma-panel p-5 space-y-3">
          <div className="flex items-center gap-2 text-sm font-semibold text-mist-100">
            <HardDrive className="h-4 w-4 text-emerald-400" />
            Almacenamiento
          </div>
          <div className="space-y-2.5 max-h-60 overflow-y-auto pr-1">
            {snap?.disks.map((d) => (
              <div key={`${d.name}-${d.mount_point}`} className="space-y-1">
                <div className="flex items-center justify-between text-xs">
                  <span className="font-medium text-mist-200 truncate">
                    {d.mount_point}{" "}
                    <span className="text-mist-500 font-normal">({d.file_system || "FS"})</span>
                  </span>
                  <span className="text-mist-400 shrink-0">
                    {formatBytes(d.available_bytes)} libres / {formatBytes(d.total_bytes)}
                  </span>
                </div>
                <div className="h-1.5 w-full rounded-full bg-obsidian-950 overflow-hidden">
                  <div
                    className={`h-full rounded-full ${
                      d.usage_percent >= 90 ? "bg-red-400" : d.usage_percent >= 80 ? "bg-amber-400" : "bg-emerald-500"
                    }`}
                    style={{ width: `${Math.min(100, d.usage_percent)}%` }}
                  />
                </div>
              </div>
            ))}
          </div>
        </div>

        <div className="poma-panel p-5 space-y-3">
          <div className="text-sm font-semibold text-mist-100">
            Procesos principales por memoria ({snap?.process_count ?? 0})
          </div>
          <div className="max-h-60 overflow-y-auto">
            <table className="w-full text-left text-xs">
              <thead className="text-2xs uppercase text-mist-500 border-b border-emerald-500/10">
                <tr>
                  <th className="py-1.5">PID</th>
                  <th className="py-1.5">Proceso</th>
                  <th className="py-1.5 text-right">CPU</th>
                  <th className="py-1.5 text-right">RAM</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-emerald-500/5">
                {snap?.top_processes.map((p) => (
                  <tr key={p.pid} className="hover:bg-obsidian-850/60">
                    <td className="py-1.5 font-mono text-mist-500">{p.pid}</td>
                    <td className="py-1.5 text-mist-200 truncate max-w-[160px]">{p.name}</td>
                    <td className="py-1.5 text-right text-mist-300">{p.cpu_percent.toFixed(1)}%</td>
                    <td className="py-1.5 text-right text-emerald-300">{formatBytes(p.memory_bytes)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </div>
  );
}
