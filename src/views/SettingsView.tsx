import {
  Bell,
  CheckCircle2,
  Download,
  ExternalLink,
  Play,
  RefreshCw,
  Shield,
  Square,
  Trash2,
  Upload,
  Volume2,
  XCircle,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { OllamaModelManager } from "../components/OllamaModelManager";
import { formatShortError } from "../lib/format";
import { playNotificationSound } from "../lib/sound";
import { api } from "../lib/tauri";
import type { ToolPermission } from "../lib/types";
import { useApp } from "../store/appStore";

export function SettingsView() {
  const {
    nativeReady,
    ollamaStatus,
    externalAdapters,
    refreshDiscovery,
    discovering,
    startingOllama,
    stoppingOllama,
    startOllama,
    stopOllama,
    monitoringIntervalMs,
    setMonitoringIntervalMs,
    pushToast,
    refreshOverview,
  } = useApp();

  const [ollamaUrl, setOllamaUrl] = useState("http://localhost:11434");
  const [permissions, setPermissions] = useState<ToolPermission[]>([]);
  const [wipeConfirm, setWipeConfirm] = useState(false);

  // Poma Vigilance unified toggle + notification sound + alert thresholds
  const [vigilance, setVigilance] = useState(false);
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
      const [providers, perms, settings] = await Promise.all([
        api.listProviders(),
        api.listToolPermissions(),
        api.getSettings(),
      ]);
      const ollama = providers.find((p) => p.id === "ollama-local");
      if (ollama) setOllamaUrl(ollama.base_url);
      setPermissions(perms);
      setVigilance(settings.background_monitoring_enabled === "true");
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
  }, [nativeReady, pushToast]);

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
          ? "Poma Vigilance activado: se ejecutará en segundo plano al iniciar el equipo."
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

  const handleSaveOllamaUrl = async () => {
    try {
      await api.updateProviderUrl("ollama-local", ollamaUrl);
      await refreshDiscovery(false);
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
      {/* Ollama provider section */}
      <section className="poma-panel p-5 space-y-4">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div>
            <h2 className="text-sm font-semibold text-mist-100">Proveedor local: Ollama</h2>
            <p className="text-2xs text-mist-400">
              Detección automática mediante la API oficial. Poma AI nunca instala ni descarga modelos
              sin tu autorización.
            </p>
          </div>
          <span
            className={`poma-badge ${
              ollamaStatus?.reachable
                ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
                : "bg-amber-500/15 text-amber-300 border border-amber-500/30"
            }`}
          >
            {ollamaStatus?.reachable ? (
              <>
                <CheckCircle2 className="h-3.5 w-3.5" />
                Conectado {ollamaStatus.version ? `v${ollamaStatus.version}` : ""}
              </>
            ) : (
              <>
                <XCircle className="h-3.5 w-3.5" />
                Sin conexión
              </>
            )}
          </span>
        </div>

        <div className="flex flex-col sm:flex-row gap-2">
          <input
            type="text"
            value={ollamaUrl}
            onChange={(e) => setOllamaUrl(e.target.value)}
            placeholder="http://localhost:11434"
            className="poma-input font-mono text-xs flex-1"
          />
          {!ollamaStatus?.reachable ? (
            <button
              type="button"
              disabled={!nativeReady || startingOllama}
              onClick={() => void startOllama()}
              className="poma-btn-secondary !text-xs shrink-0"
            >
              <Play className="h-3.5 w-3.5 text-emerald-400" />
              {startingOllama ? "Iniciando..." : "Ejecutar Ollama"}
            </button>
          ) : (
            <button
              type="button"
              disabled={!nativeReady || stoppingOllama}
              onClick={() => void stopOllama()}
              className="poma-btn-danger !text-xs shrink-0"
            >
              <Square className="h-3 w-3" />
              {stoppingOllama ? "Cerrando..." : "Cerrar Ollama"}
            </button>
          )}
          <button
            type="button"
            disabled={!nativeReady || discovering}
            onClick={() => void handleSaveOllamaUrl()}
            className="poma-btn-primary !text-xs shrink-0"
          >
            Guardar y probar
          </button>
          <button
            type="button"
            disabled={!nativeReady || discovering}
            onClick={() => void refreshDiscovery(false)}
            className="poma-btn-secondary !text-xs shrink-0"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${discovering ? "animate-spin" : ""}`} />
            Actualizar
          </button>
          <button
            type="button"
            onClick={() => void api.openExternalUrl("https://ollama.com/download")}
            className="poma-btn-secondary !text-xs shrink-0"
          >
            Instalar Ollama
            <ExternalLink className="h-3 w-3" />
          </button>
        </div>

        {ollamaStatus?.error && (
          <div className="rounded-lg border border-amber-500/25 bg-amber-950/25 px-3 py-2 text-xs text-amber-200">
            {ollamaStatus.error}
          </div>
        )}

        <OllamaModelManager />
      </section>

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
