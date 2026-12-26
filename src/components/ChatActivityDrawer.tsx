import {
  Activity,
  Globe,
  Puzzle,
  RefreshCw,
  Search,
  ShieldCheck,
  Wrench,
  X,
} from "lucide-react";
import { formatDateTime } from "../lib/format";
import type { ChatActivityEvent } from "../lib/types";

interface Props {
  open: boolean;
  onClose: () => void;
  events: ChatActivityEvent[];
  onRefresh: () => void;
}

function kindMeta(kind: string) {
  switch (kind) {
    case "web_search":
      return { label: "Búsqueda web", icon: Search, color: "text-cyan-300" };
    case "web_fetch":
      return { label: "Página web", icon: Globe, color: "text-sky-300" };
    case "browser_action":
      return { label: "Navegador", icon: Globe, color: "text-emerald-300" };
    case "extension":
      return { label: "Extensión", icon: Puzzle, color: "text-purple-300" };
    case "guardian":
      return { label: "Poma Guardian", icon: ShieldCheck, color: "text-amber-300" };
    default:
      return { label: "Herramienta", icon: Wrench, color: "text-emerald-400" };
  }
}

export function ChatActivityDrawer({ open, onClose, events, onRefresh }: Props) {
  if (!open) return null;

  return (
    <aside className="flex w-80 shrink-0 flex-col poma-panel overflow-hidden">
      <div className="flex items-center justify-between border-b border-emerald-500/10 bg-obsidian-950/70 px-3.5 py-2.5">
        <div className="flex items-center gap-2 text-xs font-semibold text-mist-100">
          <Activity className="h-3.5 w-3.5 text-emerald-400" />
          Actividad de este chat ({events.length})
        </div>
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={onRefresh}
            title="Actualizar actividad"
            className="rounded p-1 text-mist-400 hover:bg-obsidian-800 hover:text-emerald-300"
          >
            <RefreshCw className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={onClose}
            title="Cerrar panel"
            className="rounded p-1 text-mist-400 hover:bg-obsidian-800 hover:text-mist-100"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      <div className="flex-1 overflow-y-auto p-3 space-y-2.5">
        {events.length === 0 ? (
          <div className="py-10 text-center text-xs text-mist-500">
            Aquí aparecerá cada proceso, búsqueda en Internet, página visitada, acción en navegador y operación de Poma Guardian realizada en este chat.
          </div>
        ) : (
          events.map((ev) => {
            const meta = kindMeta(ev.kind);
            const Icon = meta.icon;
            const statusCls =
              ev.status === "executed"
                ? "bg-emerald-500/15 text-emerald-300"
                : ev.status === "pending"
                  ? "bg-amber-500/15 text-amber-300"
                  : ev.status === "denied" || ev.status === "error"
                    ? "bg-red-500/15 text-red-300"
                    : "bg-obsidian-800 text-mist-300";
            return (
              <div
                key={ev.id}
                className="rounded-lg border border-emerald-500/10 bg-obsidian-950/80 p-2.5 space-y-1"
              >
                <div className="flex items-center justify-between gap-2">
                  <span className={`inline-flex items-center gap-1.5 text-[11px] font-medium ${meta.color}`}>
                    <Icon className="h-3 w-3 shrink-0" />
                    {meta.label}
                  </span>
                  <span className={`rounded px-1.5 py-0.5 text-[10px] ${statusCls}`}>
                    {ev.status}
                  </span>
                </div>
                <div className="text-xs font-medium text-mist-100 break-words">{ev.title}</div>
                {ev.target && (
                  <div className="font-mono text-[10px] text-emerald-300/80 truncate" title={ev.target}>
                    {ev.target}
                  </div>
                )}
                {ev.detail && (
                  <div className="text-[11px] text-mist-400 line-clamp-3 break-words">
                    {ev.detail}
                  </div>
                )}
                <div className="flex items-center justify-between text-[10px] text-mist-500 pt-0.5">
                  <span>{formatDateTime(ev.created_at)}</span>
                  {ev.duration_ms != null && <span>{ev.duration_ms} ms</span>}
                </div>
              </div>
            );
          })
        )}
      </div>
    </aside>
  );
}
