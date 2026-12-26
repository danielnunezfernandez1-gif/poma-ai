import {
  Activity,
  ArrowUpCircle,
  FolderLock,
  History,
  Home,
  MessageSquare,
  Settings,
  ShieldCheck,
  Sparkles,
  Workflow,
} from "lucide-react";
import type { NavSection } from "../lib/types";
import { useApp } from "../store/appStore";

interface NavItem {
  id: NavSection;
  label: string;
  icon: typeof Home;
}

const PRIMARY_ITEMS: NavItem[] = [
  { id: "home", label: "Inicio", icon: Home },
  { id: "chat", label: "Chat", icon: MessageSquare },
  { id: "files", label: "Archivos", icon: FolderLock },
  { id: "system", label: "Sistema", icon: Activity },
  { id: "optimizer", label: "Optimización", icon: Sparkles },
  { id: "automations", label: "Automatizaciones", icon: Workflow },
  { id: "history", label: "Historial", icon: History },
];

export function Sidebar() {
  const { activeSection, setActiveSection, ollamaStatus } = useApp();

  return (
    <aside className="flex h-full w-[228px] shrink-0 flex-col border-r border-emerald-500/10 bg-obsidian-900 select-none">
      {/* Brand header */}
      <div className="flex items-center gap-3 px-4 py-4 border-b border-emerald-500/10">
        <img
          src="/poma-logo.svg"
          alt="Poma AI"
          className="h-8 w-8 rounded-lg shrink-0"
        />
        <div className="min-w-0">
          <div className="text-sm font-semibold tracking-tight text-mist-100 leading-tight">
            Poma AI
          </div>
          <div className="text-2xs text-mist-400 tracking-wide uppercase">
            v0.1.0 · Control Local
          </div>
        </div>
      </div>

      {/* Navigation */}
      <nav aria-label="Navegación principal" className="flex-1 overflow-y-auto px-2.5 py-3 space-y-0.5">
        {PRIMARY_ITEMS.map(({ id, label, icon: Icon }) => {
          const active = activeSection === id;
          return (
            <button
              key={id}
              id={`nav-${id}`}
              type="button"
              onClick={() => setActiveSection(id)}
              className={`group flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-sm font-medium transition-colors ${
                active
                  ? "bg-forest-800/80 text-emerald-300"
                  : "text-mist-300 hover:bg-obsidian-800 hover:text-mist-100"
              }`}
            >
              <Icon
                className={`h-4 w-4 shrink-0 transition-colors ${
                  active ? "text-emerald-400" : "text-mist-400 group-hover:text-mist-200"
                }`}
              />
              <span className="truncate">{label}</span>
              {active && (
                <span className="ml-auto h-1.5 w-1.5 rounded-full bg-emerald-400" />
              )}
            </button>
          );
        })}
      </nav>

      {/* Bottom Version, Settings & Status */}
      <div className="border-t border-emerald-500/10 p-2.5 space-y-1.5">
        <button
          id="nav-version"
          type="button"
          onClick={() => setActiveSection("version")}
          className={`flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-sm font-medium transition-colors ${
            activeSection === "version"
              ? "bg-forest-800/80 text-emerald-300"
              : "text-mist-300 hover:bg-obsidian-800 hover:text-mist-100"
          }`}
        >
          <ArrowUpCircle
            className={`h-4 w-4 shrink-0 ${
              activeSection === "version" ? "text-emerald-400" : "text-mist-400"
            }`}
          />
          <span>Versión</span>
          {activeSection === "version" && (
            <span className="ml-auto h-1.5 w-1.5 rounded-full bg-emerald-400" />
          )}
        </button>

        <button
          id="nav-settings"
          type="button"
          onClick={() => setActiveSection("settings")}
          className={`flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-sm font-medium transition-colors ${
            activeSection === "settings"
              ? "bg-forest-800/80 text-emerald-300"
              : "text-mist-300 hover:bg-obsidian-800 hover:text-mist-100"
          }`}
        >
          <Settings className="h-4 w-4 shrink-0 text-mist-400" />
          <span>Configuración</span>
        </button>

        <div className="rounded-lg bg-obsidian-950/80 px-3 py-2.5 border border-emerald-500/10 space-y-1.5">
          <div className="flex items-center justify-between text-2xs">
            <span className="flex items-center gap-1.5 text-mist-400">
              <ShieldCheck className="h-3.5 w-3.5 text-emerald-400" />
              Guardian
            </span>
            <span className="text-emerald-300 font-medium">Activo</span>
          </div>
          <div className="flex items-center justify-between text-2xs">
            <span className="text-mist-400">Ollama</span>
            <span
              className={`flex items-center gap-1.5 font-medium ${
                ollamaStatus?.reachable ? "text-emerald-300" : "text-mist-400"
              }`}
            >
              <span
                className={`h-1.5 w-1.5 rounded-full ${
                  ollamaStatus?.reachable ? "bg-emerald-400" : "bg-amber-400/80"
                }`}
              />
              {ollamaStatus?.reachable ? "Conectado" : "Sin conexión"}
            </span>
          </div>
        </div>
      </div>
    </aside>
  );
}
