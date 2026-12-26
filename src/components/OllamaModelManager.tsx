import {
  AlertTriangle,
  CheckCircle2,
  Cpu,
  Download,
  Globe,
  HardDrive,
  Loader2,
  Pause,
  Play,
  Search,
  Sparkles,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { formatBytes, formatShortError } from "../lib/format";
import {
  CATALOG_CATEGORIES,
  OLLAMA_CATALOG,
  evaluateModelFit,
  getRecommendedModels,
  type CatalogCategory,
  type CatalogModel,
} from "../lib/ollamaCatalog";
import { api } from "../lib/tauri";
import type { OnlineCatalogModel } from "../lib/types";
import { useApp } from "../store/appStore";

function normalizeModelSearch(s: string): string {
  return s.toLowerCase().replace(/[\s\-_:/.]+/g, "");
}

function normalizeCustomTag(raw: string): string {
  return raw
    .trim()
    .toLowerCase()
    .replace(/\s*:\s*/g, ":")
    .replace(/([a-z])\s+(\d)/g, "$1$2")
    .replace(/\s+/g, "-");
}

interface PendingWarning {
  tag: string;
  name: string;
  sizeGb: number;
  reasons: string[];
}

export function OllamaModelManager() {
  const {
    nativeReady,
    ollamaStatus,
    models,
    selectedModelId,
    selectModel,
    refreshDiscovery,
    ollamaPulls,
    clearOllamaPull,
    pushToast,
  } = useApp();

  const [ramTotalGb, setRamTotalGb] = useState<number | null>(null);
  const [vramTotalGb, setVramTotalGb] = useState<number | null>(null);
  const [gpuName, setGpuName] = useState<string | null>(null);

  const [search, setSearch] = useState("");
  const [activeCategory, setActiveCategory] = useState<"Todas" | CatalogCategory>("Todas");
  const [deletingTag, setDeletingTag] = useState<string | null>(null);
  const [confirmDeleteTag, setConfirmDeleteTag] = useState<string | null>(null);
  const [pendingWarning, setPendingWarning] = useState<PendingWarning | null>(null);
  const [onlineResults, setOnlineResults] = useState<OnlineCatalogModel[] | null>(null);
  const [onlineError, setOnlineError] = useState<string | null>(null);
  const [searchingOnline, setSearchingOnline] = useState(false);

  useEffect(() => {
    if (!nativeReady) return;
    api
      .getSystemSnapshot(false, false)
      .then((snap) => {
        setRamTotalGb(snap.memory.total_bytes / 1_073_741_824);
        const primaryGpu = snap.gpus[0];
        if (primaryGpu?.vram_total_bytes) {
          setVramTotalGb(primaryGpu.vram_total_bytes / 1_073_741_824);
          setGpuName(primaryGpu.name);
        }
      })
      .catch(() => {});
  }, [nativeReady]);

  const installedSet = useMemo(() => {
    const s = new Set<string>();
    for (const m of models) {
      s.add(m.id.toLowerCase());
      s.add(m.id.toLowerCase().replace(/:latest$/, ""));
    }
    return s;
  }, [models]);

  const isInstalled = (tag: string) => {
    const lower = tag.toLowerCase();
    return installedSet.has(lower) || installedSet.has(lower.replace(/:latest$/, ""));
  };

  const recommended = useMemo(
    () => getRecommendedModels(ramTotalGb, vramTotalGb),
    [ramTotalGb, vramTotalGb]
  );

  const filteredCatalog = useMemo(() => {
    const raw = search.trim().toLowerCase();
    const norm = normalizeModelSearch(raw);
    const tokens = raw.split(/[\s\-_:/.]+/).filter(Boolean);
    return OLLAMA_CATALOG.filter((m) => {
      if (activeCategory !== "Todas" && m.category !== activeCategory) return false;
      if (!raw) return true;
      const haystackRaw = `${m.tag} ${m.name} ${m.category} ${m.description} ${m.params}`.toLowerCase();
      const haystackNorm = normalizeModelSearch(`${m.tag}${m.name}${m.params}`);
      if (haystackRaw.includes(raw) || (norm.length > 0 && haystackNorm.includes(norm))) {
        return true;
      }
      if (tokens.length > 1) {
        return tokens.every((tok) => haystackRaw.includes(tok) || haystackNorm.includes(tok));
      }
      return false;
    }).sort((a, b) => a.tier - b.tier || a.sizeGb - b.sizeGb);
  }, [search, activeCategory]);

  const customQueryTag = normalizeCustomTag(search);
  const showCustomInstall =
    customQueryTag.length >= 2 &&
    !OLLAMA_CATALOG.some(
      (m) =>
        m.tag.toLowerCase() === customQueryTag ||
        normalizeModelSearch(m.tag) === normalizeModelSearch(customQueryTag)
    );

  const handleSearchOnline = async () => {
    const q = search.trim();
    if (!nativeReady) return;
    setSearchingOnline(true);
    setOnlineError(null);
    try {
      const list = await api.searchOllamaLibrary(q);
      setOnlineResults(list);
      if (list.length === 0) {
        setOnlineError("No se encontraron modelos en ollama.com para esa búsqueda.");
      }
    } catch (err) {
      setOnlineResults([]);
      setOnlineError(`No se pudo consultar la biblioteca online (${formatShortError(err)}).`);
    } finally {
      setSearchingOnline(false);
    }
  };

  const startPullDirect = async (tag: string) => {
    if (!nativeReady) return;
    if (!ollamaStatus?.reachable) {
      pushToast("warning", "Inicia Ollama primero para poder descargar modelos.");
      return;
    }
    try {
      const res = await api.pullOllamaModel(tag);
      if (res.done && !res.paused && !res.cancelled && !res.error) {
        pushToast("success", `Modelo '${tag}' instalado correctamente.`);
        await refreshDiscovery(true);
      } else if (res.paused) {
        pushToast("info", `Descarga de '${tag}' pausada. Puedes reanudarla cuando quieras.`);
      } else if (res.cancelled) {
        pushToast("info", `Descarga de '${tag}' cancelada.`);
      }
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleRequestInstall = (model: CatalogModel) => {
    const fit = evaluateModelFit(model, ramTotalGb, vramTotalGb);
    if (fit.level === "insufficient" || (fit.level === "tight" && fit.reasons.length > 0)) {
      setPendingWarning({
        tag: model.tag,
        name: model.name,
        sizeGb: model.sizeGb,
        reasons: fit.reasons,
      });
      return;
    }
    void startPullDirect(model.tag);
  };

  const handlePause = async (tag: string) => {
    try {
      await api.pauseOllamaPull(tag);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleCancel = async (tag: string) => {
    try {
      await api.cancelOllamaPull(tag);
      clearOllamaPull(tag);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleDelete = async (tag: string) => {
    setDeletingTag(tag);
    try {
      const msg = await api.deleteOllamaModel(tag);
      setConfirmDeleteTag(null);
      pushToast("success", msg);
      await refreshDiscovery(true);
    } catch (err) {
      pushToast("error", formatShortError(err));
    } finally {
      setDeletingTag(null);
    }
  };

  const activePullList = Object.values(ollamaPulls).filter(
    (p) => !p.done || p.paused || !!p.error
  );

  return (
    <div className="space-y-5 pt-2 border-t border-emerald-500/10">
      {/* Hardware summary */}
      <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-emerald-500/15 bg-obsidian-950/70 px-3.5 py-2.5 text-2xs">
        <div className="flex items-center gap-2 text-mist-300">
          <Cpu className="h-3.5 w-3.5 text-emerald-400 shrink-0" />
          <span>
            Hardware detectado para recomendaciones:{" "}
            <strong className="text-mist-100">
              {ramTotalGb !== null ? `${ramTotalGb.toFixed(0)} GB RAM` : "RAM N/D"}
            </strong>
            {vramTotalGb !== null && (
              <>
                {" · "}
                <strong className="text-emerald-300">
                  {vramTotalGb.toFixed(0)} GB VRAM ({gpuName})
                </strong>
              </>
            )}
          </span>
        </div>
        <span className="text-mist-400">
          Ordenado de menor a mayor exigencia
        </span>
      </div>

      {/* Active / Paused Downloads with Progress Bar */}
      {activePullList.length > 0 && (
        <div className="space-y-2">
          <div className="text-xs font-semibold text-emerald-300">
            Descargas en curso ({activePullList.length})
          </div>
          {activePullList.map((p) => (
            <div
              key={p.model}
              className="rounded-lg border border-emerald-500/25 bg-forest-900/40 p-3 space-y-2"
            >
              <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                <div className="min-w-0">
                  <span className="font-mono font-semibold text-mist-100">{p.model}</span>
                  <span className="ml-2 text-2xs text-mist-300">{p.status}</span>
                </div>
                <div className="flex items-center gap-1.5">
                  {!p.done && (
                    <button
                      type="button"
                      onClick={() => void handlePause(p.model)}
                      className="poma-btn-secondary !py-1 !px-2 !text-2xs"
                      title="Pausar descarga"
                    >
                      <Pause className="h-3 w-3" />
                      Pausar
                    </button>
                  )}
                  {p.paused && (
                    <button
                      type="button"
                      onClick={() => void startPullDirect(p.model)}
                      className="poma-btn-primary !py-1 !px-2 !text-2xs"
                      title="Reanudar descarga desde donde se quedó"
                    >
                      <Play className="h-3 w-3" />
                      Reanudar
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() => void handleCancel(p.model)}
                    className="poma-btn-danger !py-1 !px-2 !text-2xs"
                    title="Cancelar descarga"
                  >
                    <X className="h-3 w-3" />
                    Cancelar
                  </button>
                </div>
              </div>

              <div className="space-y-1">
                <div className="flex items-center justify-between text-2xs text-mist-300">
                  <span>
                    {p.total > 0
                      ? `${formatBytes(p.completed)} / ${formatBytes(p.total)}`
                      : p.error || "Preparando capas..."}
                  </span>
                  <span>{p.percent !== null ? `${p.percent}%` : "..."}</span>
                </div>
                <div className="h-2 w-full overflow-hidden rounded-full bg-obsidian-950 border border-emerald-500/15">
                  <div
                    className={`h-full transition-all duration-200 ${
                      p.paused ? "bg-amber-400" : p.error ? "bg-red-400" : "bg-emerald-400"
                    }`}
                    style={{ width: `${p.percent ?? 15}%` }}
                  />
                </div>
              </div>
            </div>
          ))}
        </div>
      )}

      {/* Installed Models with size + delete */}
      <div className="space-y-2">
        <div className="flex items-center justify-between text-xs font-medium text-mist-300">
          <span>Modelos instalados en tu equipo ({models.length})</span>
          <span className="text-2xs text-mist-400 flex items-center gap-1">
            <HardDrive className="h-3 w-3" />
            Total:{" "}
            {formatBytes(models.reduce((acc, m) => acc + (m.size_bytes ?? 0), 0))}
          </span>
        </div>
        {models.length === 0 ? (
          <p className="text-xs text-mist-500">
            No tienes modelos locales instalados todavía. Elige uno de las recomendaciones o del catálogo inferior.
          </p>
        ) : (
          <div className="divide-y divide-emerald-500/10 rounded-lg border border-emerald-500/10 bg-obsidian-950 overflow-hidden">
            {models.map((m) => (
              <div key={m.id} className="flex flex-wrap items-center justify-between gap-2 px-3.5 py-2.5 text-xs">
                <div className="min-w-0">
                  <div className="font-medium text-mist-100">{m.name}</div>
                  <div className="font-mono text-2xs text-mist-400">
                    {m.id} · Ocupa {formatBytes(m.size_bytes)}
                    {m.loaded ? " · En memoria" : ""}
                  </div>
                </div>
                <div className="flex items-center gap-1.5">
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

                  {confirmDeleteTag === m.id ? (
                    <>
                      <button
                        type="button"
                        disabled={deletingTag === m.id}
                        onClick={() => void handleDelete(m.id)}
                        className="poma-btn-danger !py-1 !px-2 !text-2xs"
                      >
                        {deletingTag === m.id ? "Borrando..." : "Confirmar"}
                      </button>
                      <button
                        type="button"
                        onClick={() => setConfirmDeleteTag(null)}
                        className="poma-btn-secondary !py-1 !px-2 !text-2xs"
                      >
                        No
                      </button>
                    </>
                  ) : (
                    <button
                      type="button"
                      onClick={() => setConfirmDeleteTag(m.id)}
                      className="poma-btn-danger !py-1 !px-2 !text-2xs"
                      title="Eliminar modelo instalado"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  )}
                </div>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Recommended for this PC */}
      <div className="space-y-2">
        <div className="flex items-center gap-1.5 text-xs font-semibold text-emerald-300">
          <Sparkles className="h-3.5 w-3.5" />
          Recomendados según tu ordenador
        </div>
        <div className="grid gap-2.5 sm:grid-cols-2">
          {recommended.map((m) => {
            const installed = isInstalled(m.tag);
            const activePull = ollamaPulls[m.tag];
            const pulling = activePull && !activePull.done;
            return (
              <div
                key={`rec-${m.tag}`}
                className="rounded-lg border border-emerald-500/20 bg-forest-900/25 p-3 flex flex-col justify-between gap-2"
              >
                <div className="space-y-1">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-xs font-semibold text-mist-100">{m.name}</span>
                    <span className="text-[10px] rounded-full bg-emerald-500/15 px-2 py-0.5 text-emerald-300 border border-emerald-500/25">
                      {m.category}
                    </span>
                  </div>
                  <div className="font-mono text-2xs text-mist-400">
                    {m.tag} · ~{m.sizeGb.toFixed(1)} GB · RAM ≥ {m.minRamGb} GB
                  </div>
                  <p className="text-2xs text-mist-300 leading-relaxed">{m.description}</p>
                </div>
                <div className="flex justify-end">
                  {installed ? (
                    <span className="poma-badge bg-emerald-500/15 text-emerald-300 border border-emerald-500/30">
                      <CheckCircle2 className="h-3 w-3" />
                      Instalado
                    </span>
                  ) : (
                    <button
                      type="button"
                      disabled={!nativeReady || !ollamaStatus?.reachable || !!pulling}
                      onClick={() => handleRequestInstall(m)}
                      className="poma-btn-primary !py-1 !px-2.5 !text-2xs"
                    >
                      <Download className="h-3 w-3" />
                      {pulling ? "Descargando..." : "Instalar"}
                    </button>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      </div>

      {/* Search + Category Catalog */}
      <div className="space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="text-xs font-semibold text-mist-100">
            Catálogo de modelos de Ollama ({OLLAMA_CATALOG.length} modelos)
          </div>
          <div className="flex flex-wrap items-center gap-2 flex-1 justify-end min-w-[260px]">
            <div className="relative flex-1 min-w-[200px] max-w-sm">
              <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-mist-400" />
              <input
                type="text"
                value={search}
                onChange={(e) => {
                  setSearch(e.target.value);
                  if (!e.target.value.trim()) {
                    setOnlineResults(null);
                    setOnlineError(null);
                  }
                }}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && search.trim().length >= 2) {
                    void handleSearchOnline();
                  }
                }}
                placeholder="Buscar modelo o tag (ej. Qwen 3:4b)..."
                className="poma-input !pl-8 !py-1.5 text-xs"
              />
            </div>
            <button
              type="button"
              disabled={!nativeReady || searchingOnline}
              onClick={() => void handleSearchOnline()}
              className="poma-btn-secondary !py-1.5 !px-2.5 !text-2xs shrink-0"
              title="Buscar directamente en la biblioteca oficial de ollama.com"
            >
              {searchingOnline ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin text-emerald-400" />
              ) : (
                <Globe className="h-3.5 w-3.5 text-emerald-400" />
              )}
              Buscar online
            </button>
          </div>
        </div>

        {/* Category pills */}
        <div className="flex flex-wrap gap-1.5">
          {(["Todas", ...CATALOG_CATEGORIES] as const).map((cat) => (
            <button
              key={cat}
              type="button"
              onClick={() => setActiveCategory(cat)}
              className={`rounded-full px-2.5 py-1 text-2xs font-medium transition-colors border ${
                activeCategory === cat
                  ? "bg-emerald-500/20 text-emerald-300 border-emerald-500/40"
                  : "bg-obsidian-950 text-mist-400 border-emerald-500/10 hover:text-mist-200"
              }`}
            >
              {cat}
            </button>
          ))}
        </div>

        {/* Online library results */}
        {(onlineError || (onlineResults && onlineResults.length > 0)) && (
          <div className="rounded-lg border border-emerald-500/25 bg-obsidian-950/90 p-3 space-y-2">
            <div className="flex items-center justify-between text-2xs">
              <span className="font-semibold text-emerald-300 flex items-center gap-1.5">
                <Globe className="h-3.5 w-3.5" />
                Resultados en ollama.com/library ({onlineResults?.length ?? 0})
              </span>
              <button
                type="button"
                onClick={() => {
                  setOnlineResults(null);
                  setOnlineError(null);
                }}
                className="text-mist-400 hover:text-mist-200"
              >
                Cerrar
              </button>
            </div>
            {onlineError && (
              <p className="text-2xs text-amber-300">{onlineError}</p>
            )}
            {onlineResults && onlineResults.length > 0 && (
              <div className="max-h-56 overflow-y-auto divide-y divide-emerald-500/10 rounded border border-emerald-500/10">
                {onlineResults.map((om) => {
                  const sizeTags = om.tags.filter((t) => /^\d+(\.\d+)?[bm]$/.test(t));
                  const tagsToShow = sizeTags.length > 0 ? sizeTags.slice(0, 6) : ["latest"];
                  return (
                    <div key={om.slug} className="p-2.5 space-y-1.5 text-xs">
                      <div className="flex items-baseline justify-between gap-2">
                        <span className="font-semibold text-mist-100">{om.name}</span>
                        <span className="font-mono text-2xs text-mist-400">{om.slug}</span>
                      </div>
                      {om.description && (
                        <p className="text-2xs text-mist-400 line-clamp-2">{om.description}</p>
                      )}
                      <div className="flex flex-wrap gap-1.5">
                        {tagsToShow.map((t) => {
                          const fullTag = `${om.slug}:${t}`;
                          const inst = isInstalled(fullTag);
                          return inst ? (
                            <span
                              key={fullTag}
                              className="poma-badge bg-emerald-500/15 text-emerald-300 border border-emerald-500/30 text-[10px]"
                            >
                              {fullTag} · Instalado
                            </span>
                          ) : (
                            <button
                              key={fullTag}
                              type="button"
                              disabled={!nativeReady || !ollamaStatus?.reachable}
                              onClick={() => void startPullDirect(fullTag)}
                              className="poma-btn-secondary !py-0.5 !px-2 !text-[10px] font-mono"
                            >
                              <Download className="h-2.5 w-2.5 text-emerald-400" />
                              {fullTag}
                            </button>
                          );
                        })}
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        )}

        {/* Direct custom tag install if user typed any Ollama model tag */}
        {showCustomInstall && (
          <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-emerald-500/30 bg-forest-900/35 px-3.5 py-2.5 text-xs">
            <div>
              <div className="font-medium text-mist-100">
                Instalar directamente desde Ollama: <code className="text-emerald-300">{customQueryTag}</code>
              </div>
              <div className="text-2xs text-mist-400">
                Puedes instalar cualquier modelo disponible en la biblioteca oficial de Ollama escribiendo su etiqueta exacta.
              </div>
            </div>
            <button
              type="button"
              disabled={!nativeReady || !ollamaStatus?.reachable}
              onClick={() => void startPullDirect(customQueryTag)}
              className="poma-btn-primary !py-1.5 !px-3 !text-2xs shrink-0"
            >
              <Download className="h-3.5 w-3.5" />
              Instalar {customQueryTag}
            </button>
          </div>
        )}

        {/* Catalog rows ordered by demand */}
        <div className="divide-y divide-emerald-500/10 rounded-lg border border-emerald-500/10 bg-obsidian-950 overflow-hidden max-h-[360px] overflow-y-auto">
          {filteredCatalog.map((m) => {
            const installed = isInstalled(m.tag);
            const fit = evaluateModelFit(m, ramTotalGb, vramTotalGb);
            const activePull = ollamaPulls[m.tag];
            const pulling = activePull && !activePull.done;

            return (
              <div
                key={m.tag}
                className="flex flex-wrap items-center justify-between gap-3 px-3.5 py-2.5 text-xs hover:bg-obsidian-900/70"
              >
                <div className="min-w-0 flex-1 space-y-0.5">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-semibold text-mist-100">{m.name}</span>
                    <span className="font-mono text-2xs text-mist-400">{m.tag}</span>
                    <span className="rounded bg-obsidian-850 px-1.5 py-0.5 text-[10px] text-mist-300 border border-emerald-500/10">
                      {m.category}
                    </span>
                    <span className="text-[10px] text-mist-400">
                      Nivel {m.tier}/5
                    </span>
                    {fit.level === "ideal" && (
                      <span className="text-[10px] rounded bg-emerald-500/15 px-1.5 py-0.5 text-emerald-300">
                        Óptimo para tu PC
                      </span>
                    )}
                    {fit.level === "tight" && (
                      <span className="text-[10px] rounded bg-amber-500/15 px-1.5 py-0.5 text-amber-300">
                        Exigente
                      </span>
                    )}
                    {fit.level === "insufficient" && (
                      <span className="text-[10px] rounded bg-red-500/15 px-1.5 py-0.5 text-red-300">
                        Supera tu hardware
                      </span>
                    )}
                  </div>
                  <div className="text-2xs text-mist-400">
                    {m.description} ·{" "}
                    <strong className="text-mist-200">~{m.sizeGb.toFixed(1)} GB</strong> · RAM ≥ {m.minRamGb} GB · VRAM rec. {m.recommendedVramGb} GB
                  </div>
                </div>

                <div className="shrink-0">
                  {installed ? (
                    <span className="poma-badge bg-emerald-500/15 text-emerald-300 border border-emerald-500/30">
                      <CheckCircle2 className="h-3 w-3" />
                      Instalado
                    </span>
                  ) : (
                    <button
                      type="button"
                      disabled={!nativeReady || !ollamaStatus?.reachable || !!pulling}
                      onClick={() => handleRequestInstall(m)}
                      className="poma-btn-secondary !py-1 !px-2.5 !text-2xs"
                    >
                      <Download className="h-3 w-3 text-emerald-400" />
                      {pulling ? "Descargando..." : "Instalar"}
                    </button>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      </div>

      {/* Hardware insufficiency warning modal */}
      {pendingWarning && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4">
          <div className="w-full max-w-md rounded-2xl border border-amber-500/35 bg-obsidian-900 p-5 shadow-2xl space-y-4">
            <div className="flex items-start gap-3">
              <AlertTriangle className="h-5 w-5 text-amber-400 shrink-0 mt-0.5" />
              <div className="space-y-1">
                <h4 className="text-sm font-semibold text-mist-100">
                  Modelo exigente para tu equipo: {pendingWarning.name}
                </h4>
                <p className="text-xs text-mist-300">
                  Tamaño aproximado: <strong>~{pendingWarning.sizeGb.toFixed(1)} GB</strong>. Esto es lo que se queda corto en tu ordenador:
                </p>
              </div>
            </div>

            <ul className="space-y-1.5 rounded-lg border border-amber-500/20 bg-amber-950/20 p-3 text-xs text-amber-200">
              {pendingWarning.reasons.map((r, i) => (
                <li key={i} className="flex items-start gap-2">
                  <span className="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-amber-400" />
                  <span>{r}</span>
                </li>
              ))}
            </ul>

            <div className="flex items-center justify-end gap-2">
              <button
                type="button"
                onClick={() => setPendingWarning(null)}
                className="poma-btn-secondary !text-xs"
              >
                Cancelar
              </button>
              <button
                type="button"
                onClick={() => {
                  const tag = pendingWarning.tag;
                  setPendingWarning(null);
                  void startPullDirect(tag);
                }}
                className="poma-btn-primary !text-xs"
              >
                <Download className="h-3.5 w-3.5" />
                Instalar de todos modos
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
