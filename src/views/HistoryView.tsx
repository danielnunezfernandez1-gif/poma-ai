import { Activity, Gauge, RefreshCw, RotateCcw, ShieldCheck } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { formatBytes, formatDateTime, formatShortError } from "../lib/format";
import { api } from "../lib/tauri";
import type { AuditLogEntry, BackupRecord, ChatActivityEvent, ChatExecutionTrace } from "../lib/types";
import { useApp } from "../store/appStore";

function parseTrace(raw: string | null): ChatExecutionTrace | null {
  if (!raw) return null;
  try {
    return JSON.parse(raw) as ChatExecutionTrace;
  } catch {
    return null;
  }
}

export function HistoryView() {
  const { nativeReady, pushToast, refreshOverview } = useApp();
  const [logs, setLogs] = useState<AuditLogEntry[]>([]);
  const [activity, setActivity] = useState<ChatActivityEvent[]>([]);
  const [activityFilter, setActivityFilter] = useState<string>("all");
  const [telemetry, setTelemetry] = useState<AuditLogEntry[]>([]);
  const [backups, setBackups] = useState<BackupRecord[]>([]);
  const [tab, setTab] = useState<"audit" | "activity" | "diagnostics" | "backups">("activity");

  const load = useCallback(async () => {
    if (!nativeReady) return;
    try {
      const [a, act, t, b] = await Promise.all([
        api.listAuditLogs(150),
        api.listRecentChatActivity(200),
        api.listTelemetryLogs(100),
        api.listBackups(100),
      ]);
      setLogs(a.filter((entry) => entry.tool !== "chat.telemetry"));
      setActivity(act);
      setTelemetry(t);
      setBackups(b);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  }, [nativeReady, pushToast]);

  useEffect(() => {
    void load();
  }, [load]);

  const handleRestore = async (id: string) => {
    try {
      const rec = await api.restoreBackup(id);
      pushToast("success", `Copia restaurada en ${rec.original_path}`);
      await load();
      void refreshOverview();
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const filteredActivity =
    activityFilter === "all" ? activity : activity.filter((a) => a.kind === activityFilter);

  return (
    <div className="space-y-4 max-w-[1400px] mx-auto">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-1 rounded-lg border border-emerald-500/15 bg-obsidian-900 p-1">
          <button
            type="button"
            onClick={() => setTab("activity")}
            className={`rounded-md px-3 py-1.5 text-xs font-medium transition-colors inline-flex items-center gap-1.5 ${
              tab === "activity" ? "bg-forest-800 text-emerald-200" : "text-mist-400 hover:text-mist-100"
            }`}
          >
            <Activity className="h-3.5 w-3.5" />
            Actividad e investigaciones ({activity.length})
          </button>
          <button
            type="button"
            onClick={() => setTab("audit")}
            className={`rounded-md px-3 py-1.5 text-xs font-medium transition-colors ${
              tab === "audit" ? "bg-forest-800 text-emerald-200" : "text-mist-400 hover:text-mist-100"
            }`}
          >
            Registro de auditoría ({logs.length})
          </button>
          <button
            type="button"
            onClick={() => setTab("diagnostics")}
            className={`rounded-md px-3 py-1.5 text-xs font-medium transition-colors ${
              tab === "diagnostics" ? "bg-forest-800 text-emerald-200" : "text-mist-400 hover:text-mist-100"
            }`}
          >
            Diagnósticos de rendimiento ({telemetry.length})
          </button>
          <button
            type="button"
            onClick={() => setTab("backups")}
            className={`rounded-md px-3 py-1.5 text-xs font-medium transition-colors ${
              tab === "backups" ? "bg-forest-800 text-emerald-200" : "text-mist-400 hover:text-mist-100"
            }`}
          >
            Copias de seguridad ({backups.length})
          </button>
        </div>

        <button
          type="button"
          disabled={!nativeReady}
          onClick={() => void load()}
          className="poma-btn-secondary !py-1.5 !text-xs"
        >
          <RefreshCw className="h-3.5 w-3.5" />
          Actualizar
        </button>
      </div>

      {tab === "activity" ? (
        <div className="poma-panel p-4 space-y-3">
          <div className="flex flex-wrap gap-1.5 text-2xs">
            {[
              ["all", "Todas"],
              ["web_search", "Búsquedas web"],
              ["web_fetch", "Páginas leídas"],
              ["browser_action", "Navegador"],
              ["extension", "Extensiones"],
              ["tool", "Archivos / Herramientas"],
              ["guardian", "Guardian"],
            ].map(([key, label]) => (
              <button
                key={key}
                type="button"
                onClick={() => setActivityFilter(key)}
                className={`rounded-full px-2.5 py-1 border ${
                  activityFilter === key
                    ? "bg-emerald-500/20 text-emerald-300 border-emerald-500/40"
                    : "bg-obsidian-950 text-mist-400 border-emerald-500/10 hover:text-mist-200"
                }`}
              >
                {label}
              </button>
            ))}
          </div>
          {filteredActivity.length === 0 ? (
            <div className="py-10 text-center text-xs text-mist-500">
              Sin actividad de procesos, búsquedas o páginas registrada en esta categoría.
            </div>
          ) : (
            <div className="overflow-x-auto max-h-[560px] overflow-y-auto">
              <table className="w-full text-left text-xs">
                <thead className="sticky top-0 bg-obsidian-850 text-mist-400 border-b border-emerald-500/10">
                  <tr>
                    <th className="py-2 px-3 font-medium">Fecha</th>
                    <th className="py-2 px-3 font-medium">Tipo</th>
                    <th className="py-2 px-3 font-medium">Estado</th>
                    <th className="py-2 px-3 font-medium">Detalle / URL / Objetivo</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-emerald-500/5">
                  {filteredActivity.map((ev) => (
                    <tr key={ev.id} className="hover:bg-obsidian-800/40">
                      <td className="py-2 px-3 font-mono text-2xs text-mist-400 whitespace-nowrap">
                        {formatDateTime(ev.created_at)}
                      </td>
                      <td className="py-2 px-3 text-2xs text-emerald-300 whitespace-nowrap">
                        {ev.kind}
                      </td>
                      <td className="py-2 px-3 text-2xs uppercase text-mist-300 whitespace-nowrap">
                        {ev.status}
                      </td>
                      <td className="py-2 px-3">
                        <div className="text-mist-100 font-medium">{ev.title}</div>
                        {ev.target && (
                          <div className="font-mono text-[10px] text-emerald-300/80 break-all">
                            {ev.target}
                          </div>
                        )}
                        {ev.detail && (
                          <div className="text-2xs text-mist-400 line-clamp-2">{ev.detail}</div>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      ) : tab === "audit" ? (
        <div className="poma-panel overflow-hidden">
          <div className="overflow-x-auto max-h-[600px] overflow-y-auto">
            <table className="w-full text-left text-xs">
              <thead className="sticky top-0 bg-obsidian-850 text-mist-400 border-b border-emerald-500/10">
                <tr>
                  <th className="py-2.5 px-4 font-medium">Fecha</th>
                  <th className="py-2.5 px-3 font-medium">Herramienta</th>
                  <th className="py-2.5 px-3 font-medium">Estado</th>
                  <th className="py-2.5 px-3 font-medium">Riesgo</th>
                  <th className="py-2.5 px-4 font-medium">Resumen</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-emerald-500/5">
                {logs.length === 0 ? (
                  <tr>
                    <td colSpan={5} className="py-10 text-center text-mist-500">
                      Sin eventos registrados todavía.
                    </td>
                  </tr>
                ) : (
                  logs.map((entry) => (
                    <tr key={entry.id} className="hover:bg-obsidian-800/40">
                      <td className="py-2.5 px-4 font-mono text-2xs text-mist-400 whitespace-nowrap">
                        {formatDateTime(entry.timestamp)}
                      </td>
                      <td className="py-2.5 px-3 font-mono text-2xs text-mist-200 whitespace-nowrap">
                        {entry.tool} · {entry.action}
                      </td>
                      <td className="py-2.5 px-3">
                        <span
                          className={`poma-badge text-[10px] ${
                            entry.status === "executed" || entry.status === "approved"
                              ? "bg-emerald-500/15 text-emerald-300"
                              : entry.status === "denied"
                              ? "bg-red-500/15 text-red-300"
                              : "bg-amber-500/15 text-amber-300"
                          }`}
                        >
                          {entry.status}
                        </span>
                      </td>
                      <td className="py-2.5 px-3 text-2xs text-mist-400 uppercase">
                        {entry.risk_level}
                      </td>
                      <td className="py-2.5 px-4 text-mist-200">{entry.summary}</td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </div>
      ) : tab === "diagnostics" ? (
        <div className="poma-panel p-4 space-y-3">
          {telemetry.length === 0 ? (
            <div className="py-10 text-center space-y-2 text-xs text-mist-500">
              <Gauge className="h-7 w-7 mx-auto text-emerald-500/60" />
              <p>Aún no hay mediciones de rendimiento registradas.</p>
              <p className="text-2xs">
                Aquí se registran internamente la duración de cada etapa, llamadas al modelo, lotes y reintentos sin recargar el chat.
              </p>
            </div>
          ) : (
            <div className="space-y-2.5 max-h-[600px] overflow-y-auto">
              {telemetry.map((entry) => {
                const tr = parseTrace(entry.detail_json);
                return (
                  <div
                    key={entry.id}
                    className="rounded-lg border border-emerald-500/10 bg-obsidian-950 p-3.5 space-y-2"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex flex-wrap items-center gap-2 text-xs">
                        <span className="font-semibold text-mist-100">
                          {tr?.model_id || "modelo"}
                        </span>
                        <span className="font-mono text-2xs text-mist-500">
                          {formatDateTime(entry.timestamp)}
                        </span>
                        {tr?.batched && (
                          <span className="poma-badge bg-emerald-500/15 text-emerald-300 text-[10px]">
                            Lote agrupado
                          </span>
                        )}
                        {tr?.scope_grant_reused && (
                          <span className="poma-badge bg-forest-800 text-emerald-200 text-[10px]">
                            Permiso de carpeta reutilizado
                          </span>
                        )}
                        {tr?.think_suppressed && (
                          <span className="poma-badge bg-obsidian-800 text-mist-300 text-[10px]">
                            think: off
                          </span>
                        )}
                        {tr?.short_circuited_final_llm && (
                          <span className="poma-badge bg-emerald-500/10 text-emerald-300 text-[10px]">
                            Sin ronda final redundante
                          </span>
                        )}
                      </div>
                      <span className="font-mono text-xs font-semibold text-emerald-300">
                        {tr ? `${tr.total_ms} ms total` : entry.summary}
                      </span>
                    </div>

                    {tr && (
                      <div className="grid gap-2 sm:grid-cols-4 lg:grid-cols-6 text-2xs">
                        <div className="rounded bg-obsidian-900 px-2.5 py-1.5 border border-emerald-500/5">
                          <div className="text-mist-500">LLM llamada</div>
                          <div className="font-mono text-mist-200">{tr.model_tool_call_ms} ms</div>
                        </div>
                        <div className="rounded bg-obsidian-900 px-2.5 py-1.5 border border-emerald-500/5">
                          <div className="text-mist-500">Autorización</div>
                          <div className="font-mono text-mist-200">{tr.authorization_ms} ms</div>
                        </div>
                        <div className="rounded bg-obsidian-900 px-2.5 py-1.5 border border-emerald-500/5">
                          <div className="text-mist-500">Ejecución disco</div>
                          <div className="font-mono text-mist-200">{tr.execution_ms} ms</div>
                        </div>
                        <div className="rounded bg-obsidian-900 px-2.5 py-1.5 border border-emerald-500/5">
                          <div className="text-mist-500">Retorno / final</div>
                          <div className="font-mono text-mist-200">
                            {tr.tool_return_ms} / {tr.model_followup_ms} ms
                          </div>
                        </div>
                        <div className="rounded bg-obsidian-900 px-2.5 py-1.5 border border-emerald-500/5">
                          <div className="text-mist-500">Llamadas / Reintentos</div>
                          <div className="font-mono text-mist-200">
                            {tr.llm_calls} / {tr.retries}
                          </div>
                        </div>
                        <div className="rounded bg-obsidian-900 px-2.5 py-1.5 border border-emerald-500/5">
                          <div className="text-mist-500">Archivos / Prompt</div>
                          <div className="font-mono text-mist-200">
                            {tr.files_processed} · {tr.system_prompt_chars} ch
                          </div>
                        </div>
                      </div>
                    )}

                    {tr && tr.tools_used.length > 0 && (
                      <div className="text-2xs text-mist-400">
                        Herramientas: <span className="font-mono text-mist-200">{tr.tools_used.join(", ")}</span>
                        {tr.thinking_chars > 0 && (
                          <span className="ml-3 text-amber-300">
                            · thinking oculto: {tr.thinking_chars} ch
                          </span>
                        )}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>
      ) : (
        <div className="poma-panel p-4 space-y-3">
          {backups.length === 0 ? (
            <div className="py-10 text-center space-y-2 text-xs text-mist-500">
              <ShieldCheck className="h-7 w-7 mx-auto text-emerald-500/60" />
              <p>Aún no se han generado copias de seguridad.</p>
              <p className="text-2xs">Se crean automáticamente antes de editar o eliminar archivos.</p>
            </div>
          ) : (
            backups.map((b) => (
              <div
                key={b.id}
                className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 rounded-lg bg-obsidian-950 p-3.5 border border-emerald-500/10"
              >
                <div className="min-w-0 space-y-1">
                  <div className="font-mono text-xs text-mist-100 truncate">{b.original_path}</div>
                  <div className="text-2xs text-mist-400 flex flex-wrap gap-3">
                    <span>{formatDateTime(b.created_at)}</span>
                    <span>{formatBytes(b.size_bytes)}</span>
                    <span className="font-mono">SHA-256: {b.sha256.slice(0, 12)}…</span>
                    {b.restored_at && <span className="text-emerald-300">Restaurada</span>}
                  </div>
                </div>
                <button
                  type="button"
                  onClick={() => void handleRestore(b.id)}
                  className="poma-btn-secondary !py-1.5 !text-xs shrink-0"
                >
                  <RotateCcw className="h-3.5 w-3.5" />
                  Restaurar
                </button>
              </div>
            ))
          )}
        </div>
      )}
    </div>
  );
}
