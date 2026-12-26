import {
  Activity,
  ArrowUpCircle,
  Cpu,
  Eye,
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

const BASE_ITEMS: NavItem[] = [
  { id: "home", label: "Inicio", icon: Home },
  { id: "chat", label: "Chat", icon: MessageSquare },
  { id: "files", label: "Poma Guardian", icon: ShieldCheck },
  { id: "optimizer", label: "Poma Optimizer", icon: Sparkles },
  { id: "automations", label: "Poma Auto", icon: Workflow },
  { id: "system", label: "Sistema", icon: Activity },
  { id: "ollama", label: "Modelos", icon: Cpu },
  { id: "history", label: "Historial", icon: History },
];

export function Sidebar() {
  const {
    activeSection,
    setActiveSection,
    ollamaStatus,
    overview,
    systemAlerts,
    pendingFolderRequests,
    pendingBrowserRequests,
    activeGenerations,
    vigilanceEnabled,
  } = useApp();

  const hasAlerts = systemAlerts.length > 0;
  const activeGenCount = Object.keys(activeGenerations).length;
  const guardianPendingTotal = pendingFolderRequests.length + pendingBrowserRequests.length;

  const navItems: NavItem[] = vigilanceEnabled
    ? [
        BASE_ITEMS[0],
        BASE_ITEMS[1],
        BASE_ITEMS[2],
        { id: "vigilance", label: "Poma Vigilance", icon: Eye },
        ...BASE_ITEMS.slice(3),
      ]
    : BASE_ITEMS;

  return (
    <aside className="flex h-full w-[228px] shrink-0 flex-col border-r border-emerald-500/10 bg-obsidian-900 select-none">
      {/* Brand header */}
      <div className="flex items-center gap-3 px-4 py-4 border-b border-emerald-500/10">
        <img
          src="/poma-logo.png"
          alt="Poma AI"
          className="h-8 w-8 rounded-lg shrink-0 object-cover"
        />
        <div className="min-w-0">
          <div className="text-sm font-semibold tracking-tight text-mist-100 leading-tight">
            Poma AI
          </div>
          <div className="text-2xs text-mist-400 tracking-wide uppercase">
            v{overview?.version ?? "0.5.0"} · Control Local
          </div>
        </div>
      </div>

      {/* Navigation */}
      <nav aria-label="Navegación principal" className="flex-1 overflow-y-auto px-2.5 py-3 space-y-0.5">
        {navItems.map(({ id, label, icon: Icon }) => {
          const active = activeSection === id;
          const isSystemAlert = (id === "system" || id === "vigilance") && hasAlerts;
          const isGuardianPending = id === "files" && guardianPendingTotal > 0;
          const isChatWorking = id === "chat" && activeGenCount > 0;

          return (
            <button
              key={id}
              id={`nav-${id}`}
              type="button"
              onClick={() => setActiveSection(id)}
              className={`group flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-sm font-medium transition-colors ${
                active
                  ? "bg-forest-800/80 text-emerald-300"
                  : isSystemAlert
                    ? "bg-red-950/40 text-red-200 hover:bg-red-950/60"
                    : "text-mist-300 hover:bg-obsidian-800 hover:text-mist-100"
              }`}
            >
              <Icon
                className={`h-4 w-4 shrink-0 transition-colors ${
                  isSystemAlert
                    ? "text-red-400 animate-pulse"
                    : active
                      ? "text-emerald-400"
                      : "text-mist-400 group-hover:text-mist-200"
                }`}
              />
              <span className="truncate">{label}</span>

              {isSystemAlert && (
                <span
                  className="ml-auto relative flex h-2.5 w-2.5 shrink-0"
                  title={`${systemAlerts.length} alerta(s) activa(s) de hardware`}
                >
                  <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-red-400 opacity-80" />
                  <span className="relative inline-flex h-2.5 w-2.5 rounded-full bg-red-500" />
                </span>
              )}

              {!isSystemAlert && isGuardianPending && (
                <span className="ml-auto rounded-full bg-amber-500/20 px-1.5 py-0.5 text-2xs font-semibold text-amber-300 border border-amber-500/40">
                  {guardianPendingTotal}
                </span>
              )}

              {!isSystemAlert && !isGuardianPending && isChatWorking && (
                <span
                  className="ml-auto relative flex h-2 w-2 shrink-0"
                  title="IA trabajando en segundo plano"
                >
                  <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-emerald-400 opacity-75" />
                  <span className="relative inline-flex h-2 w-2 rounded-full bg-emerald-400" />
                </span>
              )}

              {!isSystemAlert && !isGuardianPending && !isChatWorking && active && (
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
