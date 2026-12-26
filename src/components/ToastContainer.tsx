import { AlertTriangle, CheckCircle2, Info, X, XCircle } from "lucide-react";
import { useApp } from "../store/appStore";

export function ToastContainer() {
  const { toasts, dismissToast } = useApp();
  if (toasts.length === 0) return null;

  return (
    <div className="fixed bottom-4 right-4 z-50 flex flex-col gap-2 max-w-sm w-full pointer-events-none">
      {toasts.map((t) => {
        const icon =
          t.tone === "success" ? (
            <CheckCircle2 className="h-4 w-4 text-emerald-400 shrink-0" />
          ) : t.tone === "error" ? (
            <XCircle className="h-4 w-4 text-red-400 shrink-0" />
          ) : t.tone === "warning" ? (
            <AlertTriangle className="h-4 w-4 text-amber-400 shrink-0" />
          ) : (
            <Info className="h-4 w-4 text-mist-300 shrink-0" />
          );
        const border =
          t.tone === "error"
            ? "border-red-500/35"
            : t.tone === "warning"
            ? "border-amber-500/35"
            : "border-emerald-500/25";
        return (
          <div
            key={t.id}
            className={`pointer-events-auto flex items-start gap-2.5 rounded-lg border ${border} bg-obsidian-850 px-3.5 py-2.5 text-xs text-mist-100 shadow-xl`}
          >
            {icon}
            <span className="flex-1 leading-relaxed">{t.message}</span>
            <button
              type="button"
              onClick={() => dismissToast(t.id)}
              className="text-mist-400 hover:text-mist-100"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        );
      })}
    </div>
  );
}
