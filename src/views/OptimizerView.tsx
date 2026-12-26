import { AlertTriangle, CheckCircle2, Info, PlayCircle, ShieldCheck } from "lucide-react";
import { useState } from "react";
import { formatShortError } from "../lib/format";
import { api } from "../lib/tauri";
import type { OptimizationFinding } from "../lib/types";
import { useApp } from "../store/appStore";

export function OptimizerView() {
  const { nativeReady, pushToast } = useApp();
  const [findings, setFindings] = useState<OptimizationFinding[]>([]);
  const [running, setRunning] = useState(false);
  const [hasRun, setHasRun] = useState(false);

  const runAnalysis = async () => {
    if (!nativeReady) {
      pushToast("warning", "Requiere la aplicación nativa Poma AI.");
      return;
    }
    setRunning(true);
    try {
      const [, list] = await api.runOptimizerAnalysis();
      setFindings(list);
      setHasRun(true);
      pushToast("success", `Análisis completado: ${list.length} observación(es).`);
    } catch (err) {
      pushToast("error", formatShortError(err));
    } finally {
      setRunning(false);
    }
  };

  const renderCategory = (
    cat: OptimizationFinding["category"],
    title: string,
    subtitle: string,
    icon: typeof AlertTriangle,
    badgeClass: string
  ) => {
    const items = findings.filter((f) => f.category === cat);
    const Icon = icon;
    return (
      <section className="space-y-3">
        <div className="flex items-center gap-2">
          <Icon className="h-4 w-4 text-emerald-400" />
          <h3 className="text-sm font-semibold text-mist-100">{title}</h3>
          <span className="text-2xs text-mist-400">· {subtitle}</span>
          <span className={`ml-auto poma-badge ${badgeClass}`}>{items.length}</span>
        </div>

        {items.length === 0 ? (
          <div className="poma-panel p-4 text-xs text-mist-500">
            No se encontraron elementos en esta categoría durante el último análisis.
          </div>
        ) : (
          <div className="space-y-3">
            {items.map((f) => (
              <div key={f.id} className="poma-panel p-4 space-y-3">
                <div className="flex flex-wrap items-start justify-between gap-2">
                  <div>
                    <h4 className="text-sm font-semibold text-mist-100">{f.title}</h4>
                    <p className="text-xs text-mist-300 mt-0.5">{f.diagnosis}</p>
                  </div>
                  <div className="flex items-center gap-1.5 text-[10px]">
                    <span className="rounded bg-obsidian-950 px-2 py-0.5 text-mist-300 border border-emerald-500/15 uppercase">
                      {f.severity}
                    </span>
                    <span className="rounded bg-forest-900 px-2 py-0.5 text-emerald-300 border border-emerald-500/20">
                      {f.reversible ? "Reversible" : "Requiere cautela"}
                    </span>
                  </div>
                </div>

                <div className="grid gap-2.5 md:grid-cols-2 text-xs">
                  <div className="rounded-lg bg-obsidian-950 p-3 border border-emerald-500/10">
                    <div className="text-2xs text-mist-400 uppercase">Evidencia</div>
                    <div className="mt-1 text-mist-200">{f.evidence}</div>
                  </div>
                  <div className="rounded-lg bg-obsidian-950 p-3 border border-emerald-500/10">
                    <div className="text-2xs text-mist-400 uppercase">Cambio propuesto</div>
                    <div className="mt-1 text-mist-200">{f.proposed_change}</div>
                  </div>
                  <div className="rounded-lg bg-obsidian-950 p-3 border border-emerald-500/10">
                    <div className="text-2xs text-emerald-400 uppercase">Beneficio esperado</div>
                    <div className="mt-1 text-mist-200">{f.expected_benefit}</div>
                  </div>
                  <div className="rounded-lg bg-obsidian-950 p-3 border border-emerald-500/10">
                    <div className="text-2xs text-amber-400 uppercase">Riesgos</div>
                    <div className="mt-1 text-mist-200">{f.risks}</div>
                  </div>
                </div>

                <div className="flex items-center justify-between pt-1 text-2xs text-mist-400">
                  <span className="flex items-center gap-1.5">
                    <ShieldCheck className="h-3.5 w-3.5 text-emerald-400" />
                    {f.requires_authorization
                      ? "Requiere autorización explícita antes de aplicar cualquier acción."
                      : "Recomendación informativa de bajo riesgo."}
                  </span>
                  <span className="text-mist-500">Sin aplicación automática</span>
                </div>
              </div>
            ))}
          </div>
        )}
      </section>
    );
  };

  return (
    <div className="space-y-6 max-w-5xl mx-auto">
      <div className="poma-panel p-5 flex flex-col sm:flex-row sm:items-center sm:justify-between gap-4">
        <div className="space-y-1">
          <h2 className="text-base font-semibold text-mist-100">Diagnóstico inteligente del equipo</h2>
          <p className="text-xs text-mist-400 max-w-2xl">
            Analiza CPU, memoria, almacenamiento, GPU y arranque con datos reales. Poma Optimizer
            nunca modifica servicios ni el registro de Windows automáticamente.
          </p>
        </div>
        <button
          type="button"
          disabled={running || !nativeReady}
          onClick={() => void runAnalysis()}
          className="poma-btn-primary shrink-0"
        >
          <PlayCircle className="h-4 w-4" />
          {running ? "Analizando..." : "Ejecutar diagnóstico"}
        </button>
      </div>

      {!hasRun ? (
        <div className="poma-panel p-10 text-center space-y-2">
          <CheckCircle2 className="h-8 w-8 text-emerald-500/70 mx-auto" />
          <p className="text-sm text-mist-200 font-medium">Listo para analizar bajo demanda</p>
          <p className="text-xs text-mist-400">
            Pulsa «Ejecutar diagnóstico» para inspeccionar el estado real de tu equipo en este instante.
          </p>
        </div>
      ) : (
        <div className="space-y-6">
          {renderCategory(
            "confirmed",
            "Problemas confirmados",
            "Respaldados por métricas actuales",
            AlertTriangle,
            "bg-red-500/15 text-red-300 border border-red-500/30"
          )}
          {renderCategory(
            "possible",
            "Posibles problemas",
            "Conviene vigilar según tu carga de trabajo",
            Info,
            "bg-amber-500/15 text-amber-300 border border-amber-500/30"
          )}
          {renderCategory(
            "general",
            "Recomendaciones generales",
            "Buenas prácticas de eficiencia",
            CheckCircle2,
            "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
          )}
        </div>
      )}
    </div>
  );
}
