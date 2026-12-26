import { ShieldCheck, Workflow } from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../lib/tauri";
import type { AutomationCapabilityInfo } from "../lib/types";
import { useApp } from "../store/appStore";

export function AutomationsView() {
  const { nativeReady } = useApp();
  const [info, setInfo] = useState<AutomationCapabilityInfo | null>(null);

  useEffect(() => {
    if (!nativeReady) return;
    api.getAutomationsOverview().then(setInfo).catch(() => {});
  }, [nativeReady]);

  return (
    <div className="space-y-5 max-w-4xl mx-auto">
      <div className="poma-panel p-6 space-y-3">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-2.5">
            <Workflow className="h-5 w-5 text-emerald-400" />
            <h2 className="text-base font-semibold text-mist-100">
              Poma Automations · Arquitectura preparada ({info?.version_target ?? "v0.2.0"})
            </h2>
          </div>
          <span className="poma-badge bg-amber-500/15 text-amber-300 border border-amber-500/30">
            Ejecución pendiente
          </span>
        </div>
        <p className="text-sm text-mist-300 leading-relaxed">
          En v0.1.0 las interfaces de dominio (`AutomationRunner`) y el esquema SQLite
          (`automation_definitions`) están implementados, pero la ejecución automática permanece
          deshabilitada intencionadamente para garantizar transparencia y seguridad.
        </p>
      </div>

      <div className="grid gap-4 md:grid-cols-2">
        <div className="poma-panel p-5 space-y-3">
          <h3 className="text-sm font-semibold text-mist-100">Disparadores previstos</h3>
          <ul className="space-y-2 text-xs text-mist-300">
            {(
              info?.supported_triggers ?? [
                "manual (planificado)",
                "horario local (planificado)",
                "evento de archivo autorizado (planificado)",
                "umbral de CPU/RAM/disco (planificado)",
              ]
            ).map((t) => (
              <li key={t} className="flex items-center gap-2 rounded-lg bg-obsidian-950 px-3 py-2 border border-emerald-500/10">
                <span className="h-1.5 w-1.5 rounded-full bg-emerald-400/70" />
                {t}
              </li>
            ))}
          </ul>
        </div>

        <div className="poma-panel p-5 space-y-3">
          <div className="flex items-center gap-2 text-sm font-semibold text-mist-100">
            <ShieldCheck className="h-4 w-4 text-emerald-400" />
            Requisito de seguridad
          </div>
          <p className="text-xs text-mist-300 leading-relaxed">
            {info?.security_requirement ??
              "Cada paso automatizado pasará por Poma Guardian con permisos explícitos, vista previa y registro de auditoría."}
          </p>
          <p className="text-2xs text-mist-500">
            Consulta <code>ROADMAP.md</code> y <code>ARCHITECTURE.md</code> para conocer el contrato técnico completo.
          </p>
        </div>
      </div>
    </div>
  );
}
