import { RefreshCw } from "lucide-react";
import type { NavSection } from "../lib/types";
import { useApp } from "../store/appStore";
import { ModelSelector } from "./ModelSelector";

const TITLES: Record<NavSection, { title: string; subtitle: string }> = {
  home: { title: "Centro de control", subtitle: "Estado general de Poma AI y tu equipo" },
  chat: { title: "Chat", subtitle: "Conversación local con streaming y cambio de modelo" },
  files: { title: "Poma Files", subtitle: "Acceso restringido a carpetas autorizadas" },
  system: { title: "Poma System", subtitle: "Monitorización real bajo demanda" },
  optimizer: { title: "Poma Optimizer", subtitle: "Diagnóstico basado en evidencia" },
  automations: { title: "Automatizaciones", subtitle: "Arquitectura preparada para v0.2.0" },
  history: { title: "Historial y Auditoría", subtitle: "Registro de Poma Guardian y copias de seguridad" },
  version: { title: "Versión y Actualizaciones", subtitle: "Versión instalada, comprobación y actualización integrada" },
  settings: { title: "Configuración", subtitle: "Proveedores, permisos, monitorización y datos" },
};

export function TopBar() {
  const { activeSection, discovering, refreshDiscovery, nativeReady } = useApp();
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
