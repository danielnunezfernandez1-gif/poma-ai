import { Check, ChevronDown, Cpu, Eye, RefreshCw, Search, Wrench, Zap } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { formatBytes } from "../lib/format";
import { useApp } from "../store/appStore";

interface ModelSelectorProps {
  compact?: boolean;
  onSelectOverride?: (providerId: string, modelId: string) => void;
  overrideModelId?: string;
}

export function ModelSelector({ compact = false, onSelectOverride, overrideModelId }: ModelSelectorProps) {
  const {
    models,
    selectedModelId,
    selectModel,
    refreshDiscovery,
    discovering,
    ollamaStatus,
    setActiveSection,
  } = useApp();

  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const containerRef = useRef<HTMLDivElement>(null);

  const activeId = overrideModelId ?? selectedModelId;
  const activeModel = models.find((m) => m.id === activeId) ?? null;

  useEffect(() => {
    function handleOutside(e: MouseEvent) {
      if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    }
    if (open) {
      document.addEventListener("mousedown", handleOutside);
    }
    return () => document.removeEventListener("mousedown", handleOutside);
  }, [open]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return models;
    return models.filter(
      (m) =>
        m.id.toLowerCase().includes(q) ||
        m.name.toLowerCase().includes(q) ||
        (m.capabilities.family ?? "").toLowerCase().includes(q)
    );
  }, [models, query]);

  return (
    <div ref={containerRef} className="relative">
      <button
        id="model-selector-btn"
        type="button"
        onClick={() => setOpen((v) => !v)}
        className={`flex items-center gap-2 rounded-lg border border-emerald-500/20 bg-obsidian-850 px-3 text-left transition-colors hover:border-emerald-500/40 hover:bg-obsidian-800 ${
          compact ? "py-1.5 text-xs" : "py-1.5 text-sm min-w-[210px] max-w-[300px]"
        }`}
      >
        <span
          className={`h-2 w-2 shrink-0 rounded-full ${
            activeModel?.loaded
              ? "bg-emerald-400"
              : ollamaStatus?.reachable && models.length > 0
              ? "bg-emerald-500/70"
              : "bg-mist-500"
          }`}
        />
        <span className="truncate font-medium text-mist-100 flex-1">
          {activeModel ? activeModel.id : ollamaStatus?.reachable ? "Elegir modelo" : "Ollama desconectado"}
        </span>
        <ChevronDown className={`h-3.5 w-3.5 shrink-0 text-mist-400 transition-transform ${open ? "rotate-180" : ""}`} />
      </button>

      {open && (
        <div className="absolute right-0 top-full z-50 mt-2 w-[340px] rounded-xl border border-emerald-500/20 bg-obsidian-900 shadow-2xl overflow-hidden">
          <div className="flex items-center gap-2 border-b border-emerald-500/10 px-3 py-2.5">
            <Search className="h-3.5 w-3.5 text-mist-400 shrink-0" />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Buscar modelo detectado..."
              className="w-full bg-transparent text-xs text-mist-100 placeholder:text-mist-500 focus:outline-none"
              autoFocus
            />
            <button
              type="button"
              onClick={() => void refreshDiscovery(false)}
              disabled={discovering}
              title="Actualizar modelos"
              className="rounded-md p-1 text-mist-400 hover:bg-obsidian-800 hover:text-emerald-300 transition-colors"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${discovering ? "animate-spin text-emerald-400" : ""}`} />
            </button>
          </div>

          <div className="max-h-[300px] overflow-y-auto p-1.5 space-y-1">
            {filtered.length === 0 ? (
              <div className="px-3 py-5 text-center space-y-2">
                <p className="text-xs text-mist-300">
                  {ollamaStatus?.reachable
                    ? "No se encontraron modelos locales en Ollama."
                    : "Ollama no está activo o no responde."}
                </p>
                <p className="text-2xs text-mist-500">
                  Poma AI no descarga modelos automáticamente.
                </p>
                <button
                  type="button"
                  onClick={() => {
                    setOpen(false);
                    setActiveSection("settings");
                  }}
                  className="poma-btn-secondary !py-1.5 !px-3 !text-xs mt-1"
                >
                  Configurar Ollama
                </button>
              </div>
            ) : (
              filtered.map((m) => {
                const selected = m.id === activeId;
                return (
                  <button
                    key={`${m.provider_id}-${m.id}`}
                    type="button"
                    onClick={() => {
                      if (onSelectOverride) {
                        onSelectOverride(m.provider_id, m.id);
                      } else {
                        void selectModel(m.provider_id, m.id);
                      }
                      setOpen(false);
                    }}
                    className={`w-full rounded-lg px-2.5 py-2 text-left transition-colors ${
                      selected ? "bg-forest-800/80" : "hover:bg-obsidian-800"
                    }`}
                  >
                    <div className="flex items-start justify-between gap-2">
                      <div className="min-w-0">
                        <div className="flex items-center gap-1.5">
                          <span className="truncate text-xs font-semibold text-mist-100">
                            {m.name}
                          </span>
                          {m.loaded && (
                            <span className="inline-flex items-center gap-0.5 rounded bg-emerald-500/20 px-1.5 py-0.5 text-[10px] font-medium text-emerald-300">
                              <Zap className="h-2.5 w-2.5" />
                              En memoria
                            </span>
                          )}
                        </div>
                        <div className="truncate font-mono text-2xs text-mist-400">
                          {m.id}
                        </div>
                      </div>
                      {selected && <Check className="h-4 w-4 shrink-0 text-emerald-400 mt-0.5" />}
                    </div>
                    <div className="mt-1.5 flex flex-wrap items-center gap-1.5 text-[10px] text-mist-400">
                      <span className="rounded bg-obsidian-950 px-1.5 py-0.5 border border-emerald-500/10">
                        {m.provider_kind}
                      </span>
                      {m.size_bytes != null && (
                        <span>{formatBytes(m.size_bytes)}</span>
                      )}
                      {m.capabilities.parameter_size && (
                        <span className="flex items-center gap-0.5">
                          <Cpu className="h-2.5 w-2.5" />
                          {m.capabilities.parameter_size}
                        </span>
                      )}
                      {m.capabilities.vision && (
                        <span className="flex items-center gap-0.5 text-emerald-300">
                          <Eye className="h-2.5 w-2.5" />
                          Visión
                        </span>
                      )}
                      {m.capabilities.tools && (
                        <span className="flex items-center gap-0.5 text-emerald-300">
                          <Wrench className="h-2.5 w-2.5" />
                          Tools
                        </span>
                      )}
                      {m.capabilities.context_length && (
                        <span>{Math.round(m.capabilities.context_length / 1024)}K ctx</span>
                      )}
                    </div>
                  </button>
                );
              })
            )}
          </div>
        </div>
      )}
    </div>
  );
}
