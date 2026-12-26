import {
  AlertTriangle,
  ArrowUpCircle,
  CheckCircle2,
  Download,
  ExternalLink,
  GitBranch,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  Sparkles,
} from "lucide-react";
import { useEffect, useState } from "react";
import { formatBytes } from "../lib/format";
import { api } from "../lib/tauri";
import type { UpdateCheckResult, UpdateProgressEvent, VersionInfo } from "../lib/types";
import { useApp } from "../store/appStore";

export function VersionView() {
  const { pushToast, nativeReady } = useApp();
  const [info, setInfo] = useState<VersionInfo | null>(null);
  const [endpointInput, setEndpointInput] = useState("");
  const [savingEndpoint, setSavingEndpoint] = useState(false);

  const [checking, setChecking] = useState(false);
  const [checkResult, setCheckResult] = useState<UpdateCheckResult | null>(null);

  const [installing, setInstalling] = useState(false);
  const [progress, setProgress] = useState<UpdateProgressEvent | null>(null);
  const [installedVersion, setInstalledVersion] = useState<string | null>(null);

  useEffect(() => {
    if (!nativeReady) return;
    api
      .getVersionInfo()
      .then((v) => {
        setInfo(v);
        setEndpointInput(v.endpoint);
      })
      .catch((e) => pushToast("error", `No se pudo leer la versión: ${String(e)}`));
  }, [nativeReady, pushToast]);

  useEffect(() => {
    let unlisten: (() => void) | null = null;
    api
      .onUpdateProgress((ev) => {
        setProgress(ev);
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const handleSaveEndpoint = async () => {
    setSavingEndpoint(true);
    try {
      const updated = await api.saveUpdaterEndpoint(endpointInput);
      setInfo(updated);
      setEndpointInput(updated.endpoint);
      pushToast(
        "success",
        updated.endpoint
          ? "Origen de actualizaciones guardado."
          : "Origen de actualizaciones restablecido."
      );
    } catch (e) {
      pushToast("error", String(e));
    } finally {
      setSavingEndpoint(false);
    }
  };

  const handleCheckUpdates = async () => {
    setChecking(true);
    setInstalledVersion(null);
    setProgress(null);
    try {
      const res = await api.checkForUpdates();
      setCheckResult(res);
      if (res.status === "update_available") {
        pushToast("info", `Nueva versión disponible: v${res.next_version}`);
      } else if (res.status === "up_to_date") {
        pushToast("success", "Poma AI está actualizado.");
      }
    } catch (e) {
      pushToast("error", `Error al comprobar actualizaciones: ${String(e)}`);
    } finally {
      setChecking(false);
    }
  };

  const handleInstallUpdate = async () => {
    setInstalling(true);
    setProgress({ stage: "downloading", downloaded: 0, total: null, percent: 0 });
    try {
      const res = await api.installUpdate();
      setInstalledVersion(res.installed_version);
      pushToast("success", res.message);
    } catch (e) {
      setProgress(null);
      pushToast("error", String(e));
    } finally {
      setInstalling(false);
    }
  };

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
                v{info?.current_version ?? "0.1.0"}
              </h2>
              <span className="poma-badge border border-emerald-500/25 bg-emerald-500/10 text-emerald-300">
                Canal {info?.channel ?? "stable"}
              </span>
            </div>
            <p className="text-xs text-mist-400">
              Plataforma: {info ? `${info.platform} · ${info.arch}` : "—"} · Verificación de firma:{" "}
              <span className={info?.pubkey_configured ? "text-emerald-300" : "text-amber-300"}>
                {info?.pubkey_configured
                  ? "Minisign activa (actualización in-app habilitada)"
                  : "Pendiente de clave pública Minisign"}
              </span>
            </p>
          </div>

          <button
            type="button"
            onClick={() => void handleCheckUpdates()}
            disabled={checking || installing || !nativeReady}
            className="poma-btn-primary"
          >
            <RefreshCw className={`h-4 w-4 ${checking ? "animate-spin" : ""}`} />
            {checking ? "Revisando..." : "Buscar actualizaciones"}
          </button>
        </div>

        {/* Result banner */}
        {checkResult && (
          <div
            className={`mt-5 rounded-xl border p-4 ${
              checkResult.status === "update_available"
                ? "border-emerald-500/35 bg-forest-900/60"
                : checkResult.status === "up_to_date"
                  ? "border-emerald-500/20 bg-obsidian-950/70"
                  : "border-amber-500/30 bg-amber-950/20"
            }`}
          >
            <div className="flex flex-wrap items-start justify-between gap-3">
              <div className="space-y-1 min-w-0 flex-1">
                <div className="flex items-center gap-2 text-sm font-semibold text-mist-100">
                  {checkResult.status === "update_available" && (
                    <>
                      <Sparkles className="h-4 w-4 text-emerald-400" />
                      Próxima versión disponible: v{checkResult.next_version}
                    </>
                  )}
                  {checkResult.status === "up_to_date" && (
                    <>
                      <CheckCircle2 className="h-4 w-4 text-emerald-400" />
                      Poma AI está al día
                    </>
                  )}
                  {(checkResult.status === "not_configured" || checkResult.status === "unreachable") && (
                    <>
                      <AlertTriangle className="h-4 w-4 text-amber-400" />
                      {checkResult.status === "not_configured"
                        ? "Origen de actualizaciones sin configurar"
                        : "No se pudo comprobar la última versión"}
                    </>
                  )}
                </div>
                <p className="text-xs text-mist-300 leading-relaxed">{checkResult.message}</p>
                {checkResult.release_date && (
                  <p className="text-2xs text-mist-400">
                    Publicada: {new Date(checkResult.release_date).toLocaleString()}
                  </p>
                )}
              </div>

              {checkResult.status === "update_available" && !installedVersion && (
                <button
                  type="button"
                  onClick={() => void handleInstallUpdate()}
                  disabled={installing || !checkResult.can_install_in_app}
                  className="poma-btn-primary shrink-0"
                  title={
                    checkResult.can_install_in_app
                      ? "Descargar, verificar firma e instalar sin desinstalar"
                      : "Requiere una compilación con clave pública Minisign embebida"
                  }
                >
                  <Download className="h-4 w-4" />
                  {installing ? "Actualizando..." : "Actualizar desde Poma AI"}
                </button>
              )}

              {installedVersion && (
                <button
                  type="button"
                  onClick={() => void handleRelaunch()}
                  className="poma-btn-primary shrink-0"
                >
                  <RotateCcw className="h-4 w-4" />
                  Reiniciar ahora (v{installedVersion})
                </button>
              )}
            </div>

            {checkResult.release_notes && (
              <div className="mt-3 rounded-lg border border-emerald-500/15 bg-obsidian-950/80 p-3">
                <div className="text-2xs uppercase tracking-wider text-mist-400 mb-1">
                  Novedades de la versión
                </div>
                <pre className="whitespace-pre-wrap font-sans text-xs text-mist-200 leading-relaxed">
                  {checkResult.release_notes}
                </pre>
              </div>
            )}

            {progress && (
              <div className="mt-3 space-y-1.5">
                <div className="flex items-center justify-between text-2xs text-mist-300">
                  <span>
                    {progress.stage === "downloading"
                      ? `Descargando paquete verificado... ${formatBytes(progress.downloaded)}${
                          progress.total ? ` / ${formatBytes(progress.total)}` : ""
                        }`
                      : progress.stage === "installing"
                        ? "Verificando firma criptográfica e instalando..."
                        : "Actualización lista para aplicar."}
                  </span>
                  <span>{progress.percent !== null ? `${progress.percent}%` : "..."}</span>
                </div>
                <div className="h-2 w-full overflow-hidden rounded-full bg-obsidian-950 border border-emerald-500/15">
                  <div
                    className="h-full bg-emerald-400 transition-all duration-200"
                    style={{ width: `${progress.percent ?? 35}%` }}
                  />
                </div>
              </div>
            )}
          </div>
        )}
      </section>

      {/* Update source configuration */}
      <section className="poma-panel p-5 space-y-3">
        <div className="flex items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-semibold text-mist-100 flex items-center gap-2">
              <GitBranch className="h-4 w-4 text-emerald-400" />
              Origen de actualizaciones (GitHub Releases)
            </h3>
            <p className="text-xs text-mist-400 mt-0.5">
              Escribe tu repositorio (<code className="text-emerald-300">usuario/poma-ai</code>) o la URL HTTPS completa a <code className="text-emerald-300">latest.json</code>.
            </p>
          </div>
        </div>

        <div className="flex flex-wrap gap-2">
          <input
            type="text"
            value={endpointInput}
            onChange={(e) => setEndpointInput(e.target.value)}
            placeholder="danielnunezfernandez1-gif/poma-ai-updates o URL HTTPS a latest.json"
            className="poma-input flex-1 min-w-[260px]"
          />
          <button
            type="button"
            onClick={() => void handleSaveEndpoint()}
            disabled={savingEndpoint || !nativeReady}
            className="poma-btn-secondary"
          >
            {savingEndpoint ? "Guardando..." : "Guardar origen"}
          </button>
        </div>
      </section>

      {/* Security & GitHub guide */}
      <section className="poma-panel p-5 space-y-3">
        <div className="flex items-center justify-between gap-2">
          <h3 className="text-sm font-semibold text-mist-100 flex items-center gap-2">
            <ShieldCheck className="h-4 w-4 text-emerald-400" />
            Arquitectura de actualizaciones (código privado + releases públicas)
          </h3>
          <button
            type="button"
            onClick={() => void api.openExternalUrl("https://v2.tauri.app/plugin/updater/")}
            className="inline-flex items-center gap-1 text-xs text-emerald-400 hover:text-emerald-300"
          >
            Docs oficiales Tauri
            <ExternalLink className="h-3.5 w-3.5" />
          </button>
        </div>
        <ol className="list-decimal list-inside space-y-1.5 text-xs text-mist-300 leading-relaxed">
          <li>
            El código fuente permanece en tu repositorio privado; las releases firmadas se publican en{" "}
            <code className="text-emerald-300">danielnunezfernandez1-gif/poma-ai-updates</code>.
          </li>
          <li>
            Pega tu clave pública Minisign en <code className="text-emerald-300">src-tauri/tauri.conf.json</code>{" "}
            (<code className="text-emerald-300">plugins.updater.pubkey</code>) o en la variable{" "}
            <code className="text-emerald-300">POMA_UPDATER_PUBKEY</code> de GitHub Actions.
          </li>
          <li>
            Configura en el repositorio privado los secretos{" "}
            <code className="text-emerald-300">TAURI_SIGNING_PRIVATE_KEY</code>,{" "}
            <code className="text-emerald-300">TAURI_SIGNING_PRIVATE_KEY_PASSWORD</code> y{" "}
            <code className="text-emerald-300">UPDATES_REPO_TOKEN</code> (Fine-Grained PAT con permiso Contents en el repo público).
          </li>
          <li>
            Al publicar una etiqueta (<code className="text-emerald-300">git tag v0.1.0 &amp;&amp; git push origin v0.1.0</code>),{" "}
            <code className="text-emerald-300">release.yml</code> compila Windows, firma el instalador y publica{" "}
            <code className="text-emerald-300">latest.json</code> únicamente en el repositorio público.
          </li>
        </ol>
      </section>
    </div>
  );
}
