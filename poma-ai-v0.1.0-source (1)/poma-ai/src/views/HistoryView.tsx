import { RefreshCw, RotateCcw, ShieldCheck } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { formatBytes, formatDateTime, formatShortError } from "../lib/format";
import { api } from "../lib/tauri";
import type { AuditLogEntry, BackupRecord } from "../lib/types";
import { useApp } from "../store/appStore";

export function HistoryView() {
  const { nativeReady, pushToast, refreshOverview } = useApp();
  const [logs, setLogs] = useState<AuditLogEntry[]>([]);
  const [backups, setBackups] = useState<BackupRecord[]>([]);
  const [tab, setTab] = useState<"audit" | "backups">("audit");

  const load = useCallback(async () => {
    if (!nativeReady) return;
    try {
      const [a, b] = await Promise.all([api.listAuditLogs(150), api.listBackups(100)]);
      setLogs(a);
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

  return (
    <div className="space-y-4 max-w-[1400px] mx-auto">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-1 rounded-lg border border-emerald-500/15 bg-obsidian-900 p-1">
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

      {tab === "audit" ? (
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
