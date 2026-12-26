import {
  AlertTriangle,
  ArrowUpCircle,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Download,
  FileText,
  RefreshCw,
  RotateCcw,
  Sparkles,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { formatBytes } from "../lib/format";
import { api } from "../lib/tauri";
import type { ChangelogEntry } from "../lib/types";
import { useApp } from "../store/appStore";

interface DisplayRelease extends ChangelogEntry {
  isUpcoming?: boolean;
  isCurrent?: boolean;
}

function renderNotesLines(notes: string) {
  return notes.split(/\r?\n/).map((line, idx) => {
    const trimmed = line.trim();
    if (!trimmed) return <div key={idx} className="h-1.5" />;
    if (trimmed.startsWith("### ")) {
      return (
        <div
          key={idx}
          className="pt-2 pb-1 text-2xs font-semibold uppercase tracking-wider text-emerald-300"
        >
          {trimmed.slice(4)}
        </div>
      );
    }
    if (trimmed.startsWith("- ")) {
      const body = trimmed.slice(2);
      // Render **bold** segments cleanly
      const parts = body.split(/(\*\*[^*]+\*\*)/g);
      return (
        <div key={idx} className="flex items-start gap-2 text-xs text-mist-200 leading-relaxed pl-1">
          <span className="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-emerald-400/80" />
          <span>
            {parts.map((part, pIdx) =>
              part.startsWith("**") && part.endsWith("**") ? (
                <strong key={pIdx} className="font-semibold text-mist-100">
                  {part.slice(2, -2)}
                </strong>
              ) : (
                <span key={pIdx}>{part}</span>
              )
            )}
          </span>
        </div>
      );
    }
    return (
      <p key={idx} className="text-xs text-mist-300 leading-relaxed">
        {trimmed}
      </p>
    );
  });
}

export function VersionView() {
  const {
    pushToast,
    nativeReady,
    overview,
    versionInfo,
    updateCheckResult,
    checkingUpdates,
    installingUpdate,
    updateProgress,
    installedUpdateVersion,
    checkForUpdates,
    installUpdate,
  } = useApp();

  const currentVersion = versionInfo?.current_version ?? overview?.version ?? "0.3.3";

  const releases = useMemo<DisplayRelease[]>(() => {
    const list: DisplayRelease[] = [];
    if (
      updateCheckResult?.status === "update_available" &&
      updateCheckResult.next_version
    ) {
      const nextVer = updateCheckResult.next_version.replace(/^v/, "");
      list.push({
        version: nextVer,
        date: updateCheckResult.release_date
          ? new Date(updateCheckResult.release_date).toLocaleDateString()
          : "Nueva",
        notes:
          updateCheckResult.release_notes?.trim() ||
          "Nueva versión disponible lista para instalar desde Poma AI.",
        isUpcoming: true,
      });
    }
    for (const entry of versionInfo?.changelog ?? []) {
      if (list.some((r) => r.version === entry.version)) continue;
      list.push({
        ...entry,
        isCurrent: entry.version === currentVersion,
      });
    }
    return list;
  }, [versionInfo, updateCheckResult, currentVersion]);

  const [expandedVersions, setExpandedVersions] = useState<Record<string, boolean>>({});

  // Auto-expand the top/newest version once releases load
  useEffect(() => {
    if (releases.length === 0) return;
    setExpandedVersions((prev) => {
      if (Object.keys(prev).length > 0) return prev;
      return { [releases[0].version]: true };
    });
  }, [releases]);

  const toggleVersion = (ver: string) => {
    setExpandedVersions((prev) => ({ ...prev, [ver]: !prev[ver] }));
  };

  const handleRelaunch = async () => {
    try {
      await api.relaunchApp();
    } catch (e) {
      pushToast("error", `No se pudo reiniciar automáticamente: ${String(e)}`);
    }
  };

  return (
    <div className="mx-auto max-w-4xl space-y-5 pb-6">
      {/* Current version & check button */}
      <section className="poma-panel p-5">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="space-y-1.5">
            <div className="flex items-center gap-2 text-xs uppercase tracking-wider text-emerald-400">
              <ArrowUpCircle className="h-4 w-4" />
              Versión instalada
            </div>
            <div className="flex items-baseline gap-3">
              <h2 className="text-3xl font-semibold tracking-tight text-mist-100">
                v{currentVersion}
              </h2>
              <span className="poma-badge border border-emerald-500/25 bg-emerald-500/10 text-emerald-300">
                Canal {versionInfo?.channel ?? "stable"}
              </span>
            </div>
            <p className="text-xs text-mist-400">
              Plataforma: {versionInfo ? `${versionInfo.platform} · ${versionInfo.arch}` : "—"} · Verificación de firma:{" "}
              <span className={versionInfo?.pubkey_configured ? "text-emerald-300" : "text-amber-300"}>
                {versionInfo?.pubkey_configured
                  ? "Minisign activa (actualización in-app habilitada)"
                  : "Pendiente de clave pública Minisign"}
              </span>
            </p>
          </div>

          <button
            type="button"
            onClick={() => void checkForUpdates(false)}
            disabled={checkingUpdates || installingUpdate || !nativeReady}
            className="poma-btn-primary"
          >
            <RefreshCw className={`h-4 w-4 ${checkingUpdates ? "animate-spin" : ""}`} />
            {checkingUpdates ? "Revisando..." : "Buscar actualizaciones"}
          </button>
        </div>

        {/* Persistent update status banner */}
        {updateCheckResult && (
          <div
            className={`mt-5 rounded-xl border p-4 ${
              updateCheckResult.status === "update_available"
                ? "border-emerald-500/35 bg-forest-900/60"
                : updateCheckResult.status === "up_to_date"
                  ? "border-emerald-500/20 bg-obsidian-950/70"
                  : "border-amber-500/30 bg-amber-950/20"
            }`}
          >
            <div className="flex flex-wrap items-start justify-between gap-3">
              <div className="space-y-1 min-w-0 flex-1">
                <div className="flex items-center gap-2 text-sm font-semibold text-mist-100">
                  {updateCheckResult.status === "update_available" && (
                    <>
                      <Sparkles className="h-4 w-4 text-emerald-400" />
                      Próxima versión disponible: v{updateCheckResult.next_version}
                    </>
                  )}
                  {updateCheckResult.status === "up_to_date" && (
                    <>
                      <CheckCircle2 className="h-4 w-4 text-emerald-400" />
                      Poma AI está al día
                    </>
                  )}
                  {(updateCheckResult.status === "not_configured" ||
                    updateCheckResult.status === "unreachable") && (
                    <>
                      <AlertTriangle className="h-4 w-4 text-amber-400" />
                      {updateCheckResult.status === "not_configured"
                        ? "Origen de actualizaciones sin configurar"
                        : "No se pudo comprobar la última versión"}
                    </>
                  )}
                </div>
                <p className="text-xs text-mist-300 leading-relaxed">{updateCheckResult.message}</p>
                {updateCheckResult.release_date && (
                  <p className="text-2xs text-mist-400">
                    Publicada: {new Date(updateCheckResult.release_date).toLocaleString()}
                  </p>
                )}
              </div>

              {updateCheckResult.status === "update_available" && !installedUpdateVersion && (
                <button
                  type="button"
                  onClick={() => void installUpdate()}
                  disabled={installingUpdate || !updateCheckResult.can_install_in_app}
                  className="poma-btn-primary shrink-0"
                  title={
                    updateCheckResult.can_install_in_app
                      ? "Descargar, verificar firma e instalar sin desinstalar"
                      : "Requiere una compilación con clave pública Minisign embebida"
                  }
                >
                  <Download className="h-4 w-4" />
                  {installingUpdate ? "Actualizando..." : "Actualizar desde Poma AI"}
                </button>
              )}

              {installedUpdateVersion && (
                <button
                  type="button"
                  onClick={() => void handleRelaunch()}
                  className="poma-btn-primary shrink-0"
                >
                  <RotateCcw className="h-4 w-4" />
                  Reiniciar ahora (v{installedUpdateVersion})
                </button>
              )}
            </div>

            {updateProgress && (
              <div className="mt-3 space-y-1.5">
                <div className="flex items-center justify-between text-2xs text-mist-300">
                  <span>
                    {updateProgress.stage === "downloading"
                      ? `Descargando paquete verificado... ${formatBytes(updateProgress.downloaded)}${
                          updateProgress.total ? ` / ${formatBytes(updateProgress.total)}` : ""
                        }`
                      : updateProgress.stage === "installing"
                        ? "Verificando firma criptográfica e instalando..."
                        : "Actualización lista para aplicar."}
                  </span>
                  <span>{updateProgress.percent !== null ? `${updateProgress.percent}%` : "..."}</span>
                </div>
                <div className="h-2 w-full overflow-hidden rounded-full bg-obsidian-950 border border-emerald-500/15">
                  <div
                    className="h-full bg-emerald-400 transition-all duration-200"
                    style={{ width: `${updateProgress.percent ?? 35}%` }}
                  />
                </div>
              </div>
            )}
          </div>
        )}
      </section>

      {/* Collapsible release reports per version */}
      <section className="poma-panel p-5 space-y-3">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <FileText className="h-4 w-4 text-emerald-400" />
            <h3 className="text-sm font-semibold text-mist-100">
              Informes de novedades por versión ({releases.length})
            </h3>
          </div>
          <span className="text-2xs text-mist-400">
            Haz clic en cualquier versión para desplegar su informe
          </span>
        </div>

        {releases.length === 0 ? (
          <p className="text-xs text-mist-500 py-2">
            No hay informes de versión cargados todavía.
          </p>
        ) : (
          <div className="space-y-2">
            {releases.map((rel) => {
              const isOpen = !!expandedVersions[rel.version];
              return (
                <div
                  key={rel.version}
                  className={`rounded-xl border transition-colors ${
                    rel.isUpcoming
                      ? "border-emerald-500/40 bg-forest-900/40"
                      : "border-emerald-500/15 bg-obsidian-950/70"
                  }`}
                >
                  <button
                    type="button"
                    onClick={() => toggleVersion(rel.version)}
                    className="flex w-full items-center justify-between gap-3 px-4 py-3 text-left hover:bg-obsidian-850/50 rounded-xl transition-colors"
                  >
                    <div className="flex flex-wrap items-center gap-2.5 min-w-0">
                      {isOpen ? (
                        <ChevronDown className="h-4 w-4 text-emerald-400 shrink-0" />
                      ) : (
                        <ChevronRight className="h-4 w-4 text-mist-400 shrink-0" />
                      )}
                      <span className="text-sm font-semibold text-mist-100">
                        v{rel.version}
                      </span>
                      {rel.isUpcoming && (
                        <span className="poma-badge bg-emerald-500/20 text-emerald-300 border border-emerald-500/40">
                          Nueva disponible
                        </span>
                      )}
                      {rel.isCurrent && (
                        <span className="poma-badge bg-emerald-500/15 text-emerald-300 border border-emerald-500/30">
                          Instalada
                        </span>
                      )}
                      {rel.date && (
                        <span className="text-2xs text-mist-400">{rel.date}</span>
                      )}
                    </div>
                    <span className="text-2xs text-mist-400 shrink-0">
                      {isOpen ? "Ocultar informe" : "Ver informe"}
                    </span>
                  </button>

                  {isOpen && (
                    <div className="border-t border-emerald-500/10 px-4 py-3 space-y-1">
                      {renderNotesLines(rel.notes)}
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </section>
    </div>
  );
}
