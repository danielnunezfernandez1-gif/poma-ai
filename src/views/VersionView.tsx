import {
  AlertTriangle,
  ArrowUpCircle,
  CheckCircle2,
  Download,
  RefreshCw,
  RotateCcw,
  Sparkles,
} from "lucide-react";
import { formatBytes } from "../lib/format";
import { api } from "../lib/tauri";
import { useApp } from "../store/appStore";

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

  const handleRelaunch = async () => {
    try {
      await api.relaunchApp();
    } catch (e) {
      pushToast("error", `No se pudo reiniciar automáticamente: ${String(e)}`);
    }
  };

  return (
    <div className="mx-auto max-w-4xl space-y-5">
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
                v{versionInfo?.current_version ?? overview?.version ?? "0.3.1"}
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

        {/* Persistent update report banner */}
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

            {updateCheckResult.release_notes && (
              <div className="mt-3 rounded-lg border border-emerald-500/15 bg-obsidian-950/80 p-3">
                <div className="text-2xs uppercase tracking-wider text-mist-400 mb-1">
                  Novedades de la versión
                </div>
                <pre className="whitespace-pre-wrap font-sans text-xs text-mist-200 leading-relaxed">
                  {updateCheckResult.release_notes}
                </pre>
              </div>
            )}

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
    </div>
  );
}
