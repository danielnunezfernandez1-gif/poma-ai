import {
  Bell,
  Download,
  Play,
  Shield,
  Trash2,
  Upload,
  Volume2,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { formatShortError } from "../lib/format";
import { playNotificationSound } from "../lib/sound";
import { api } from "../lib/tauri";
import type { ToolPermission } from "../lib/types";
import { useApp } from "../store/appStore";

export function SettingsView() {
  const {
    nativeReady,
    externalAdapters,
    monitoringIntervalMs,
    setMonitoringIntervalMs,
    setVigilanceEnabled,
    pushToast,
    refreshOverview,
  } = useApp();

  const [permissions, setPermissions] = useState<ToolPermission[]>([]);
  const [wipeConfirm, setWipeConfirm] = useState(false);

  // Poma Vigilance unified toggle + close behavior + notification sound + alert thresholds
  const [vigilance, setVigilance] = useState(false);
  const [closeAllOnExit, setCloseAllOnExit] = useState(false);
  const [bgIntervalMs, setBgIntervalMs] = useState(15000);
  const [vigilanceSoundMode, setVigilanceSoundMode] = useState<"default" | "off" | "custom">("default");
  const [vigilanceSoundPath, setVigilanceSoundPath] = useState("");
  const [cpuUsageThr, setCpuUsageThr] = useState("90");
  const [cpuTempThr, setCpuTempThr] = useState("85");
  const [ramUsageThr, setRamUsageThr] = useState("90");
  const [gpuUsageThr, setGpuUsageThr] = useState("95");
  const [gpuVramThr, setGpuVramThr] = useState("90");
  const [gpuTempThr, setGpuTempThr] = useState("85");

  const loadConfig = useCallback(async () => {
    if (!nativeReady) return;
    try {
      const [perms, settings] = await Promise.all([
        api.listToolPermissions(),
        api.getSettings(),
      ]);
      setPermissions(perms);
      const vig = settings.background_monitoring_enabled === "true";
      setVigilance(vig);
      setVigilanceEnabled(vig);
      setCloseAllOnExit(settings.close_all_processes_on_exit === "true");
      setBgIntervalMs(Number(settings.background_interval_ms || "15000"));
      const sm = settings.vigilance_sound_mode;
      setVigilanceSoundMode(sm === "off" || sm === "custom" ? sm : "default");
      setVigilanceSoundPath(settings.vigilance_sound_path || "");
      setCpuUsageThr(settings.alert_cpu_usage_pct || "90");
      setCpuTempThr(settings.alert_cpu_temp_c || "85");
      setRamUsageThr(settings.alert_ram_usage_pct || "90");
      setGpuUsageThr(settings.alert_gpu_usage_pct || "95");
      setGpuVramThr(settings.alert_gpu_vram_pct || "90");
      setGpuTempThr(settings.alert_gpu_temp_c || "85");
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  }, [nativeReady, pushToast, setVigilanceEnabled]);

  useEffect(() => {
    void loadConfig();
  }, [loadConfig]);

  const handlePickVigilanceMp3 = async () => {
    try {
      const src = await api.pickMp3FileDialog();
      if (!src) return;
      const stored = await api.importNotificationSound(src);
      setVigilanceSoundPath(stored);
      setVigilanceSoundMode("custom");
      await Promise.all([
        api.setSetting("vigilance_sound_mode", "custom"),
        api.setSetting("vigilance_sound_path", stored),
      ]);
      pushToast("success", `Sonido de Poma Vigilance actualizado: ${stored}`);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleToggleVigilance = async (next: boolean) => {
    setVigilance(next);
    setVigilanceEnabled(next);
    try {
      await Promise.all([
        api.setSetting("background_monitoring_enabled", String(next)),
        api.setSetting("minimize_to_tray", String(next)),
        api.setSetting("alert_notifications_enabled", String(next)),
        api.setAutostartEnabled(next).catch(() => false),
      ]);
      pushToast(
        "success",
        next
          ? "Poma Vigilance activado: ya aparece en la barra lateral debajo de Poma Guardian."
          : "Poma Vigilance desactivado: los avisos solo aparecerán mientras Poma AI esté abierto."
      );
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleSaveSetting = async (key: string, value: string, label?: string) => {
    try {
      await api.setSetting(key, value);
      if (label) pushToast("success", label);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleSaveThresholds = async () => {
    try {
      await Promise.all([
        api.setSetting("alert_cpu_usage_pct", cpuUsageThr),
        api.setSetting("alert_cpu_temp_c", cpuTempThr),
        api.setSetting("alert_ram_usage_pct", ramUsageThr),
        api.setSetting("alert_gpu_usage_pct", gpuUsageThr),
        api.setSetting("alert_gpu_vram_pct", gpuVramThr),
        api.setSetting("alert_gpu_temp_c", gpuTempThr),
      ]);
      pushToast("success", "Umbrales de alerta guardados.");
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleTogglePermission = async (toolName: string, mode: "ask" | "allow" | "deny") => {
    try {
      await api.setToolPermission(toolName, mode);
      setPermissions((prev) =>
        prev.map((p) => (p.tool_name === toolName ? { ...p, mode } : p))
      );
      pushToast("success", `Política de ${toolName} actualizada.`);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleExport = async () => {
    try {
      const json = await api.exportAppData();
      const blob = new Blob([json], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `poma-ai-export-${new Date().toISOString().slice(0, 10)}.json`;
      a.click();
      URL.revokeObjectURL(url);
      pushToast("success", "Datos exportados en JSON.");
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleWipe = async () => {
    try {
      await api.wipeAppData();
      setWipeConfirm(false);
      await refreshOverview();
      await loadConfig();
      pushToast("success", "Datos locales de Poma AI borrados y valores restablecidos.");
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  return (
    <div className="space-y-6 max-w-4xl mx-auto pb-8">

      {/* External Provider Interfaces */}
      <section className="poma-panel p-5 space-y-3">
        <div>
          <h3 className="text-sm font-semibold text-mist-100">Proveedores externos (arquitectura preparada)</h3>
          <p className="text-2xs text-mist-400">
            Poma AI abstrae todos los proveedores bajo un mismo contrato `AIProvider` sin guardar
            claves en texto plano.
          </p>
        </div>
        <div className="grid gap-3 sm:grid-cols-2">
          {(externalAdapters.length > 0
            ? externalAdapters
            : [
                {
                  kind: "openai-compatible",
                  display_name: "API compatible con OpenAI",
                  status: "architecture_ready",
                  description: "LM Studio, vLLM, OpenRouter u OpenAI. Pendiente de almacén seguro de claves.",
                  supports_streaming: true,
                  supports_tools: true,
                },
                {
                  kind: "anthropic",
                  display_name: "Anthropic Claude",
                  status: "architecture_ready",
                  description: "Adaptador preparado sobre el trait AIProvider.",
                  supports_streaming: true,
                  supports_tools: true,
                },
              ]
          ).map((ext) => (
            <div key={ext.kind} className="rounded-lg border border-emerald-500/10 bg-obsidian-950 p-3.5 space-y-1">
              <div className="flex items-center justify-between gap-2">
                <span className="text-xs font-semibold text-mist-100">{ext.display_name}</span>
                <span className="text-[10px] rounded bg-obsidian-800 px-1.5 py-0.5 text-mist-400">
                  Próximamente
                </span>
              </div>
              <p className="text-2xs text-mist-400 leading-relaxed">{ext.description}</p>
            </div>
          ))}
        </div>
      </section>

      {/* Guardian Tool Permissions */}
      <section className="poma-panel p-5 space-y-3">
        <div className="flex items-center gap-2">
          <Shield className="h-4 w-4 text-emerald-400" />
          <h3 className="text-sm font-semibold text-mist-100">Permisos por herramienta (Poma Guardian)</h3>
        </div>
        <div className="divide-y divide-emerald-500/10 rounded-lg border border-emerald-500/10 bg-obsidian-950 overflow-hidden">
          {permissions.map((perm) => (
            <div key={perm.tool_name} className="flex items-center justify-between gap-3 px-3.5 py-2.5 text-xs">
              <span className="font-mono text-mist-200">{perm.tool_name}</span>
              <select
                value={perm.mode}
                onChange={(e) =>
                  void handleTogglePermission(
                    perm.tool_name,
                    e.target.value as "ask" | "allow" | "deny"
                  )
                }
                className="poma-input !w-auto !py-1 !text-2xs"
              >
                <option value="ask">Preguntar siempre</option>
                <option value="allow">No preguntar (no recomendado)</option>
                <option value="deny">Bloquear</option>
              </select>
            </div>
          ))}
        </div>
      </section>

      {/* Poma Vigilance & Alert Thresholds */}
      <section className="poma-panel p-5 space-y-4">
        <div className="flex items-center gap-2">
          <Bell className="h-4 w-4 text-emerald-400" />
          <h3 className="text-sm font-semibold text-mist-100">
            Poma Vigilance y alertas de rendimiento
          </h3>
        </div>

        <div className="space-y-3 text-xs">
          <label className="flex items-center justify-between gap-3 rounded-lg bg-obsidian-950/60 px-3.5 py-3 border border-emerald-500/15 cursor-pointer">
            <div className="space-y-0.5">
              <div className="text-mist-100 font-semibold">Poma Vigilance</div>
              <div className="text-2xs text-mist-400 leading-relaxed">
                Al iniciar el equipo, se ejecuta en segundo plano con bajo consumo y manda un aviso directo al ordenador cuando alguno de los umbrales de alerta se supera.
              </div>
            </div>
            <input
              type="checkbox"
              checked={vigilance}
              onChange={(e) => void handleToggleVigilance(e.target.checked)}
              className="h-4 w-4 accent-emerald-500 shrink-0"
            />
          </label>

          <label className="flex items-center justify-between gap-3 rounded-lg bg-obsidian-950/60 px-3.5 py-3 border border-emerald-500/15 cursor-pointer">
            <div className="space-y-0.5">
              <div className="text-mist-100 font-semibold">
                Al pulsar X, cerrar todos los procesos asociados
              </div>
              <div className="text-2xs text-mist-400 leading-relaxed">
                Cierra Poma AI junto con Ollama y LibreHardwareMonitor para no dejar procesos en segundo plano. Si <strong>Poma Vigilance</strong> está activado, al pulsar X quedará abierto únicamente el proceso de Poma Vigilance.
              </div>
            </div>
            <input
              type="checkbox"
              checked={closeAllOnExit}
              onChange={(e) => {
                const next = e.target.checked;
                setCloseAllOnExit(next);
                void handleSaveSetting(
                  "close_all_processes_on_exit",
                  String(next),
                  next
                    ? "Cierre total de procesos activado."
                    : "Cierre estándar activado."
                );
              }}
              className="h-4 w-4 accent-emerald-500 shrink-0"
            />
          </label>

          {vigilance && (
            <div className="space-y-2.5">
              <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg bg-obsidian-950/40 px-3.5 py-2.5 border border-emerald-500/10">
                <div>
                  <div className="text-mist-200 font-medium">Frecuencia en segundo plano</div>
                  <div className="text-2xs text-mist-400">
                    Recomendado 15–30 segundos para consumo de CPU prácticamente nulo.
                  </div>
                </div>
                <select
                  value={bgIntervalMs}
                  onChange={(e) => {
                    const v = Number(e.target.value);
                    setBgIntervalMs(v);
                    void handleSaveSetting("background_interval_ms", String(v));
                  }}
                  className="poma-input !w-auto !py-1.5 !text-xs"
                >
                  <option value={10000}>Cada 10 segundos</option>
                  <option value={15000}>Cada 15 segundos (recomendado)</option>
                  <option value={30000}>Cada 30 segundos</option>
                  <option value={60000}>Cada 60 segundos</option>
                </select>
              </div>

              <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg bg-obsidian-950/40 px-3.5 py-2.5 border border-emerald-500/10">
                <div className="flex items-start gap-2">
                  <Volume2 className="h-4 w-4 text-emerald-400 mt-0.5 shrink-0" />
                  <div>
                    <div className="text-mist-200 font-medium">Sonido de aviso de Poma Vigilance</div>
                    <div className="text-2xs text-mist-400">
                      Usa el tono predeterminado, desactívalo o sube tu propio archivo .mp3.
                    </div>
                  </div>
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  <select
                    value={vigilanceSoundMode}
                    onChange={(e) => {
                      const next = e.target.value as "default" | "off" | "custom";
                      setVigilanceSoundMode(next);
                      void handleSaveSetting("vigilance_sound_mode", next);
                    }}
                    className="poma-input !w-auto !py-1.5 !text-xs"
                  >
                    <option value="default">Predeterminado</option>
                    <option value="off">Desactivado (silencio)</option>
                    <option value="custom">Personalizado (.mp3)</option>
                  </select>
                  {vigilanceSoundMode === "custom" && (
                    <button
                      type="button"
                      disabled={!nativeReady}
                      onClick={() => void handlePickVigilanceMp3()}
                      className="poma-btn-secondary !py-1.5 !px-2.5 !text-2xs"
                    >
                      <Upload className="h-3.5 w-3.5 text-emerald-400" />
                      {vigilanceSoundPath ? vigilanceSoundPath : "Subir .mp3"}
                    </button>
                  )}
                  {vigilanceSoundMode !== "off" && (
                    <button
                      type="button"
                      onClick={() => void playNotificationSound(vigilanceSoundMode, vigilanceSoundPath)}
                      className="poma-btn-secondary !py-1.5 !px-2.5 !text-2xs"
                      title="Probar sonido de Poma Vigilance"
                    >
                      <Play className="h-3 w-3" />
                      Probar
                    </button>
                  )}
                </div>
              </div>
            </div>
          )}

          <div className="pt-2 border-t border-emerald-500/10 space-y-2.5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <div className="text-mist-200 font-medium">Umbrales de alerta</div>
                <div className="text-2xs text-mist-400">
                  Cuando Poma AI está abierto avisará dentro del programa aunque Poma Vigilance esté desactivado. Las notificaciones directas al equipo solo las envía Poma Vigilance.
                </div>
              </div>
              <button
                type="button"
                onClick={() => void handleSaveThresholds()}
                className="poma-btn-secondary !py-1 !text-2xs shrink-0"
              >
                Guardar umbrales
              </button>
            </div>
            <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-3">
              <label className="space-y-1">
                <span className="text-2xs text-mist-400">CPU uso (%)</span>
                <input type="number" min={50} max={100} value={cpuUsageThr} onChange={(e) => setCpuUsageThr(e.target.value)} className="poma-input !py-1 !text-xs" />
              </label>
              <label className="space-y-1">
                <span className="text-2xs text-mist-400">CPU temp (°C)</span>
                <input type="number" min={50} max={110} value={cpuTempThr} onChange={(e) => setCpuTempThr(e.target.value)} className="poma-input !py-1 !text-xs" />
              </label>
              <label className="space-y-1">
                <span className="text-2xs text-mist-400">RAM uso (%)</span>
                <input type="number" min={50} max={100} value={ramUsageThr} onChange={(e) => setRamUsageThr(e.target.value)} className="poma-input !py-1 !text-xs" />
              </label>
              <label className="space-y-1">
                <span className="text-2xs text-mist-400">GPU uso (%)</span>
                <input type="number" min={50} max={100} value={gpuUsageThr} onChange={(e) => setGpuUsageThr(e.target.value)} className="poma-input !py-1 !text-xs" />
              </label>
              <label className="space-y-1">
                <span className="text-2xs text-mist-400">GPU VRAM (%)</span>
                <input type="number" min={50} max={100} value={gpuVramThr} onChange={(e) => setGpuVramThr(e.target.value)} className="poma-input !py-1 !text-xs" />
              </label>
              <label className="space-y-1">
                <span className="text-2xs text-mist-400">GPU temp (°C)</span>
                <input type="number" min={50} max={110} value={gpuTempThr} onChange={(e) => setGpuTempThr(e.target.value)} className="poma-input !py-1 !text-xs" />
              </label>
            </div>
          </div>
        </div>
      </section>

      {/* Performance & Data */}
      <section className="poma-panel p-5 space-y-4">
        <h3 className="text-sm font-semibold text-mist-100">Rendimiento y datos locales</h3>
        <div className="flex flex-wrap items-center justify-between gap-3 text-xs">
          <div>
            <div className="text-mist-200 font-medium">Intervalo de monitorización</div>
            <div className="text-2xs text-mist-400">
              Solo se activa mientras la vista Sistema está abierta y visible.
            </div>
          </div>
          <select
            value={monitoringIntervalMs}
            onChange={(e) => void setMonitoringIntervalMs(Number(e.target.value))}
            className="poma-input !w-auto !py-1.5 !text-xs"
          >
            <option value={1500}>1.5 segundos</option>
            <option value={3000}>3 segundos (recomendado)</option>
            <option value={5000}>5 segundos</option>
            <option value={10000}>10 segundos</option>
          </select>
        </div>

        <div className="flex flex-wrap items-center gap-2.5 pt-2 border-t border-emerald-500/10">
          <button
            type="button"
            disabled={!nativeReady}
            onClick={() => void handleExport()}
            className="poma-btn-secondary !text-xs"
          >
            <Download className="h-3.5 w-3.5" />
            Exportar datos (JSON)
          </button>

          {!wipeConfirm ? (
            <button
              type="button"
              disabled={!nativeReady}
              onClick={() => setWipeConfirm(true)}
              className="poma-btn-danger !text-xs"
            >
              <Trash2 className="h-3.5 w-3.5" />
              Borrar datos locales
            </button>
          ) : (
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => void handleWipe()}
                className="poma-btn-danger !text-xs"
              >
                Confirmar borrado total
              </button>
              <button
                type="button"
                onClick={() => setWipeConfirm(false)}
                className="poma-btn-secondary !text-xs"
              >
                Cancelar
              </button>
            </div>
          )}
        </div>
      </section>
    </div>
  );
}
