import { AlertTriangle, CheckCircle2, Info, Play, ShieldCheck, Wrench } from "lucide-react";
import { useState } from "react";
import { formatShortError } from "../lib/format";
import { api } from "../lib/tauri";
import type { OptimizationFinding, SystemSnapshot } from "../lib/types";
import { useApp } from "../store/appStore";

export function OptimizerView() {
  const { pushToast, nativeReady, confirmWithGuardian } = useApp();
  const [snap, setSnap] = useState<SystemSnapshot | null>(null);
  const [findings, setFindings] = useState<OptimizationFinding[]>([]);
  const [running, setRunning] = useState(false);
  const [fixingId, setFixingId] = useState<string | null>(null);

  const runAnalysis = async () => {
    if (!nativeReady) return;
    setRunning(true);
    try {
      const [s, f] = await api.runOptimizerAnalysis();
      setSnap(s);
      setFindings(f);
      pushToast("info", `Diagnóstico completado · ${f.length} hallazgo(s)`);
    } catch (err) {
      pushToast("error", formatShortError(err));
    } finally {
      setRunning(false);
    }
  };

  const handleAuthorizeAndFix = async (finding: OptimizationFinding) => {
    if (!finding.fix_action) return;
    setFixingId(finding.id);
    try {
      const auth = await api.requestOptimizerFix(
        finding.fix_action.action_id,
        finding.fix_action.target
      );
      const approved = await confirmWithGuardian(auth);
      if (!approved) return;

      const res = await api.executeOptimizerFix(
        auth.id,
        finding.fix_action.action_id,
        finding.fix_action.target
      );
      pushToast("success", res.summary);
      // Re-run diagnosis to reflect improved state
      await runAnalysis();
    } catch (err) {
      pushToast("error", formatShortError(err));
    } finally {
      setFixingId(null);
    }
  };

  const confirmed = findings.filter((f) => f.category === "confirmed");
  const possible = findings.filter((f) => f.category === "possible");
  const general = findings.filter((f) => f.category === "general");

  const renderGroup = (
    title: string,
    items: OptimizationFinding[],
    badgeCls: string,
    icon: JSX.Element
  ) => (
    <section className="space-y-3">
      <div className="flex items-center gap-2 text-sm font-semibold text-mist-100">
        {icon}
        <span>{title}</span>
        <span className={`poma-badge ${badgeCls}`}>{items.length}</span>
      </div>
      {items.length === 0 ? (
        <div className="poma-panel p-4 text-xs text-mist-500">
          Sin hallazgos en esta categoría.
        </div>
      ) : (
        <div className="space-y-3">
          {items.map((f) => (
            <article key={f.id} className="poma-panel p-5 space-y-3">
              <div className="flex flex-wrap items-start justify-between gap-2">
                <div>
                  <h3 className="text-sm font-semibold text-mist-100">{f.title}</h3>
                  <p className="text-xs text-mist-300 mt-0.5">{f.diagnosis}</p>
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  <span className="poma-badge bg-obsidian-800 text-mist-300 border border-emerald-500/15">
                    {f.reversible ? "Reversible" : "Irreversible"}
                  </span>
                  {f.requires_authorization && (
                    <span className="poma-badge bg-emerald-500/10 text-emerald-300 border border-emerald-500/25">
                      <ShieldCheck className="h-3 w-3" />
                      Requiere autorización
                    </span>
                  )}
                </div>
              </div>

              <div className="grid grid-cols-1 gap-2.5 text-xs md:grid-cols-2">
                <div className="rounded-lg bg-obsidian-950/70 p-3 border border-emerald-500/10">
                  <div className="text-2xs uppercase tracking-wider text-mist-500 mb-1">Evidencia</div>
                  <div className="text-mist-200">{f.evidence}</div>
                </div>
                <div className="rounded-lg bg-obsidian-950/70 p-3 border border-emerald-500/10">
                  <div className="text-2xs uppercase tracking-wider text-mist-500 mb-1">Cambio propuesto</div>
                  <div className="text-mist-200">{f.proposed_change}</div>
                </div>
                <div className="rounded-lg bg-obsidian-950/70 p-3 border border-emerald-500/10">
                  <div className="text-2xs uppercase tracking-wider text-mist-500 mb-1">Beneficio esperado</div>
                  <div className="text-emerald-200">{f.expected_benefit}</div>
                </div>
                <div className="rounded-lg bg-obsidian-950/70 p-3 border border-emerald-500/10">
                  <div className="text-2xs uppercase tracking-wider text-mist-500 mb-1">Riesgos</div>
                  <div className="text-amber-200/90">{f.risks}</div>
                </div>
              </div>

              {f.fix_action && (
                <div className="flex flex-wrap items-center justify-between gap-3 pt-2 border-t border-emerald-500/10">
                  <span className="text-xs text-mist-400">{f.fix_action.description}</span>
                  <button
                    type="button"
                    onClick={() => void handleAuthorizeAndFix(f)}
                    disabled={fixingId === f.id || !nativeReady}
                    className="poma-btn-primary !py-1.5 !text-xs shrink-0"
                  >
                    <Wrench className="h-3.5 w-3.5" />
                    {fixingId === f.id ? "Ejecutando..." : f.fix_action.label}
                  </button>
                </div>
              )}
            </article>
          ))}
        </div>
      )}
    </section>
  );

  return (
    <div className="mx-auto max-w-5xl space-y-6">
      <div className="poma-panel p-5 flex flex-wrap items-center justify-between gap-4">
        <div className="space-y-1">
          <h2 className="text-base font-semibold text-mist-100">Diagnóstico y soluciones autorizadas</h2>
          <p className="text-xs text-mist-400">
            Analiza CPU, memoria, almacenamiento, GPU y arranque con datos reales. Nunca aplica cambios sin tu confirmación en Poma Guardian.
          </p>
        </div>
        <button
          type="button"
          onClick={() => void runAnalysis()}
          disabled={running || !nativeReady}
          className="poma-btn-primary"
        >
          <Play className="h-4 w-4" />
          {running ? "Analizando equipo..." : "Ejecutar diagnóstico"}
        </button>
      </div>

      {!snap ? (
        <div className="poma-panel p-10 text-center space-y-2">
          <CheckCircle2 className="h-8 w-8 text-emerald-400 mx-auto" />
          <div className="text-sm font-medium text-mist-200">Listo para analizar bajo demanda</div>
          <p className="text-xs text-mist-400">
            Pulsa «Ejecutar diagnóstico» para inspeccionar el estado real de tu equipo y autorizar soluciones seguras.
          </p>
        </div>
      ) : (
        <div className="space-y-6">
          {renderGroup(
            "Problemas confirmados",
            confirmed,
            "bg-red-500/15 text-red-300 border border-red-500/30",
            <AlertTriangle className="h-4 w-4 text-red-400" />
          )}
          {renderGroup(
            "Posibles problemas",
            possible,
            "bg-amber-500/15 text-amber-300 border border-amber-500/30",
            <AlertTriangle className="h-4 w-4 text-amber-400" />
          )}
          {renderGroup(
            "Recomendaciones generales",
            general,
            "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30",
            <Info className="h-4 w-4 text-emerald-400" />
          )}
        </div>
      )}
    </div>
  );
}
