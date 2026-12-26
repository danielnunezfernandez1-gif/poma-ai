import { Cpu, HardDrive, MemoryStick, Pause, Play, RefreshCw, Tv2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { MetricSparkline, UsageBar } from "../components/MetricSparkline";
import { formatBytes, formatUptime } from "../lib/format";
import { api } from "../lib/tauri";
import type { SystemSnapshot } from "../lib/types";
import { useApp } from "../store/appStore";

export function SystemView() {
  const { nativeReady, monitoringIntervalMs, setMonitoringIntervalMs } = useApp();
  const [snapshot, setSnapshot] = useState<SystemSnapshot | null>(null);
  const [cpuHistory, setCpuHistory] = useState<number[]>([]);
  const [ramHistory, setRamHistory] = useState<number[]>([]);
  const [paused, setPaused] = useState(false);

  const poll = useCallback(
    async (withSoftware = false) => {
      if (!nativeReady) return;
      try {
        const snap = await api.getSystemSnapshot(true, withSoftware);
        setSnapshot((prev) =>
          withSoftware || !prev
            ? snap
            : { ...snap, software: prev.software }
        );
        setCpuHistory((h) => [...h.slice(-29), snap.cpu.usage_percent]);
        setRamHistory((h) => [...h.slice(-29), snap.memory.usage_percent]);
      } catch {
        // ignore transient read error
      }
    },
    [nativeReady]
  );

  useEffect(() => {
    void poll(true);
  }, [poll]);

  useEffect(() => {
    if (!nativeReady || paused) return;
    const id = window.setInterval(() => {
      if (!document.hidden) {
        void poll(false);
      }
    }, monitoringIntervalMs);
    return () => window.clearInterval(id);
  }, [nativeReady, paused, monitoringIntervalMs, poll]);

  if (!nativeReady) {
    return (
      <div className="poma-panel p-8 text-center max-w-xl mx-auto mt-10 space-y-2">
        <h2 className="text-base font-semibold text-mist-100">Monitorización nativa no disponible</h2>
        <p className="text-xs text-mist-400">
          Ejecuta la aplicación de escritorio Poma AI para recopilar métricas reales de CPU, RAM,
          almacenamiento, procesos y GPU.
        </p>
      </div>
    );
  }

  return (
    <div className="space-y-5 max-w-[1400px] mx-auto">
      {/* Controls */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="text-xs text-mist-400">
          {snapshot ? (
            <>
              {snapshot.software.os_name} {snapshot.software.os_version} · Equipo{" "}
              <span className="text-mist-200">{snapshot.software.host_name}</span> · Activo{" "}
              {formatUptime(snapshot.software.uptime_seconds)}
            </>
          ) : (
            "Cargando telemetría..."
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
            onClick={() => void poll(true)}
            className="poma-btn-secondary !py-1.5 !text-xs"
          >
            <RefreshCw className="h-3.5 w-3.5" />
            Actualizar
          </button>
        </div>
      </div>

      {/* CPU & RAM sparklines */}
      <div className="grid gap-4 lg:grid-cols-2">
        <div className="poma-panel p-5 space-y-3">
          <div className="flex items-start justify-between">
            <div>
              <div className="flex items-center gap-2 text-xs text-mist-400">
                <Cpu className="h-4 w-4 text-emerald-400" />
                CPU
              </div>
              <div className="text-2xl font-semibold text-mist-100 mt-1">
                {snapshot ? `${snapshot.cpu.usage_percent.toFixed(1)}%` : "—"}
              </div>
              <div className="text-2xs text-mist-400 truncate max-w-md">
                {snapshot?.cpu.brand}
              </div>
            </div>
            <div className="text-right text-2xs text-mist-400 space-y-1">
              <div>{snapshot?.cpu.core_count ?? "—"} hilos</div>
              <div>
                {snapshot?.cpu.frequency_mhz != null
                  ? `${snapshot.cpu.frequency_mhz} MHz`
                  : "Frecuencia N/D"}
              </div>
              <div>
                {snapshot?.cpu.temperature_c != null
                  ? `${snapshot.cpu.temperature_c.toFixed(0)} °C`
                  : "Sensor térmico N/D"}
              </div>
            </div>
          </div>
          <MetricSparkline values={cpuHistory} max={100} color="#10b981" />
        </div>

        <div className="poma-panel p-5 space-y-3">
          <div className="flex items-start justify-between">
            <div>
              <div className="flex items-center gap-2 text-xs text-mist-400">
                <MemoryStick className="h-4 w-4 text-emerald-400" />
                Memoria RAM
              </div>
              <div className="text-2xl font-semibold text-mist-100 mt-1">
                {snapshot ? `${snapshot.memory.usage_percent.toFixed(1)}%` : "—"}
              </div>
              <div className="text-2xs text-mist-400">
                {snapshot
                  ? `${formatBytes(snapshot.memory.used_bytes)} usadas · ${formatBytes(snapshot.memory.available_bytes)} disponibles`
                  : "—"}
              </div>
            </div>
            <div className="text-right text-2xs text-mist-400 space-y-1">
              <div>Total: {formatBytes(snapshot?.memory.total_bytes)}</div>
              <div>
                Swap: {formatBytes(snapshot?.memory.swap_used_bytes)} /{" "}
                {formatBytes(snapshot?.memory.swap_total_bytes)}
              </div>
            </div>
          </div>
          <MetricSparkline values={ramHistory} max={100} color="#34d399" />
        </div>
      </div>

      {/* GPUs & Disks */}
      <div className="grid gap-4 lg:grid-cols-2">
        <div className="poma-panel p-5 space-y-3">
          <div className="flex items-center gap-2 text-sm font-semibold text-mist-100">
            <Tv2 className="h-4 w-4 text-emerald-400" />
            GPU
          </div>
          {snapshot && snapshot.gpus.length > 0 ? (
            <div className="space-y-3">
              {snapshot.gpus.map((g, idx) => (
                <div key={idx} className="rounded-lg bg-obsidian-950 p-3.5 border border-emerald-500/10 space-y-2">
                  <div className="flex items-center justify-between">
                    <span className="text-xs font-semibold text-mist-100">{g.name}</span>
                    <span className="text-[10px] text-mist-400">{g.source}</span>
                  </div>
                  <div className="grid grid-cols-2 sm:grid-cols-4 gap-2 text-2xs text-mist-300">
                    <div>Uso: {g.usage_percent != null ? `${g.usage_percent.toFixed(0)}%` : "N/D"}</div>
                    <div>
                      VRAM:{" "}
                      {g.vram_used_bytes != null && g.vram_total_bytes != null
                        ? `${formatBytes(g.vram_used_bytes)} / ${formatBytes(g.vram_total_bytes)}`
                        : "N/D"}
                    </div>
                    <div>Temp: {g.temperature_c != null ? `${g.temperature_c.toFixed(0)} °C` : "N/D"}</div>
                    <div>Potencia: {g.power_watts != null ? `${g.power_watts.toFixed(0)} W` : "N/D"}</div>
                  </div>
                  {g.driver_version && (
                    <div className="text-[10px] text-mist-500">Controlador: {g.driver_version}</div>
                  )}
                </div>
              ))}
            </div>
          ) : (
            <p className="text-xs text-mist-400 leading-relaxed">
              No se detectó telemetría NVIDIA (`nvidia-smi` no disponible en este equipo). Poma AI no
              inventa métricas de GPU cuando el controlador no las expone.
            </p>
          )}
        </div>

        <div className="poma-panel p-5 space-y-3">
          <div className="flex items-center gap-2 text-sm font-semibold text-mist-100">
            <HardDrive className="h-4 w-4 text-emerald-400" />
            Almacenamiento
          </div>
          <div className="space-y-3 max-h-56 overflow-y-auto pr-1">
            {snapshot?.disks.map((d) => (
              <div key={d.mount_point} className="space-y-1.5">
                <div className="flex items-center justify-between text-xs">
                  <span className="font-mono text-mist-200">
                    {d.mount_point}{" "}
                    <span className="text-mist-500 text-2xs">({d.file_system})</span>
                  </span>
                  <span className="text-mist-300">
                    {formatBytes(d.available_bytes)} libres / {formatBytes(d.total_bytes)}
                  </span>
                </div>
                <UsageBar percent={d.usage_percent} />
              </div>
            ))}
          </div>
        </div>
      </div>

      {/* Top Processes & Software */}
      <div className="grid gap-4 lg:grid-cols-[1.4fr_1fr]">
        <div className="poma-panel p-5 space-y-3">
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-semibold text-mist-100">
              Procesos principales por memoria ({snapshot?.process_count ?? 0})
            </h3>
          </div>
          <div className="overflow-x-auto max-h-72 overflow-y-auto">
            <table className="w-full text-left text-xs">
              <thead className="sticky top-0 bg-obsidian-900 text-mist-400 border-b border-emerald-500/10">
                <tr>
                  <th className="py-2 pr-3 font-medium">PID</th>
                  <th className="py-2 pr-3 font-medium">Proceso</th>
                  <th className="py-2 pr-3 font-medium text-right">CPU</th>
                  <th className="py-2 font-medium text-right">RAM</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-emerald-500/5">
                {snapshot?.top_processes.map((p) => (
                  <tr key={p.pid} className="hover:bg-obsidian-800/50">
                    <td className="py-1.5 pr-3 font-mono text-mist-500">{p.pid}</td>
                    <td className="py-1.5 pr-3 text-mist-200 truncate max-w-[240px]">{p.name}</td>
                    <td className="py-1.5 pr-3 text-right font-mono text-mist-300">
                      {p.cpu_percent.toFixed(1)}%
                    </td>
                    <td className="py-1.5 text-right font-mono text-emerald-300">
                      {formatBytes(p.memory_bytes)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>

        <div className="poma-panel p-5 space-y-4">
          <div>
            <h3 className="text-sm font-semibold text-mist-100">Inicio y software</h3>
            <p className="text-2xs text-mist-400 mt-0.5">{snapshot?.software.note}</p>
          </div>
          <div className="space-y-2">
            <div className="text-xs font-medium text-mist-300">
              Aplicaciones de inicio ({snapshot?.software.startup_items.length ?? 0})
            </div>
            <div className="max-h-24 overflow-y-auto flex flex-wrap gap-1.5">
              {snapshot?.software.startup_items.length ? (
                snapshot.software.startup_items.map((item) => (
                  <span key={item} className="poma-badge bg-obsidian-950 text-mist-300 border border-emerald-500/10 text-[10px]">
                    {item}
                  </span>
                ))
              ) : (
                <span className="text-2xs text-mist-500">Sin elementos detectados.</span>
              )}
            </div>
          </div>
          <div className="space-y-2">
            <div className="text-xs font-medium text-mist-300">
              Aplicaciones instaladas (muestra: {snapshot?.software.installed_apps_count ?? 0})
            </div>
            <div className="max-h-28 overflow-y-auto flex flex-wrap gap-1.5">
              {snapshot?.software.installed_apps_sample.slice(0, 24).map((app) => (
                <span key={app} className="rounded bg-obsidian-950 px-2 py-0.5 text-[10px] text-mist-400 border border-emerald-500/10">
                  {app}
                </span>
              ))}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
