import {
  CheckCircle2,
  ExternalLink,
  Play,
  RefreshCw,
  Square,
  XCircle,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { OllamaModelManager } from "../components/OllamaModelManager";
import { formatShortError } from "../lib/format";
import { api } from "../lib/tauri";
import { useApp } from "../store/appStore";

export function OllamaView() {
  const {
    nativeReady,
    ollamaStatus,
    refreshDiscovery,
    discovering,
    startingOllama,
    stoppingOllama,
    startOllama,
    stopOllama,
    pushToast,
  } = useApp();

  const [ollamaUrl, setOllamaUrl] = useState("http://localhost:11434");
  const [enableThinking, setEnableThinking] = useState(false);

  const loadProvider = useCallback(async () => {
    if (!nativeReady) return;
    try {
      const [providers, settings] = await Promise.all([
        api.listProviders(),
        api.getSettings(),
      ]);
      const ollama = providers.find((p) => p.id === "ollama-local");
      if (ollama) setOllamaUrl(ollama.base_url);
      setEnableThinking(settings.enable_model_thinking === "true");
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  }, [nativeReady, pushToast]);

  useEffect(() => {
    void loadProvider();
  }, [loadProvider]);

  const handleToggleThinking = async (next: boolean) => {
    setEnableThinking(next);
    try {
      await api.setSetting("enable_model_thinking", String(next));
      pushToast(
        "success",
        next
          ? "Pensamiento profundo activado (más lento en modelos Qwen3 / DeepSeek-R1)."
          : "Pensamiento profundo desactivado: respuestas y herramientas mucho más rápidas."
      );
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

  return (
    <div className="space-y-6 max-w-5xl mx-auto pb-8">
      <section className="poma-panel p-5 space-y-4">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div>
            <h2 className="text-sm font-semibold text-mist-100">Modelos · Ollama</h2>
            <p className="text-2xs text-mist-400">
              Detección automática mediante la API oficial. Controla el servicio local, busca en el catálogo ampliado y en la biblioteca oficial de Ollama, e instala o elimina modelos directamente.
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

        <label className="flex items-start gap-2.5 rounded-lg border border-emerald-500/15 bg-obsidian-950/70 px-3 py-2.5 cursor-pointer">
          <input
            type="checkbox"
            checked={enableThinking}
            disabled={!nativeReady}
            onChange={(e) => void handleToggleThinking(e.target.checked)}
            className="mt-0.5 accent-emerald-500"
          />
          <div className="space-y-0.5">
            <div className="text-xs font-medium text-mist-100">
              Modo pensamiento profundo (Qwen3 / DeepSeek-R1)
            </div>
            <div className="text-2xs text-mist-400">
              Desactivado por defecto para acelerar drásticamente el chat y las operaciones con archivos (`think: false`). Actívalo solo si necesitas razonamiento paso a paso extenso.
            </div>
          </div>
        </label>

        {ollamaStatus?.error && (
          <div className="rounded-lg border border-amber-500/25 bg-amber-950/25 px-3 py-2 text-xs text-amber-200">
            {ollamaStatus.error}
          </div>
        )}

        <OllamaModelManager />
      </section>
    </div>
  );
}
