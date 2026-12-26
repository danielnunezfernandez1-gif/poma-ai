import {
  CheckCircle2,
  Download,
  ExternalLink,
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
    monitoringIntervalMs,
    setMonitoringIntervalMs,
    pushToast,
    refreshOverview,
  } = useApp();

  const [ollamaUrl, setOllamaUrl] = useState("http://localhost:11434");
  const [permissions, setPermissions] = useState<ToolPermission[]>([]);
  const [wipeConfirm, setWipeConfirm] = useState(false);

  const loadConfig = useCallback(async () => {
    if (!nativeReady) return;
    try {
      const [providers, perms] = await Promise.all([
        api.listProviders(),
        api.listToolPermissions(),
      ]);
      const ollama = providers.find((p) => p.id === "ollama-local");
      if (ollama) setOllamaUrl(ollama.base_url);
      setPermissions(perms);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  }, [nativeReady, pushToast]);

  useEffect(() => {
    void loadConfig();
  }, [loadConfig]);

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
