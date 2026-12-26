import {
  CheckCircle2,
  Play,
  Plus,
  Power,
  ShieldCheck,
  Trash2,
  Workflow,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { formatShortError } from "../lib/format";
import { api } from "../lib/tauri";
import type { AutomationCapabilityInfo, AutomationStep } from "../lib/types";
import { useApp } from "../store/appStore";

export function AutomationsView() {
  const { nativeReady, pushToast } = useApp();
  const [info, setInfo] = useState<AutomationCapabilityInfo | null>(null);
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [triggerSpec, setTriggerSpec] = useState("manual");
  const [action, setAction] = useState<AutomationStep["action"]>("optimizer_scan");
  const [param, setParam] = useState("");
  const [creating, setCreating] = useState(false);
  const [runningId, setRunningId] = useState<string | null>(null);

  const load = useCallback(async () => {
    if (!nativeReady) return;
    try {
      const data = await api.getAutomationsOverview();
      setInfo(data);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  }, [nativeReady, pushToast]);

  useEffect(() => {
    void load();
  }, [load]);

  const handleCreate = async () => {
    if (!name.trim()) {
      pushToast("warning", "Pon un nombre a la automatización.");
      return;
    }
    setCreating(true);
    try {
      await api.createAutomation(
        name.trim(),
        description.trim() || "Automatización local gestionada por Poma Guardian",
        triggerSpec,
        [{ action, param: param.trim() }],
        true
      );
      setName("");
      setDescription("");
      setParam("");
      pushToast("success", "Automatización creada y activada.");
      await load();
    } catch (err) {
      pushToast("error", formatShortError(err));
    } finally {
      setCreating(false);
    }
  };

  const handleToggle = async (id: string, enabled: boolean) => {
    try {
      await api.toggleAutomation(id, !enabled);
      await load();
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleRunNow = async (id: string) => {
    setRunningId(id);
    try {
      const res = await api.runAutomationNow(id);
      pushToast("success", `${res.name}: ${res.summary}`);
      await load();
    } catch (err) {
      pushToast("error", formatShortError(err));
    } finally {
      setRunningId(null);
    }
  };

  const handleDelete = async (id: string) => {
    try {
      await api.deleteAutomation(id);
      pushToast("info", "Automatización eliminada.");
      await load();
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  return (
    <div className="mx-auto max-w-5xl space-y-5">
      {/* Header */}
      <div className="poma-panel p-5 flex flex-wrap items-start justify-between gap-4">
        <div className="space-y-1">
          <div className="flex items-center gap-2">
            <Workflow className="h-4 w-4 text-emerald-400" />
            <h2 className="text-base font-semibold text-mist-100">
              Poma Automations · Motor operativo v0.2.0
            </h2>
          </div>
          <p className="text-xs text-mist-300 max-w-2xl">
            Crea flujos locales manuales, periódicos o por umbral de CPU/RAM/disco. Los disparadores periódicos y por umbral se evalúan automáticamente cuando la monitorización en segundo plano está activa.
          </p>
        </div>
        <span className="poma-badge bg-emerald-500/15 text-emerald-300 border border-emerald-500/30">
          <ShieldCheck className="h-3.5 w-3.5" />
          Auditado por Guardian
        </span>
      </div>

      {/* Create form */}
      <div className="poma-panel p-5 space-y-3">
        <h3 className="text-sm font-semibold text-mist-100">Nueva automatización</h3>
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          <input
            type="text"
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="Nombre (ej. Chequeo horario de rendimiento)"
            className="poma-input text-xs"
          />
          <input
            type="text"
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            placeholder="Descripción breve (opcional)"
            className="poma-input text-xs"
          />
          <select
            value={triggerSpec}
            onChange={(e) => setTriggerSpec(e.target.value)}
            className="poma-input text-xs"
            aria-label="Disparador"
          >
            <option value="manual">Disparador: Manual</option>
            <option value="interval:15">Disparador: Cada 15 minutos</option>
            <option value="interval:60">Disparador: Cada 1 hora</option>
            <option value="threshold:cpu>90">Disparador: CPU ≥ 90%</option>
            <option value="threshold:ram>90">Disparador: RAM ≥ 90%</option>
            <option value="threshold:disk>90">Disparador: Disco ≥ 90%</option>
          </select>
          <select
            value={action}
            onChange={(e) => setAction(e.target.value as AutomationStep["action"])}
            className="poma-input text-xs"
            aria-label="Acción"
          >
            <option value="optimizer_scan">Acción: Diagnóstico de Poma Optimizer</option>
            <option value="clean_temp_safe">Acción: Limpiar archivos temporales (&gt;24 h)</option>
            <option value="notify">Acción: Enviar notificación al equipo</option>
            <option value="ai_prompt">Acción: Ejecutar prompt con Ollama</option>
          </select>
        </div>

        {(action === "notify" || action === "ai_prompt") && (
          <input
            type="text"
            value={param}
            onChange={(e) => setParam(e.target.value)}
            placeholder={
              action === "notify"
                ? "Mensaje de la notificación..."
                : "Prompt para enviar al modelo de Ollama..."
            }
            className="poma-input text-xs"
          />
        )}

        <div className="flex justify-end">
          <button
            type="button"
            onClick={() => void handleCreate()}
            disabled={creating || !nativeReady}
            className="poma-btn-primary !text-xs"
          >
            <Plus className="h-3.5 w-3.5" />
            {creating ? "Creando..." : "Crear automatización"}
          </button>
        </div>
      </div>

      {/* Definitions list */}
      <div className="space-y-3">
        <div className="text-sm font-semibold text-mist-100">
          Automatizaciones configuradas ({info?.definitions.length ?? 0})
        </div>
        {!info || info.definitions.length === 0 ? (
          <div className="poma-panel p-8 text-center text-xs text-mist-500">
            Aún no has creado ninguna automatización. Usa el formulario superior para añadir la primera.
          </div>
        ) : (
          info.definitions.map((def) => (
            <div key={def.id} className="poma-panel p-4 flex flex-wrap items-start justify-between gap-4">
              <div className="space-y-1 min-w-0 flex-1">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="text-sm font-semibold text-mist-100">{def.name}</span>
                  <span
                    className={`poma-badge ${
                      def.enabled
                        ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
                        : "bg-obsidian-800 text-mist-400 border border-emerald-500/10"
                    }`}
                  >
                    {def.enabled ? "Activa" : "Pausada"}
                  </span>
                  <span className="poma-badge bg-obsidian-850 text-mist-300 border border-emerald-500/15 font-mono">
                    {def.trigger_spec}
                  </span>
                </div>
                <p className="text-xs text-mist-400">{def.description}</p>
                {def.last_result && (
                  <div className="mt-1.5 flex items-start gap-1.5 rounded-lg bg-obsidian-950/70 px-3 py-2 text-2xs text-emerald-200/90 border border-emerald-500/10">
                    <CheckCircle2 className="h-3.5 w-3.5 text-emerald-400 shrink-0 mt-0.5" />
                    <div>
                      <div>{def.last_result}</div>
                      {def.last_run_at && (
                        <div className="text-mist-500 mt-0.5">
                          Última ejecución: {new Date(def.last_run_at).toLocaleString()}
                        </div>
                      )}
                    </div>
                  </div>
                )}
              </div>

              <div className="flex items-center gap-2 shrink-0">
                <button
                  type="button"
                  onClick={() => void handleRunNow(def.id)}
                  disabled={runningId === def.id || !nativeReady}
                  className="poma-btn-primary !py-1.5 !text-xs"
                >
                  <Play className="h-3.5 w-3.5" />
                  {runningId === def.id ? "Ejecutando..." : "Ejecutar"}
                </button>
                <button
                  type="button"
                  onClick={() => void handleToggle(def.id, def.enabled)}
                  className="poma-btn-secondary !py-1.5 !text-xs"
                  title={def.enabled ? "Pausar" : "Activar"}
                >
                  <Power className="h-3.5 w-3.5" />
                </button>
                <button
                  type="button"
                  onClick={() => void handleDelete(def.id)}
                  className="poma-btn-danger !py-1.5 !text-xs"
                  title="Eliminar"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
          ))
        )}
      </div>
    </div>
  );
}
