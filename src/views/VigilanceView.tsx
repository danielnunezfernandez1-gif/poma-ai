import {
  AlertTriangle,
  Cpu,
  Eye,
  Flame,
  Info,
  RefreshCw,
  ShieldAlert,
  Trash2,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { MetricSparkline } from "../components/MetricSparkline";
import { formatDateTime, formatShortError } from "../lib/format";
import { api } from "../lib/tauri";
import type { ProcessEntry, VigilanceReport } from "../lib/types";
import { useApp } from "../store/appStore";

function parseProcs(raw: string): ProcessEntry[] {
  try {
    return JSON.parse(raw) as ProcessEntry[];
  } catch {
    return [];
  }
}

export function VigilanceView() {
  const { nativeReady, pushToast, systemAlerts } = useApp();
  const [report, setReport] = useState<VigilanceReport | null>(null);
  const [loading, setLoading] = useState(false);

  const load = useCallback(async () => {
    if (!nativeReady) return;
    setLoading(true);
    try {
      const data = await api.getVigilanceReport();
      setReport(data);
    } catch (err) {
      pushToast("error", formatShortError(err));
    } finally {
      setLoading(false);
    }
  }, [nativeReady, pushToast]);

  useEffect(() => {
    void load();
    const id = window.setInterval(() => void load(), 15000);
    return () => window.clearInterval(id);
  }, [load]);

  const handleClear = async () => {
    try {
      await api.clearVigilanceHistory();
      pushToast("info", "Historial de muestras y picos de Poma Vigilance limpiado.");
      await load();
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const cpuSeries = report?.recent_samples.map((s) => s.cpu_pct) ?? [];
  const cpuTempSeries =
    report?.recent_samples.map((s) => s.cpu_temp).filter((v): v is number => v !== null) ?? [];
  const ramSeries = report?.recent_samples.map((s) => s.ram_pct) ?? [];
  const gpuTempSeries =
    report?.recent_samples.map((s) => s.gpu_temp).filter((v): v is number => v !== null) ?? [];

  return (
    <div className="mx-auto max-w-6xl space-y-5 pb-8">
      {/* Header */}
      <div className="poma-panel p-5 flex flex-wrap items-start justify-between gap-4">
        <div className="space-y-1">
          <div className="flex items-center gap-2">
            <Eye className="h-4 w-4 text-emerald-400" />
            <h2 className="text-base font-semibold text-mist-100">
              Poma Vigilance · Diagnóstico y patrones en segundo plano
            </h2>
          </div>
          <p className="text-xs text-mist-300 max-w-2xl">
            {report?.summary ?? "Analizando muestras históricas y correlaciones de procesos durante picos..."}
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            disabled={loading || !nativeReady}
            onClick={() => void load()}
            className="poma-btn-secondary !py-1.5 !text-xs"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
            Actualizar
          </button>
          <button
            type="button"
            disabled={!nativeReady || (report?.sample_count ?? 0) === 0}
            onClick={() => void handleClear()}
            className="poma-btn-danger !py-1.5 !text-xs"
          >
            <Trash2 className="h-3.5 w-3.5" />
            Limpiar historial
          </button>
        </div>
      </div>

      {/* Live alerts banner */}
      {systemAlerts.length > 0 && (
        <div className="rounded-xl border border-red-500/40 bg-red-950/30 p-4 space-y-1.5">
          <div className="flex items-center gap-2 text-xs font-semibold text-red-200">
            <ShieldAlert className="h-4 w-4 text-red-400 animate-pulse" />
            Alertas activas en este momento ({systemAlerts.length})
          </div>
          <ul className="pl-5 list-disc space-y-0.5 text-xs text-red-100/90">
            {systemAlerts.map((a, i) => (
              <li key={i}>
                <strong>{a.title}:</strong> {a.message}
              </li>
            ))}
          </ul>
        </div>
      )}

      {/* Detected Patterns & Diagnosis */}
      <section className="space-y-3">
        <h3 className="text-sm font-semibold text-mist-100">
          Patrones detectados y diagnóstico ({report?.patterns.length ?? 0})
        </h3>
        {!report || report.patterns.length === 0 ? (
          <div className="poma-panel p-6 text-xs text-mist-400 flex items-start gap-3">
            <Info className="h-4 w-4 text-emerald-400 shrink-0 mt-0.5" />
            <div>
              No se han detectado patrones anómalos recurrentes todavía. Poma Vigilance guarda muestras compactas y solo inspecciona procesos cuando aparece un pico para mantener el consumo de CPU prácticamente en cero.
            </div>
          </div>
        ) : (
          <div className="grid gap-3 md:grid-cols-2">
            {report.patterns.map((p) => {
              const cls =
                p.severity === "critical"
                  ? "border-red-500/40 bg-red-950/20"
                  : p.severity === "warning"
                    ? "border-amber-500/35 bg-amber-950/15"
                    : "border-emerald-500/20 bg-forest-900/25";
              const icon =
                p.severity === "critical" ? (
                  <AlertTriangle className="h-4 w-4 text-red-400 shrink-0" />
                ) : p.severity === "warning" ? (
                  <Flame className="h-4 w-4 text-amber-400 shrink-0" />
                ) : (
                  <Info className="h-4 w-4 text-emerald-400 shrink-0" />
                );
              return (
                <div key={p.id} className={`poma-panel p-4 space-y-2 ${cls}`}>
                  <div className="flex items-start gap-2">
                    {icon}
                    <div>
                      <div className="text-xs font-semibold text-mist-100">{p.title}</div>
                      <div className="text-2xs text-mist-400">{p.evidence}</div>
                    </div>
                  </div>
                  <p className="text-xs text-mist-200 leading-relaxed">{p.diagnosis}</p>
                  <div className="rounded-lg bg-obsidian-950/70 border border-emerald-500/10 px-3 py-2 text-2xs text-emerald-200/90">
                    <strong>Recomendación:</strong> {p.recommendation}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </section>

      {/* Historical sparklines */}
      <section className="grid gap-3 md:grid-cols-2 lg:grid-cols-4">
        <div className="poma-panel p-4 space-y-1.5">
          <div className="text-2xs uppercase tracking-wider text-mist-400">CPU % (histórico)</div>
          <MetricSparkline values={cpuSeries} max={100} />
        </div>
        <div className="poma-panel p-4 space-y-1.5">
          <div className="text-2xs uppercase tracking-wider text-mist-400">CPU °C (histórico)</div>
          {cpuTempSeries.length > 0 ? (
            <MetricSparkline values={cpuTempSeries} max={110} color="#f59e0b" />
          ) : (
            <div className="h-[56px] flex items-center text-2xs text-mist-500">Sin lecturas térmicas</div>
          )}
        </div>
        <div className="poma-panel p-4 space-y-1.5">
          <div className="text-2xs uppercase tracking-wider text-mist-400">RAM % (tendencia)</div>
          <MetricSparkline values={ramSeries} max={100} color="#34d399" />
        </div>
        <div className="poma-panel p-4 space-y-1.5">
          <div className="text-2xs uppercase tracking-wider text-mist-400">GPU °C (histórico)</div>
          {gpuTempSeries.length > 0 ? (
            <MetricSparkline values={gpuTempSeries} max={105} color="#fb923c" />
          ) : (
            <div className="h-[56px] flex items-center text-2xs text-mist-500">Sin datos GPU</div>
          )}
        </div>
      </section>

      {/* Recent spikes */}
      <section className="space-y-3">
        <h3 className="text-sm font-semibold text-mist-100">
          Registro de picos recientes ({report?.spike_count ?? 0})
        </h3>
        <div className="poma-panel overflow-hidden">
          <div className="overflow-x-auto max-h-[380px] overflow-y-auto">
            <table className="w-full text-left text-xs">
              <thead className="sticky top-0 bg-obsidian-850 text-mist-400 border-b border-emerald-500/10">
                <tr>
                  <th className="py-2.5 px-4 font-medium">Fecha</th>
                  <th className="py-2.5 px-3 font-medium">Componente</th>
                  <th className="py-2.5 px-3 font-medium">Pico / Base</th>
                  <th className="py-2.5 px-4 font-medium">Procesos sospechosos</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-emerald-500/5">
                {!report || report.recent_spikes.length === 0 ? (
                  <tr>
                    <td colSpan={4} className="py-8 text-center text-mist-500">
                      Aún no se han registrado picos.
                    </td>
                  </tr>
                ) : (
                  report.recent_spikes.map((sp) => {
                    const procs = parseProcs(sp.top_processes_json);
                    const unit = sp.metric === "temperature" ? "°C" : "%";
                    return (
                      <tr key={sp.id} className="hover:bg-obsidian-800/40">
                        <td className="py-2 px-4 font-mono text-2xs text-mist-400 whitespace-nowrap">
                          {formatDateTime(sp.timestamp)}
                        </td>
                        <td className="py-2 px-3 uppercase text-2xs font-medium text-mist-200 whitespace-nowrap">
                          <span className="inline-flex items-center gap-1">
                            <Cpu className="h-3 w-3 text-emerald-400" />
                            {sp.component} · {sp.metric}
                          </span>
                        </td>
                        <td className="py-2 px-3 font-mono text-2xs whitespace-nowrap">
                          <span className={sp.severity === "critical" ? "text-red-300 font-semibold" : "text-amber-300 font-semibold"}>
                            {sp.peak_value.toFixed(1)}{unit}
                          </span>
                          <span className="text-mist-500"> / {sp.baseline_value.toFixed(1)}{unit}</span>
                        </td>
                        <td className="py-2 px-4 text-2xs text-mist-300">
                          {procs.length > 0
                            ? procs.slice(0, 3).map((p) => `${p.name} (${p.cpu_percent.toFixed(0)}%)`).join(", ")
                            : sp.summary}
                        </td>
                      </tr>
                    );
                  })
                )}
              </tbody>
            </table>
          </div>
        </div>
      </section>
    </div>
  );
}
