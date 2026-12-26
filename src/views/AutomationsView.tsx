import {
  CheckCircle2,
  Play,
  Plus,
  Power,
  ShieldCheck,
  Trash2,
  Upload,
  Volume2,
  Workflow,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { formatShortError } from "../lib/format";
import { playNotificationSound } from "../lib/sound";
import { api } from "../lib/tauri";
import type { AutomationCapabilityInfo, AutomationStep } from "../lib/types";
import { useApp } from "../store/appStore";

type TriggerKind = "manual" | "interval" | "daily" | "threshold";
type ThresholdMetric = "cpu" | "cpu_temp" | "ram" | "gpu" | "gpu_vram" | "gpu_temp" | "disk";

const THRESHOLD_LABELS: Record<ThresholdMetric, { label: string; unit: string; defaultVal: number }> = {
  cpu: { label: "Uso de CPU", unit: "%", defaultVal: 85 },
  cpu_temp: { label: "Temperatura CPU", unit: "°C", defaultVal: 80 },
  ram: { label: "Uso de RAM", unit: "%", defaultVal: 85 },
  gpu: { label: "Uso de GPU", unit: "%", defaultVal: 90 },
  gpu_vram: { label: "Uso de VRAM", unit: "%", defaultVal: 85 },
  gpu_temp: { label: "Temperatura GPU", unit: "°C", defaultVal: 80 },
  disk: { label: "Uso de Disco", unit: "%", defaultVal: 90 },
};

function formatTriggerLabel(spec: string): string {
  if (spec === "manual") return "Manual";
  if (spec.startsWith("interval:")) {
    return `Cada ${spec.slice("interval:".length)} min`;
  }
  if (spec.startsWith("daily:")) {
    return `Diario a las ${spec.slice("daily:".length)}`;
  }
  if (spec.startsWith("threshold:")) {
    const rest = spec.slice("threshold:".length);
    const [metric, val] = rest.split(">");
    const info = THRESHOLD_LABELS[metric as ThresholdMetric];
    if (info && val) {
      return `${info.label} ≥ ${val}${info.unit}`;
    }
  }
  return spec;
}

export function AutomationsView() {
  const { nativeReady, pushToast } = useApp();
  const [info, setInfo] = useState<AutomationCapabilityInfo | null>(null);
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");

  // Customizable trigger builder
  const [triggerKind, setTriggerKind] = useState<TriggerKind>("manual");
  const [intervalMinutes, setIntervalMinutes] = useState("30");
  const [dailyTime, setDailyTime] = useState("09:00");
  const [thresholdMetric, setThresholdMetric] = useState<ThresholdMetric>("cpu");
  const [thresholdValue, setThresholdValue] = useState("85");

  // Action, optional parameter & per-automation notification sound
  const [action, setAction] = useState<AutomationStep["action"]>("notify");
  const [param, setParam] = useState("");
  const [soundMode, setSoundMode] = useState<"default" | "off" | "custom">("default");
  const [soundPath, setSoundPath] = useState<string>("");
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

  const buildTriggerSpec = (): string => {
    if (triggerKind === "manual") return "manual";
    if (triggerKind === "interval") {
      const mins = Math.max(1, Math.min(1440, Number(intervalMinutes) || 15));
      return `interval:${mins}`;
    }
    if (triggerKind === "daily") {
      return `daily:${dailyTime || "09:00"}`;
    }
    const val = Math.max(1, Math.min(120, Number(thresholdValue) || 85));
    return `threshold:${thresholdMetric}>${val}`;
  };

  const handlePickAutomationMp3 = async () => {
    try {
      const src = await api.pickMp3FileDialog();
      if (!src) return;
      const stored = await api.importNotificationSound(src);
      setSoundPath(stored);
      setSoundMode("custom");
      pushToast("success", `Sonido MP3 cargado: ${stored}`);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleCreate = async () => {
    if (!name.trim()) {
      pushToast("warning", "Pon un nombre a la regla de Poma Auto.");
      return;
    }
    if (action === "open_url" && !param.trim().startsWith("http")) {
      pushToast("warning", "Introduce una URL válida (http:// o https://).");
      return;
    }
    setCreating(true);
    try {
      const triggerSpec = buildTriggerSpec();
      const step: AutomationStep = {
        action,
        param: param.trim(),
        ...(action === "notify"
          ? { sound_mode: soundMode, sound_path: soundMode === "custom" ? soundPath : null }
          : {}),
      };
      await api.createAutomation(
        name.trim(),
        description.trim() || "Regla de Poma Auto gestionada bajo Poma Guardian",
        triggerSpec,
        [step],
        true
      );
      setName("");
      setDescription("");
      setParam("");
      setSoundMode("default");
      setSoundPath("");
      pushToast("success", "Regla de Poma Auto creada y activada.");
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
      pushToast("info", "Regla eliminada.");
      await load();
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const needsParam =
    action === "notify" ||
    action === "ai_prompt" ||
    action === "save_system_report" ||
    action === "open_url";

  const paramPlaceholder =
    action === "notify"
      ? "Mensaje de la notificación nativa para Windows..."
      : action === "ai_prompt"
        ? "Prompt que se enviará al modelo de Ollama..."
        : action === "save_system_report"
          ? "Carpeta autorizada opcional (déjalo vacío para usar la primera carpeta con escritura)"
          : "URL a abrir (ej. https://ollama.com)";

  return (
    <div className="mx-auto max-w-5xl space-y-5">
      {/* Header */}
      <div className="poma-panel p-5 flex flex-wrap items-start justify-between gap-4">
        <div className="space-y-1">
          <div className="flex items-center gap-2">
            <Workflow className="h-4 w-4 text-emerald-400" />
            <h2 className="text-base font-semibold text-mist-100">
              Poma Auto · Motor de automatización local
            </h2>
          </div>
          <p className="text-xs text-mist-300 max-w-2xl">
            Crea reglas con disparadores totalmente personalizables (manual, cada X minutos, a una hora diaria o por umbral exacto de CPU, temperatura, RAM, GPU, VRAM o disco) y acciones reales sobre tu equipo.
          </p>
        </div>
        <span className="poma-badge bg-emerald-500/15 text-emerald-300 border border-emerald-500/30">
          <ShieldCheck className="h-3.5 w-3.5" />
          Auditado por Guardian
        </span>
      </div>

      {/* Create form */}
      <div className="poma-panel p-5 space-y-4">
        <h3 className="text-sm font-semibold text-mist-100">Nueva regla en Poma Auto</h3>

        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          <input
            type="text"
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="Nombre (ej. Aviso si GPU supera 80 °C)"
            className="poma-input text-xs"
          />
          <input
            type="text"
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            placeholder="Descripción breve (opcional)"
            className="poma-input text-xs"
          />
        </div>

        {/* Customizable trigger builder */}
        <div className="rounded-lg border border-emerald-500/15 bg-obsidian-950/70 p-3.5 space-y-3">
          <div className="text-2xs font-semibold uppercase tracking-wider text-emerald-300">
            Cuándo se ejecuta (Disparador)
          </div>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <select
              value={triggerKind}
              onChange={(e) => setTriggerKind(e.target.value as TriggerKind)}
              className="poma-input text-xs"
              aria-label="Tipo de disparador"
            >
              <option value="manual">Manual (al pulsar Ejecutar)</option>
              <option value="interval">Cada X minutos</option>
              <option value="daily">Todos los días a una hora</option>
              <option value="threshold">Cuando un componente supere un umbral</option>
            </select>

            {triggerKind === "interval" && (
              <div className="flex items-center gap-2 sm:col-span-2">
                <span className="text-xs text-mist-400 shrink-0">Cada</span>
                <input
                  type="number"
                  min={1}
                  max={1440}
                  value={intervalMinutes}
                  onChange={(e) => setIntervalMinutes(e.target.value)}
                  className="poma-input text-xs !w-28"
                />
                <span className="text-xs text-mist-400">minuto(s)</span>
              </div>
            )}

            {triggerKind === "daily" && (
              <div className="flex items-center gap-2 sm:col-span-2">
                <span className="text-xs text-mist-400 shrink-0">A las</span>
                <input
                  type="time"
                  value={dailyTime}
                  onChange={(e) => setDailyTime(e.target.value)}
                  className="poma-input text-xs !w-36"
                />
                <span className="text-2xs text-mist-500">(hora local del equipo)</span>
              </div>
            )}

            {triggerKind === "threshold" && (
              <>
                <select
                  value={thresholdMetric}
                  onChange={(e) => {
                    const m = e.target.value as ThresholdMetric;
                    setThresholdMetric(m);
                    setThresholdValue(String(THRESHOLD_LABELS[m].defaultVal));
                  }}
                  className="poma-input text-xs"
                  aria-label="Componente del umbral"
                >
                  {Object.entries(THRESHOLD_LABELS).map(([key, meta]) => (
                    <option key={key} value={key}>
                      {meta.label} ({meta.unit})
                    </option>
                  ))}
                </select>
                <div className="flex items-center gap-2">
                  <span className="text-xs text-mist-400 shrink-0">≥</span>
                  <input
                    type="number"
                    min={1}
                    max={120}
                    value={thresholdValue}
                    onChange={(e) => setThresholdValue(e.target.value)}
                    className="poma-input text-xs !w-24"
                  />
                  <span className="text-xs text-mist-400">
                    {THRESHOLD_LABELS[thresholdMetric].unit}
                  </span>
                </div>
              </>
            )}
          </div>
        </div>

        {/* Action selector */}
        <div className="rounded-lg border border-emerald-500/15 bg-obsidian-950/70 p-3.5 space-y-3">
          <div className="text-2xs font-semibold uppercase tracking-wider text-emerald-300">
            Qué acción realiza
          </div>
          <select
            value={action}
            onChange={(e) => {
              setAction(e.target.value as AutomationStep["action"]);
              setParam("");
            }}
            className="poma-input text-xs"
            aria-label="Acción"
          >
            <option value="notify">Enviar notificación nativa al equipo (Windows)</option>
            <option value="optimizer_scan">Ejecutar diagnóstico de Poma Optimizer</option>
            <option value="clean_temp_safe">Limpiar archivos temporales seguros (&gt;24 h)</option>
            <option value="save_system_report">Guardar informe de hardware (.md) en carpeta autorizada</option>
            <option value="start_ollama">Iniciar servicio local de Ollama (sin ventana CMD)</option>
            <option value="ai_prompt">Ejecutar prompt automático con Ollama</option>
            <option value="open_url">Abrir URL en el navegador predeterminado</option>
          </select>

          {needsParam && (
            <input
              type="text"
              value={param}
              onChange={(e) => setParam(e.target.value)}
              placeholder={paramPlaceholder}
              className="poma-input text-xs"
            />
          )}

          {action === "notify" && (
            <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-emerald-500/10 bg-obsidian-900/60 px-3 py-2 text-xs">
              <div className="flex items-center gap-2 text-mist-300">
                <Volume2 className="h-3.5 w-3.5 text-emerald-400 shrink-0" />
                <span>Sonido de esta notificación:</span>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <select
                  value={soundMode}
                  onChange={(e) => setSoundMode(e.target.value as "default" | "off" | "custom")}
                  className="poma-input !w-auto !py-1 !text-2xs"
                >
                  <option value="default">Predeterminado</option>
                  <option value="off">Desactivado (silencio)</option>
                  <option value="custom">Personalizado (.mp3)</option>
                </select>
                {soundMode === "custom" && (
                  <button
                    type="button"
                    disabled={!nativeReady}
                    onClick={() => void handlePickAutomationMp3()}
                    className="poma-btn-secondary !py-1 !px-2.5 !text-2xs"
                  >
                    <Upload className="h-3 w-3 text-emerald-400" />
                    {soundPath ? soundPath : "Subir .mp3"}
                  </button>
                )}
                {soundMode !== "off" && (
                  <button
                    type="button"
                    onClick={() => void playNotificationSound(soundMode, soundPath)}
                    className="poma-btn-secondary !py-1 !px-2 !text-2xs"
                    title="Probar sonido"
                  >
                    <Play className="h-3 w-3" />
                    Probar
                  </button>
                )}
              </div>
            </div>
          )}
        </div>

        <div className="flex items-center justify-between gap-3">
          <span className="text-2xs text-mist-400 font-mono">
            Disparador resultante: {formatTriggerLabel(buildTriggerSpec())}
          </span>
          <button
            type="button"
            onClick={() => void handleCreate()}
            disabled={creating || !nativeReady}
            className="poma-btn-primary !text-xs"
          >
            <Plus className="h-3.5 w-3.5" />
            {creating ? "Creando..." : "Crear en Poma Auto"}
          </button>
        </div>
      </div>

      {/* Definitions list */}
      <div className="space-y-3">
        <div className="text-sm font-semibold text-mist-100">
          Reglas configuradas ({info?.definitions.length ?? 0})
        </div>
        {!info || info.definitions.length === 0 ? (
          <div className="poma-panel p-8 text-center text-xs text-mist-500">
            Aún no has creado ninguna regla en Poma Auto. Usa el formulario superior para añadir la primera.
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
                  <span className="poma-badge bg-obsidian-850 text-mist-300 border border-emerald-500/15">
                    {formatTriggerLabel(def.trigger_spec)}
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
