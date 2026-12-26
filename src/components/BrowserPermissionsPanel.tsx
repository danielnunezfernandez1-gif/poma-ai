import {
  Check,
  Copy,
  ExternalLink,
  Globe,
  HardDrive,
  Puzzle,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Trash2,
  X,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { formatBytes, formatShortError } from "../lib/format";
import { api } from "../lib/tauri";
import type {
  AuthorizedBrowserProfile,
  BridgeStatus,
  BrowserExtensionInfo,
  BrowserOptimizationReport,
  DiscoveredBrowserProfile,
} from "../lib/types";
import { useApp } from "../store/appStore";

export function BrowserPermissionsPanel() {
  const { nativeReady, pushToast, pendingBrowserRequests, refreshBrowserRequests } = useApp();
  const [discovered, setDiscovered] = useState<DiscoveredBrowserProfile[]>([]);
  const [authorized, setAuthorized] = useState<AuthorizedBrowserProfile[]>([]);
  const [bridge, setBridge] = useState<BridgeStatus | null>(null);
  const [selectedProfile, setSelectedProfile] = useState<AuthorizedBrowserProfile | null>(null);
  const [extensions, setExtensions] = useState<BrowserExtensionInfo[]>([]);
  const [optReport, setOptReport] = useState<BrowserOptimizationReport | null>(null);
  const [storeQuery, setStoreQuery] = useState("");
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    if (!nativeReady) return;
    try {
      const [disc, auth, br] = await Promise.all([
        api.discoverBrowserProfiles(),
        api.listAuthorizedBrowserProfiles(),
        api.getBrowserBridgeStatus(),
      ]);
      setDiscovered(disc);
      setAuthorized(auth);
      setBridge(br);
      setSelectedProfile((cur) => cur ?? auth[0] ?? null);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  }, [nativeReady, pushToast]);

  useEffect(() => {
    void load();
  }, [load]);

  const inspectProfile = useCallback(
    async (prof: AuthorizedBrowserProfile) => {
      setSelectedProfile(prof);
      setBusy(true);
      try {
        const [exts, opt] = await Promise.all([
          api.listBrowserExtensions(prof.profile_path),
          api.analyzeBrowserProfile(prof.profile_path),
        ]);
        setExtensions(exts);
        setOptReport(opt);
      } catch (err) {
        pushToast("error", formatShortError(err));
      } finally {
        setBusy(false);
      }
    },
    [pushToast]
  );

  const handleToggleAuth = async (
    prof: DiscoveredBrowserProfile,
    scopes: { canRead: boolean; canInteract: boolean; canExtensions: boolean; canOptimize: boolean }
  ) => {
    try {
      await api.authorizeBrowserProfile({
        browserKind: prof.browser_kind,
        browserName: prof.browser_name,
        profileId: prof.profile_id,
        profileName: prof.profile_name,
        profilePath: prof.profile_path,
        isManaged: prof.is_managed,
        ...scopes,
      });
      pushToast("success", `Permisos guardados para ${prof.browser_name} (${prof.profile_name}).`);
      await load();
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleUpdateScopes = async (
    auth: AuthorizedBrowserProfile,
    patch: Partial<Pick<AuthorizedBrowserProfile, "can_read" | "can_interact" | "can_extensions" | "can_optimize">>
  ) => {
    try {
      await api.authorizeBrowserProfile({
        browserKind: auth.browser_kind,
        browserName: auth.browser_name,
        profileId: auth.profile_id,
        profileName: auth.profile_name,
        profilePath: auth.profile_path,
        isManaged: auth.is_managed,
        canRead: patch.can_read ?? auth.can_read,
        canInteract: patch.can_interact ?? auth.can_interact,
        canExtensions: patch.can_extensions ?? auth.can_extensions,
        canOptimize: patch.can_optimize ?? auth.can_optimize,
      });
      await load();
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleRemoveAuth = async (id: string) => {
    try {
      await api.removeAuthorizedBrowserProfile(id);
      if (selectedProfile?.id === id) {
        setSelectedProfile(null);
        setExtensions([]);
        setOptReport(null);
      }
      await load();
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleResolveReq = async (reqId: string, approved: boolean) => {
    try {
      await api.resolveBrowserAccessRequest(reqId, approved, {
        canRead: true,
        canInteract: approved,
        canExtensions: false,
        canOptimize: false,
      });
      await Promise.all([refreshBrowserRequests(), load()]);
      pushToast(
        approved ? "success" : "info",
        approved ? "Perfil autorizado en Poma Guardian." : "Solicitud de navegador denegada."
      );
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleCleanCaches = async (prof: AuthorizedBrowserProfile) => {
    setBusy(true);
    try {
      const freed = await api.cleanBrowserProfileCaches(prof.browser_kind, prof.profile_path);
      pushToast("success", `Cachés seguras limpiadas: ${formatBytes(freed)} liberados.`);
      await inspectProfile(prof);
    } catch (err) {
      pushToast("error", formatShortError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleSearchStore = async () => {
    if (!storeQuery.trim()) return;
    const kind = selectedProfile?.browser_kind || "chrome";
    try {
      const url = await api.getExtensionStoreSearchUrl(kind, storeQuery.trim());
      await api.openExternalUrl(url);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  return (
    <div className="space-y-4">
      {/* Pending browser profile access requests */}
      {pendingBrowserRequests.length > 0 && (
        <div className="poma-panel border-amber-500/40 bg-amber-950/20 p-4 space-y-2.5">
          <div className="flex items-center gap-2 text-xs font-semibold text-amber-200">
            <ShieldCheck className="h-4 w-4 text-amber-400" />
            Solicitudes de acceso a navegador pendientes ({pendingBrowserRequests.length})
          </div>
          {pendingBrowserRequests.map((req) => (
            <div
              key={req.id}
              className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-amber-500/20 bg-obsidian-950/70 p-3 text-xs"
            >
              <div className="space-y-0.5 min-w-0">
                <div className="font-semibold text-mist-100">
                  {req.browser_kind} · {req.profile_name}
                </div>
                <div className="text-2xs text-mist-400">{req.reason}</div>
              </div>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => void handleResolveReq(req.id, true)}
                  className="poma-btn-primary !py-1 !px-2.5 !text-2xs"
                >
                  <Check className="h-3 w-3" />
                  Autorizar
                </button>
                <button
                  type="button"
                  onClick={() => void handleResolveReq(req.id, false)}
                  className="poma-btn-danger !py-1 !px-2.5 !text-2xs"
                >
                  <X className="h-3 w-3" />
                  Denegar
                </button>
              </div>
            </div>
          ))}
        </div>
      )}

      {/* Dual mode explanation + Poma Browser Bridge token */}
      {bridge && (
        <div className="poma-panel p-4 flex flex-wrap items-center justify-between gap-3 text-xs">
          <div className="space-y-0.5 max-w-2xl">
            <div className="font-semibold text-mist-100 flex items-center gap-2">
              <Globe className="h-4 w-4 text-emerald-400" />
              Modo dual de navegación segura (Perfil aislado CDP + Poma Browser Bridge)
            </div>
            <p className="text-2xs text-mist-400 leading-relaxed">
              Poma AI nunca lee contraseñas ni cookies. Para tareas rápidas usa el perfil aislado CDP; para actuar sobre tu perfil personal abierto con sesiones iniciadas, carga la extensión ligera{" "}
              <code className="text-emerald-300">{bridge.extension_dir_hint}</code> en modo desarrollador y usa este código de emparejamiento:
            </p>
          </div>
          <div className="flex items-center gap-2">
            <code className="rounded bg-obsidian-950 border border-emerald-500/20 px-2.5 py-1 font-mono text-xs text-emerald-300">
              {bridge.pairing_token}
            </code>
            <button
              type="button"
              onClick={() => {
                void navigator.clipboard.writeText(bridge.pairing_token);
                pushToast("success", "Código de emparejamiento copiado.");
              }}
              className="poma-btn-secondary !py-1 !px-2 !text-2xs"
              title="Copiar código"
            >
              <Copy className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>
      )}

      {/* Authorized profiles with granular scopes */}
      <div className="poma-panel p-4 space-y-3">
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-semibold text-mist-100">
            Perfiles autorizados ({authorized.length})
          </h3>
          <button
            type="button"
            onClick={() => void load()}
            className="poma-btn-secondary !py-1 !px-2.5 !text-2xs"
          >
            <RefreshCw className="h-3 w-3" />
            Redetectar
          </button>
        </div>

        {authorized.length === 0 ? (
          <p className="text-xs text-mist-500">
            Ningún navegador autorizado todavía. Añade uno de los perfiles detectados abajo.
          </p>
        ) : (
          <div className="space-y-2">
            {authorized.map((a) => (
              <div
                key={a.id}
                className="rounded-lg border border-emerald-500/15 bg-obsidian-950/80 p-3 space-y-2 text-xs"
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="min-w-0">
                    <div className="font-semibold text-mist-100">
                      {a.browser_name} — {a.profile_name}
                    </div>
                    <div className="font-mono text-[10px] text-mist-500 truncate">{a.profile_path}</div>
                  </div>
                  <div className="flex items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() => void inspectProfile(a)}
                      className="poma-btn-secondary !py-1 !px-2.5 !text-2xs"
                    >
                      <Puzzle className="h-3 w-3 text-emerald-400" />
                      Extensiones / Optimizar
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleRemoveAuth(a.id)}
                      className="poma-btn-danger !py-1 !px-2 !text-2xs"
                      title="Revocar perfil"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
                <div className="flex flex-wrap gap-3 text-2xs text-mist-300">
                  <label className="inline-flex items-center gap-1.5 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={a.can_read}
                      onChange={(e) => void handleUpdateScopes(a, { can_read: e.target.checked })}
                      className="accent-emerald-500"
                    />
                    Leer / Navegar
                  </label>
                  <label className="inline-flex items-center gap-1.5 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={a.can_interact}
                      onChange={(e) => void handleUpdateScopes(a, { can_interact: e.target.checked })}
                      className="accent-emerald-500"
                    />
                    Interactuar / Publicar (siempre pide vista previa)
                  </label>
                  <label className="inline-flex items-center gap-1.5 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={a.can_extensions}
                      onChange={(e) => void handleUpdateScopes(a, { can_extensions: e.target.checked })}
                      className="accent-emerald-500"
                    />
                    Extensiones
                  </label>
                  <label className="inline-flex items-center gap-1.5 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={a.can_optimize}
                      onChange={(e) => void handleUpdateScopes(a, { can_optimize: e.target.checked })}
                      className="accent-emerald-500"
                    />
                    Optimizar caché
                  </label>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Discovered profiles */}
      <div className="poma-panel p-4 space-y-2.5">
        <h3 className="text-sm font-semibold text-mist-100">
          Navegadores y perfiles detectados en este equipo ({discovered.length})
        </h3>
        {discovered.length === 0 ? (
          <p className="text-xs text-mist-500">No se detectaron perfiles locales de navegador.</p>
        ) : (
          <div className="divide-y divide-emerald-500/10 rounded-lg border border-emerald-500/10 bg-obsidian-950 overflow-hidden max-h-60 overflow-y-auto">
            {discovered.map((d) => {
              const already = authorized.some((a) => a.profile_path === d.profile_path);
              return (
                <div
                  key={d.profile_path}
                  className="flex flex-wrap items-center justify-between gap-2 px-3 py-2 text-xs"
                >
                  <div className="min-w-0">
                    <div className="font-medium text-mist-100">
                      {d.browser_name} · <span className="text-emerald-300">{d.profile_name}</span>
                    </div>
                    <div className="font-mono text-[10px] text-mist-500 truncate">{d.profile_path}</div>
                  </div>
                  {already ? (
                    <span className="poma-badge bg-emerald-500/15 text-emerald-300 text-[10px]">
                      Autorizado
                    </span>
                  ) : (
                    <button
                      type="button"
                      onClick={() =>
                        void handleToggleAuth(d, {
                          canRead: true,
                          canInteract: false,
                          canExtensions: false,
                          canOptimize: false,
                        })
                      }
                      className="poma-btn-primary !py-1 !px-2.5 !text-2xs"
                    >
                      Autorizar perfil
                    </button>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* Selected profile extensions + optimization + Store search */}
      {selectedProfile && (
        <div className="grid gap-4 lg:grid-cols-2">
          <div className="poma-panel p-4 space-y-3">
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-2 text-sm font-semibold text-mist-100">
                <Sparkles className="h-4 w-4 text-emerald-400" />
                Optimización · {selectedProfile.profile_name}
              </div>
              <button
                type="button"
                disabled={busy}
                onClick={() => void handleCleanCaches(selectedProfile)}
                className="poma-btn-primary !py-1 !px-2.5 !text-2xs"
              >
                <HardDrive className="h-3 w-3" />
                Limpiar cachés seguras
              </button>
            </div>
            {optReport ? (
              <div className="space-y-2 text-xs">
                <div className="grid grid-cols-2 gap-2 text-2xs">
                  <div className="rounded bg-obsidian-950 p-2 border border-emerald-500/10">
                    <div className="text-mist-500">Caché recuperable</div>
                    <div className="font-mono text-emerald-300">
                      {formatBytes(optReport.total_reclaimable_bytes)}
                    </div>
                  </div>
                  <div className="rounded bg-obsidian-950 p-2 border border-emerald-500/10">
                    <div className="text-mist-500">Extensiones</div>
                    <div className="font-mono text-mist-100">{optReport.extensions_count}</div>
                  </div>
                </div>
                <ul className="space-y-1 text-2xs text-mist-300 list-disc pl-4">
                  {optReport.recommendations.map((r, i) => (
                    <li key={i}>{r}</li>
                  ))}
                </ul>
              </div>
            ) : (
              <p className="text-xs text-mist-500">Pulsa «Extensiones / Optimizar» en un perfil para analizarlo.</p>
            )}
          </div>

          <div className="poma-panel p-4 space-y-3">
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-2 text-sm font-semibold text-mist-100">
                <Puzzle className="h-4 w-4 text-emerald-400" />
                Extensiones ({extensions.length})
              </div>
              <div className="flex gap-1.5">
                <input
                  type="text"
                  value={storeQuery}
                  onChange={(e) => setStoreQuery(e.target.value)}
                  onKeyDown={(e) => e.key === "Enter" && void handleSearchStore()}
                  placeholder="Buscar en tienda oficial..."
                  className="poma-input !py-1 !text-2xs w-40"
                />
                <button
                  type="button"
                  onClick={() => void handleSearchStore()}
                  className="poma-btn-secondary !py-1 !px-2 !text-2xs"
                  title="Abrir búsqueda en tienda oficial"
                >
                  <ExternalLink className="h-3 w-3" />
                </button>
              </div>
            </div>
            {extensions.length === 0 ? (
              <p className="text-xs text-mist-500">Sin extensiones detectadas en este perfil.</p>
            ) : (
              <div className="max-h-52 overflow-y-auto divide-y divide-emerald-500/10 rounded-lg border border-emerald-500/10 bg-obsidian-950">
                {extensions.map((ext) => (
                  <div key={ext.id} className="px-3 py-2 text-xs">
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-medium text-mist-100 truncate">{ext.name}</span>
                      <span className="font-mono text-[10px] text-mist-400 shrink-0">
                        v{ext.version} · {formatBytes(ext.size_bytes)}
                      </span>
                    </div>
                    {ext.permissions.length > 0 && (
                      <div className="text-[10px] text-mist-500 truncate mt-0.5">
                        Permisos: {ext.permissions.slice(0, 5).join(", ")}
                      </div>
                    )}
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
