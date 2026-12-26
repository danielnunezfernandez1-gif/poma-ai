import { Play, RefreshCw, Square } from "lucide-react";
import type { NavSection } from "../lib/types";
import { useApp } from "../store/appStore";
import { ModelSelector } from "./ModelSelector";

const TITLES: Record<NavSection, { title: string; subtitle: string }> = {
  home: { title: "Centro de control", subtitle: "Estado general de Poma AI y tu equipo" },
  chat: { title: "Chat", subtitle: "Proyectos, carpetas, modelos independientes y actividad por chat" },
  files: { title: "Poma Guardian", subtitle: "Carpetas, navegadores, perfiles y permisos de seguridad" },
  vigilance: { title: "Poma Vigilance", subtitle: "Detección de picos, patrones de uso/temperatura y diagnóstico" },
  system: { title: "Poma System", subtitle: "Monitorización real, gráficas desplegables y alertas térmicas" },
  ollama: { title: "Modelos", subtitle: "Servicio Ollama, catálogo completo, recomendador y descargas" },
  optimizer: { title: "Poma Optimizer", subtitle: "Diagnóstico basado en evidencia y soluciones autorizadas" },
  automations: { title: "Poma Auto", subtitle: "Automatizaciones multi-día, atajos globales, sonidos y acciones" },
  history: { title: "Historial y Auditoría", subtitle: "Actividad e investigaciones IA, auditoría, diagnósticos y copias" },
  version: { title: "Versión y Actualizaciones", subtitle: "Versión instalada, informes por versión y actualización integrada" },
  settings: { title: "Configuración", subtitle: "Poma Vigilance, cierre de procesos, sonidos, alertas y permisos" },
};

export function TopBar() {
  const {
    activeSection,
    discovering,
    refreshDiscovery,
    nativeReady,
    ollamaStatus,
    startingOllama,
    stoppingOllama,
    startOllama,
    stopOllama,
  } = useApp();
  const meta = TITLES[activeSection];

  return (
    <header className="flex h-[60px] shrink-0 items-center justify-between gap-4 border-b border-emerald-500/10 bg-obsidian-950/90 px-6">
      <div className="min-w-0">
        <h1 className="text-base font-semibold tracking-tight text-mist-100 truncate">
          {meta.title}
        </h1>
        <p className="text-2xs text-mist-400 truncate">{meta.subtitle}</p>
      </div>

      <div className="flex items-center gap-2.5 shrink-0">
        {!nativeReady && (
          <span className="poma-badge bg-amber-500/15 text-amber-300 border border-amber-500/30">
            Vista previa web
          </span>
        )}
        {nativeReady && !ollamaStatus?.reachable && (
          <button
            type="button"
            onClick={() => void startOllama()}
            disabled={startingOllama}
            title="Ejecutar el servicio local de Ollama en segundo plano"
            className="inline-flex items-center gap-1.5 rounded-lg border border-emerald-500/30 bg-emerald-500/15 px-2.5 py-1.5 text-xs font-medium text-emerald-300 transition-colors hover:bg-emerald-500/25 disabled:opacity-50"
          >
            <Play className="h-3.5 w-3.5" />
            {startingOllama ? "Iniciando Ollama..." : "Ejecutar Ollama"}
          </button>
        )}
        {nativeReady && ollamaStatus?.reachable && (
          <button
            type="button"
            onClick={() => void stopOllama()}
            disabled={stoppingOllama}
            title="Cerrar el servicio local de Ollama"
            className="inline-flex items-center gap-1.5 rounded-lg border border-red-500/30 bg-red-500/10 px-2.5 py-1.5 text-xs font-medium text-red-300 transition-colors hover:bg-red-500/20 disabled:opacity-50"
          >
            <Square className="h-3 w-3" />
            {stoppingOllama ? "Cerrando..." : "Cerrar Ollama"}
          </button>
        )}
        <button
          type="button"
          onClick={() => void refreshDiscovery(false)}
          disabled={discovering || !nativeReady}
          title="Comprobar Ollama y actualizar modelos"
          className="flex h-8 w-8 items-center justify-center rounded-lg border border-emerald-500/15 bg-obsidian-850 text-mist-300 transition-colors hover:border-emerald-500/35 hover:text-emerald-300 disabled:opacity-40"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${discovering ? "animate-spin text-emerald-400" : ""}`} />
        </button>
        <ModelSelector />
      </div>
    </header>
  );
}
