import { AlertTriangle, ShieldAlert, ShieldCheck, X } from "lucide-react";
import { useEffect, useState } from "react";
import { useApp } from "../store/appStore";

export function GuardianModal() {
  const { guardianPrompt, resolveGuardianPrompt } = useApp();
  const [confirmChecked, setConfirmChecked] = useState(false);
  const [rememberFolder, setRememberFolder] = useState(true);

  useEffect(() => {
    setConfirmChecked(false);
    setRememberFolder(Boolean(guardianPrompt?.auth.allow_session_remember));
  }, [guardianPrompt?.auth.id, guardianPrompt?.auth.allow_session_remember]);

  if (!guardianPrompt) return null;
  const { auth } = guardianPrompt;
  const isHighRisk = auth.requires_enhanced_confirm;
  const canRemember = !isHighRisk && Boolean(auth.allow_session_remember);

  const riskBadge =
    auth.risk_level === "critical" || auth.risk_level === "high"
      ? "bg-red-500/15 text-red-300 border border-red-500/35"
      : auth.risk_level === "medium"
      ? "bg-amber-500/15 text-amber-300 border border-amber-500/35"
      : "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30";

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="guardian-modal-title"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm"
    >
      <div className="w-full max-w-2xl rounded-xl border border-emerald-500/25 bg-obsidian-900 shadow-2xl overflow-hidden flex flex-col max-h-[88vh]">
        <div className="flex items-center justify-between border-b border-emerald-500/15 bg-obsidian-850 px-5 py-3.5">
          <div className="flex items-center gap-2.5">
            {isHighRisk ? (
              <ShieldAlert className="h-5 w-5 text-red-400" />
            ) : (
              <ShieldCheck className="h-5 w-5 text-emerald-400" />
            )}
            <div>
              <h2 id="guardian-modal-title" className="text-sm font-semibold text-mist-100">
                Autorización de Poma Guardian
              </h2>
              <p className="text-2xs text-mist-400">
                Revisa los parámetros exactos antes de permitir la ejecución
              </p>
            </div>
          </div>
          <div className="flex items-center gap-2">
            <span className={`poma-badge uppercase text-[10px] ${riskBadge}`}>
              Riesgo: {auth.risk_level}
            </span>
            <button
              type="button"
              onClick={() => void resolveGuardianPrompt(false)}
              className="rounded-lg p-1 text-mist-400 hover:bg-obsidian-800 hover:text-mist-100"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
        </div>

        <div className="flex-1 overflow-y-auto p-5 space-y-4">
          <div className="space-y-1">
            <div className="text-xs font-medium text-mist-400">Operación solicitada</div>
            <div className="text-sm font-semibold text-mist-100">{auth.summary}</div>
          </div>

          <div className="grid gap-3 sm:grid-cols-2">
            <div className="rounded-lg bg-obsidian-950 border border-emerald-500/10 p-3">
              <div className="text-2xs text-mist-400 uppercase tracking-wide">Herramienta / Acción</div>
              <div className="mt-1 font-mono text-xs text-emerald-300">
                {auth.tool} · {auth.action}
              </div>
            </div>
            <div className="rounded-lg bg-obsidian-950 border border-emerald-500/10 p-3">
              <div className="text-2xs text-mist-400 uppercase tracking-wide">Huella SHA-256</div>
              <div className="mt-1 font-mono text-2xs text-mist-300 truncate" title={auth.operation_hash}>
                {auth.operation_hash.slice(0, 24)}…
              </div>
            </div>
          </div>

          <div className="rounded-lg bg-obsidian-950 border border-emerald-500/10 p-3">
            <div className="text-2xs text-mist-400 uppercase tracking-wide">Ruta exacta</div>
            <div className="mt-1 font-mono text-xs text-mist-100 break-all">{auth.target_path}</div>
          </div>

          {auth.consequences.length > 0 && (
            <div className="space-y-1.5">
              <div className="text-xs font-medium text-mist-300">Consecuencias</div>
              <ul className="space-y-1">
                {auth.consequences.map((c, idx) => (
                  <li key={idx} className="flex items-start gap-2 text-xs text-mist-300">
                    <AlertTriangle className="h-3.5 w-3.5 shrink-0 text-amber-400 mt-0.5" />
                    <span>{c}</span>
                  </li>
                ))}
              </ul>
            </div>
          )}

          {auth.screenshot_base64 && (
            <div className="space-y-1.5">
              <div className="text-xs font-medium text-mist-300">Vista previa visual del navegador</div>
              <div className="overflow-hidden rounded-lg border border-emerald-500/20 bg-obsidian-950">
                <img
                  src={`data:image/png;base64,${auth.screenshot_base64}`}
                  alt="Vista previa de la acción en navegador"
                  className="max-h-60 w-full object-contain"
                />
              </div>
            </div>
          )}

          {auth.diff_preview && auth.diff_preview.trim().length > 0 && (
            <div className="space-y-1.5">
              <div className="text-xs font-medium text-mist-300">Vista previa de cambios / archivos</div>
              <pre className="max-h-56 overflow-auto rounded-lg border border-emerald-500/15 bg-obsidian-950 p-3 font-mono text-[11px] leading-relaxed">
                {auth.diff_preview.split("\n").map((line, i) => {
                  const cls = line.startsWith("+") && !line.startsWith("+++")
                    ? "text-emerald-300 bg-emerald-500/10 block px-1 -mx-1"
                    : line.startsWith("-") && !line.startsWith("---")
                    ? "text-red-300 bg-red-500/10 block px-1 -mx-1"
                    : line.startsWith("@@")
                    ? "text-mist-400 block"
                    : "text-mist-300 block";
                  return (
                    <span key={i} className={cls}>
                      {line || " "}
                    </span>
                  );
                })}
              </pre>
            </div>
          )}

          {canRemember && (
            <label className="flex items-start gap-2.5 rounded-lg border border-emerald-500/20 bg-emerald-950/20 p-3 cursor-pointer">
              <input
                type="checkbox"
                checked={rememberFolder}
                onChange={(e) => setRememberFolder(e.target.checked)}
                className="mt-0.5 accent-emerald-500"
              />
              <span className="text-xs text-emerald-200">
                Recordar autorización para esta carpeta durante 15 min (evita confirmaciones repetidas por archivo; nunca aplica a eliminaciones).
              </span>
            </label>
          )}

          {isHighRisk && (
            <label className="flex items-start gap-2.5 rounded-lg border border-red-500/30 bg-red-950/30 p-3 cursor-pointer">
              <input
                type="checkbox"
                checked={confirmChecked}
                onChange={(e) => setConfirmChecked(e.target.checked)}
                className="mt-0.5 accent-emerald-500"
              />
              <span className="text-xs text-red-200">
                Confirmo explícitamente que he revisado la ruta exacta y entiendo que esta es una
                operación destructiva o de riesgo elevado.
              </span>
            </label>
          )}
        </div>

        <div className="flex items-center justify-between border-t border-emerald-500/15 bg-obsidian-850 px-5 py-3">
          <span className="text-2xs text-mist-500">
            Autorización única · expira si cambian los parámetros
          </span>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => void resolveGuardianPrompt(false)}
              className="poma-btn-secondary"
            >
              Denegar
            </button>
            <button
              type="button"
              disabled={isHighRisk && !confirmChecked}
              onClick={() => void resolveGuardianPrompt(true, canRemember && rememberFolder)}
              className={isHighRisk ? "poma-btn-danger" : "poma-btn-primary"}
            >
              {isHighRisk ? "Autorizar operación" : "Aprobar y ejecutar"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
