import {
  Bell,
  CheckCircle2,
  Download,
  ExternalLink,
  Play,
  RefreshCw,
  Shield,
  Trash2,
  XCircle,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { formatBytes, formatShortError } from "../lib/format";
import { api } from "../lib/tauri";
import type { ToolPermission } from "../lib/types";
import { useApp } from "../store/appStore";

export function SettingsView() {
  const {
    nativeReady,
    ollamaStatus,
    models,
    externalAdapters,
    selectedModelId,
    selectModel,
    refreshDiscovery,
    discovering,
    startingOllama,
    startOllama,
    monitoringIntervalMs,
    setMonitoringIntervalMs,
    pushToast,
    refreshOverview,
  } = useApp();

  const [ollamaUrl, setOllamaUrl] = useState("http://localhost:11434");
  const [permissions, setPermissions] = useState<ToolPermission[]>([]);
  const [wipeConfirm, setWipeConfirm] = useState(false);

  // v0.2.0 background monitoring, autostart, and alert thresholds
  const [autostart, setAutostart] = useState(false);
  const [bgMonitoring, setBgMonitoring] = useState(false);
  const [bgIntervalMs, setBgIntervalMs] = useState(15000);
  const [minimizeToTray, setMinimizeToTray] = useState(false);
  const [notificationsEnabled, setNotificationsEnabled] = useState(true);
  const [cpuUsageThr, setCpuUsageThr] = useState("90");
  const [cpuTempThr, setCpuTempThr] = useState("85");
  const [ramUsageThr, setRamUsageThr] = useState("90");
  const [gpuUsageThr, setGpuUsageThr] = useState("95");
  const [gpuVramThr, setGpuVramThr] = useState("90");
  const [gpuTempThr, setGpuTempThr] = useState("85");

  const loadConfig = useCallback(async () => {
    if (!nativeReady) return;
    try {
      const [providers, perms, settings, autoEnabled] = await Promise.all([
        api.listProviders(),
        api.listToolPermissions(),
        api.getSettings(),
        api.getAutostartEnabled().catch(() => false),
      ]);
      const ollama = providers.find((p) => p.id === "ollama-local");
      if (ollama) setOllamaUrl(ollama.base_url);
      setPermissions(perms);
      setAutostart(autoEnabled);
      setBgMonitoring(settings.background_monitoring_enabled === "true");
      setBgIntervalMs(Number(settings.background_interval_ms || "15000"));
      setMinimizeToTray(settings.minimize_to_tray === "true");
      setNotificationsEnabled(settings.alert_notifications_enabled !== "false");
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

  const handleToggleAutostart = async (next: boolean) => {
    try {
      const state = await api.setAutostartEnabled(next);
      setAutostart(state);
      pushToast(
        "success",
        state
          ? "Poma AI se iniciará automáticamente al encender el equipo (en segundo plano)."
          : "Inicio automático desactivado."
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

  const handleTogglePermission = async (toolName: string, mode: "ask" | "deny") => {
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
          <button
            type="button"
            disabled={!nativeReady || startingOllama}
            onClick={() => void startOllama()}
            className="poma-btn-secondary !text-xs shrink-0"
          >
            <Play className="h-3.5 w-3.5 text-emerald-400" />
            {startingOllama ? "Iniciando..." : "Ejecutar Ollama"}
          </button>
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

        <div className="space-y-2 pt-1">
          <div className="text-xs font-medium text-mist-300">
            Modelos detectados ({models.length})
          </div>
          {models.length === 0 ? (
            <p className="text-xs text-mist-500">
              No se detectaron modelos locales todavía.
            </p>
          ) : (
            <div className="divide-y divide-emerald-500/10 rounded-lg border border-emerald-500/10 bg-obsidian-950 overflow-hidden">
              {models.map((m) => (
                <div key={m.id} className="flex items-center justify-between gap-3 px-3.5 py-2.5 text-xs">
                  <div className="min-w-0">
                    <div className="font-medium text-mist-100">{m.name}</div>
                    <div className="font-mono text-2xs text-mist-400">
                      {m.id} · {formatBytes(m.size_bytes)}
                      {m.loaded ? " · En memoria" : ""}
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() => void selectModel(m.provider_id, m.id)}
                    className={
                      selectedModelId === m.id
                        ? "poma-badge bg-emerald-500/20 text-emerald-300 border border-emerald-500/35"
                        : "poma-btn-secondary !py-1 !px-2.5 !text-2xs"
                    }
                  >
                    {selectedModelId === m.id ? "Predeterminado" : "Usar modelo"}
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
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
                  void handleTogglePermission(perm.tool_name, e.target.value as "ask" | "deny")
                }
                className="poma-input !w-auto !py-1 !text-2xs"
              >
                <option value="ask">Preguntar siempre</option>
                <option value="deny">Bloquear</option>
              </select>
            </div>
          ))}
        </div>
      </section>

      {/* Background monitoring, autostart & alerts */}
      <section className="poma-panel p-5 space-y-4">
        <div className="flex items-center gap-2">
          <Bell className="h-4 w-4 text-emerald-400" />
          <h3 className="text-sm font-semibold text-mist-100">
            Segundo plano, inicio con el equipo y alertas
          </h3>
        </div>

        <div className="space-y-3 text-xs">
          <label className="flex items-center justify-between gap-3 rounded-lg bg-obsidian-950/60 px-3.5 py-2.5 border border-emerald-500/10 cursor-pointer">
            <div>
              <div className="text-mist-100 font-medium">
                Monitorización en segundo plano (bajo consumo)
              </div>
              <div className="text-2xs text-mist-400">
                Revisa CPU, RAM y GPU periódicamente con consumo mínimo para lanzar alertas y automatizaciones.
              </div>
            </div>
            <input
              type="checkbox"
              checked={bgMonitoring}
              onChange={(e) => {
                const v = e.target.checked;
                setBgMonitoring(v);
                void handleSaveSetting(
                  "background_monitoring_enabled",
                  String(v),
                  v ? "Monitorización en segundo plano activada." : "Monitorización en segundo plano desactivada."
                );
              }}
              className="h-4 w-4 accent-emerald-500"
            />
          </label>

          <label className="flex items-center justify-between gap-3 rounded-lg bg-obsidian-950/60 px-3.5 py-2.5 border border-emerald-500/10 cursor-pointer">
            <div>
              <div className="text-mist-100 font-medium">
                Iniciar automáticamente al encender el ordenador
              </div>
              <div className="text-2xs text-mist-400">
                Arranca Poma AI en la bandeja del sistema al iniciar sesión (sin permisos de administrador).
              </div>
            </div>
            <input
              type="checkbox"
              checked={autostart}
              onChange={(e) => void handleToggleAutostart(e.target.checked)}
              className="h-4 w-4 accent-emerald-500"
            />
          </label>

          <label className="flex items-center justify-between gap-3 rounded-lg bg-obsidian-950/60 px-3.5 py-2.5 border border-emerald-500/10 cursor-pointer">
            <div>
              <div className="text-mist-100 font-medium">
                Mantener en la bandeja del sistema al cerrar la ventana
              </div>
              <div className="text-2xs text-mist-400">
                Al pulsar la X, oculta la ventana en lugar de cerrar el proceso de vigilancia.
              </div>
            </div>
            <input
              type="checkbox"
              checked={minimizeToTray}
              onChange={(e) => {
                const v = e.target.checked;
                setMinimizeToTray(v);
                void handleSaveSetting("minimize_to_tray", String(v));
              }}
              className="h-4 w-4 accent-emerald-500"
            />
          </label>

          <label className="flex items-center justify-between gap-3 rounded-lg bg-obsidian-950/60 px-3.5 py-2.5 border border-emerald-500/10 cursor-pointer">
            <div>
              <div className="text-mist-100 font-medium">Notificaciones directas al ordenador</div>
              <div className="text-2xs text-mist-400">
                Envía una notificación nativa del sistema cuando un componente supera el umbral configurado.
              </div>
            </div>
            <input
              type="checkbox"
              checked={notificationsEnabled}
              onChange={(e) => {
                const v = e.target.checked;
                setNotificationsEnabled(v);
                void handleSaveSetting("alert_notifications_enabled", String(v));
              }}
              className="h-4 w-4 accent-emerald-500"
            />
          </label>

          <div className="flex flex-wrap items-center justify-between gap-3 pt-1">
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

          <div className="pt-2 border-t border-emerald-500/10 space-y-2.5">
            <div className="flex items-center justify-between">
              <span className="text-mist-200 font-medium">Umbrales de alerta</span>
              <button
                type="button"
                onClick={() => void handleSaveThresholds()}
                className="poma-btn-secondary !py-1 !text-2xs"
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
