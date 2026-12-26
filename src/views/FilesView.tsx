import {
  AlertTriangle,
  BarChart3,
  FilePlus2,
  FileText,
  Folder,
  FolderOpen,
  FolderPlus,
  Globe,
  Save,
  Search,
  ShieldAlert,
  Trash2,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { BrowserPermissionsPanel } from "../components/BrowserPermissionsPanel";
import { formatBytes, formatShortError } from "../lib/format";
import { api } from "../lib/tauri";
import type {
  AuthorizedFolder,
  FileEntry,
  FileReadResult,
  ProjectAnalysis,
} from "../lib/types";
import { useApp } from "../store/appStore";

export function FilesView() {
  const {
    nativeReady,
    pushToast,
    confirmWithGuardian,
    refreshOverview,
    pendingFolderRequests,
    pendingBrowserRequests,
    refreshFolderRequests,
    setActiveSection,
  } = useApp();
  const [guardianTab, setGuardianTab] = useState<"folders" | "browsers">("folders");
  const [folders, setFolders] = useState<AuthorizedFolder[]>([]);
  const [newPath, setNewPath] = useState("");
  const [newLabel, setNewLabel] = useState("");
  const [readOnly, setReadOnly] = useState(false);

  const [selectedReqPaths, setSelectedReqPaths] = useState<Record<string, Record<string, boolean>>>({});
  const [resolvingReqId, setResolvingReqId] = useState<string | null>(null);

  const [currentRoot, setCurrentRoot] = useState<AuthorizedFolder | null>(null);
  const [currentDir, setCurrentDir] = useState<string>("");
  const [entries, setEntries] = useState<FileEntry[]>([]);
  const [searchQuery, setSearchQuery] = useState("");
  const [selectedFile, setSelectedFile] = useState<FileReadResult | null>(null);
  const [editorText, setEditorText] = useState("");
  const [newFileName, setNewFileName] = useState("");
  const [analysis, setAnalysis] = useState<ProjectAnalysis | null>(null);

  const toggleReqPath = (reqId: string, path: string) => {
    setSelectedReqPaths((prev) => {
      const current = prev[reqId] ?? {};
      const nextVal = current[path] === undefined ? false : !current[path];
      return { ...prev, [reqId]: { ...current, [path]: nextVal } };
    });
  };

  const isReqPathChecked = (reqId: string, path: string) => {
    const current = selectedReqPaths[reqId];
    if (!current || current[path] === undefined) return true; // checked by default for quick review
    return current[path];
  };

  const handleResolveFolderReq = async (reqId: string, approvedPaths: string[]) => {
    setResolvingReqId(reqId);
    try {
      await api.resolveFolderAccessRequest(reqId, approvedPaths, false);
      await Promise.all([loadFolders(), refreshFolderRequests(), refreshOverview()]);
      pushToast(
        approvedPaths.length > 0 ? "success" : "info",
        approvedPaths.length > 0
          ? `Autorizadas ${approvedPaths.length} carpeta(s). El modelo está continuando en el Chat.`
          : "Acceso denegado. Se ha informado al modelo en el Chat."
      );
    } catch (err) {
      pushToast("error", formatShortError(err));
    } finally {
      setResolvingReqId(null);
    }
  };

  const loadFolders = useCallback(async () => {
    if (!nativeReady) return;
    try {
      const list = await api.listAuthorizedFolders();
      setFolders(list);
      if (!currentRoot && list.length > 0) {
        setCurrentRoot(list[0]);
        setCurrentDir(list[0].path);
      }
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  }, [nativeReady, pushToast, currentRoot]);

  const loadDir = useCallback(
    async (path: string) => {
      try {
        const list = await api.listDirectory(path);
        setEntries(list);
        setCurrentDir(path);
        setSelectedFile(null);
      } catch (err) {
        pushToast("error", formatShortError(err));
      }
    },
    [pushToast]
  );

  useEffect(() => {
    void loadFolders();
  }, [loadFolders]);

  useEffect(() => {
    if (currentDir && nativeReady) {
      void loadDir(currentDir);
    }
  }, [currentDir, nativeReady, loadDir]);

  const handleAuthorize = async () => {
    if (!newPath.trim()) return;
    try {
      const added = await api.authorizeFolder(newPath.trim(), newLabel.trim(), readOnly);
      setNewPath("");
      setNewLabel("");
      setFolders((prev) => [...prev, added]);
      setCurrentRoot(added);
      setCurrentDir(added.path);
      pushToast("success", `Carpeta autorizada: ${added.label}`);
      void refreshOverview();
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleRevoke = async (id: string) => {
    try {
      await api.removeAuthorizedFolder(id);
      setFolders((prev) => prev.filter((f) => f.id !== id));
      if (currentRoot?.id === id) {
        setCurrentRoot(null);
        setCurrentDir("");
        setEntries([]);
        setSelectedFile(null);
      }
      void refreshOverview();
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleSearch = async () => {
    if (!currentRoot) return;
    try {
      if (!searchQuery.trim()) {
        await loadDir(currentDir || currentRoot.path);
        return;
      }
      const hits = await api.searchFiles(currentRoot.path, searchQuery.trim(), 100);
      setEntries(hits);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleOpenFile = async (entry: FileEntry) => {
    if (entry.is_dir) {
      await loadDir(entry.path);
      return;
    }
    try {
      const res = await api.readAuthorizedFile(entry.path);
      setSelectedFile(res);
      setEditorText(res.content);
      setAnalysis(null);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleSaveEdit = async () => {
    if (!selectedFile) return;
    try {
      const req = await api.requestWriteFile(selectedFile.path, editorText);
      const approved = await confirmWithGuardian(req);
      if (!approved) return;
      const bakId = await api.executeWriteFile(req.id, selectedFile.path, editorText);
      setSelectedFile({ ...selectedFile, content: editorText });
      pushToast(
        "success",
        bakId
          ? "Archivo guardado con copia de seguridad verificada en Poma Guardian."
          : "Archivo guardado."
      );
      void refreshOverview();
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleCreateFile = async () => {
    if (!currentDir || !newFileName.trim()) return;
    const sep = currentDir.includes("\\") ? "\\" : "/";
    const fullPath = `${currentDir.replace(/[\\/]+$/, "")}${sep}${newFileName.trim()}`;
    try {
      const req = await api.requestWriteFile(fullPath, "");
      const approved = await confirmWithGuardian(req);
      if (!approved) return;
      await api.executeWriteFile(req.id, fullPath, "");
      setNewFileName("");
      await loadDir(currentDir);
      pushToast("success", "Archivo creado con autorización de Guardian.");
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleDeleteFile = async () => {
    if (!selectedFile) return;
    try {
      const req = await api.requestDeleteFile(selectedFile.path);
      const approved = await confirmWithGuardian(req);
      if (!approved) return;
      await api.executeDeleteFile(req.id, selectedFile.path);
      setSelectedFile(null);
      await loadDir(currentDir);
      pushToast("success", "Archivo eliminado (copia recuperable guardada en Historial).");
      void refreshOverview();
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleAnalyzeProject = async () => {
    if (!currentRoot) return;
    try {
      const res = await api.analyzeProjectDir(currentRoot.path);
      setAnalysis(res);
      setSelectedFile(null);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  return (
    <div className="space-y-4 max-w-[1400px] mx-auto">
      <div className="flex flex-wrap items-center gap-1 rounded-lg border border-emerald-500/15 bg-obsidian-900 p-1 w-fit">
        <button
          type="button"
          onClick={() => setGuardianTab("folders")}
          className={`inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition-colors ${
            guardianTab === "folders" ? "bg-forest-800 text-emerald-200" : "text-mist-400 hover:text-mist-100"
          }`}
        >
          <Folder className="h-3.5 w-3.5" />
          Carpetas y archivos
          {pendingFolderRequests.length > 0 && (
            <span className="rounded-full bg-amber-500/20 px-1.5 text-[10px] text-amber-300">
              {pendingFolderRequests.length}
            </span>
          )}
        </button>
        <button
          type="button"
          onClick={() => setGuardianTab("browsers")}
          className={`inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition-colors ${
            guardianTab === "browsers" ? "bg-forest-800 text-emerald-200" : "text-mist-400 hover:text-mist-100"
          }`}
        >
          <Globe className="h-3.5 w-3.5" />
          Navegadores y perfiles
          {pendingBrowserRequests.length > 0 && (
            <span className="rounded-full bg-amber-500/20 px-1.5 text-[10px] text-amber-300">
              {pendingBrowserRequests.length}
            </span>
          )}
        </button>
      </div>

      {guardianTab === "browsers" ? (
        <BrowserPermissionsPanel />
      ) : (
        <>
      {/* Pending AI folder access requests */}
      {pendingFolderRequests.length > 0 && (
        <section className="rounded-xl border border-amber-500/40 bg-amber-950/20 p-4 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <ShieldAlert className="h-4 w-4 text-amber-400" />
              <h2 className="text-sm font-semibold text-amber-200">
                Solicitudes de acceso del modelo ({pendingFolderRequests.length})
              </h2>
            </div>
            <button
              type="button"
              onClick={() => setActiveSection("chat")}
              className="text-xs text-emerald-400 hover:text-emerald-300"
            >
              Volver al Chat →
            </button>
          </div>

          <div className="space-y-3">
            {pendingFolderRequests.map((req) => {
              const checkedList = req.requested_paths.filter((p) => isReqPathChecked(req.id, p));
              const busy = resolvingReqId === req.id;
              return (
                <div
                  key={req.id}
                  className="rounded-lg border border-amber-500/25 bg-obsidian-950/85 p-3.5 space-y-3"
                >
                  <div>
                    <div className="text-xs font-medium text-mist-100">Motivo del modelo:</div>
                    <p className="text-xs text-mist-300 mt-0.5">{req.reason}</p>
                  </div>

                  <div className="space-y-1.5">
                    {req.requested_paths.map((path) => (
                      <label
                        key={path}
                        className="flex items-center gap-2.5 rounded-lg border border-emerald-500/10 bg-obsidian-900/80 px-3 py-2 text-xs text-mist-200 cursor-pointer hover:border-emerald-500/30"
                      >
                        <input
                          type="checkbox"
                          checked={isReqPathChecked(req.id, path)}
                          onChange={() => toggleReqPath(req.id, path)}
                          className="accent-emerald-500"
                        />
                        <Folder className="h-3.5 w-3.5 text-emerald-400 shrink-0" />
                        <span className="font-mono break-all">{path}</span>
                      </label>
                    ))}
                  </div>

                  <div className="flex flex-wrap items-center gap-2 pt-1">
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => void handleResolveFolderReq(req.id, req.requested_paths)}
                      className="poma-btn-primary !py-1.5 !text-xs"
                    >
                      {busy ? "Aplicando..." : "Autorizar todo"}
                    </button>
                    <button
                      type="button"
                      disabled={busy || checkedList.length === 0}
                      onClick={() => void handleResolveFolderReq(req.id, checkedList)}
                      className="poma-btn-secondary !py-1.5 !text-xs"
                    >
                      Autorizar seleccionadas ({checkedList.length})
                    </button>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => void handleResolveFolderReq(req.id, [])}
                      className="poma-btn-danger !py-1.5 !text-xs"
                    >
                      No autorizar ninguna
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </section>
      )}

      {/* Authorize folder bar */}
      <div className="poma-panel p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-sm font-semibold text-mist-100">Carpetas autorizadas (Poma Guardian)</h2>
            <p className="text-2xs text-mist-400">
              El modelo de IA recibe contexto real de estas carpetas y nunca puede leer o escribir fuera de ellas sin tu aprobación.
            </p>
          </div>
          <span className="poma-badge bg-forest-900 text-emerald-300 border border-emerald-500/20">
            <ShieldAlert className="h-3 w-3" />
            Protección activa
          </span>
        </div>

        <div className="grid gap-2 md:grid-cols-[1fr_auto_160px_auto_auto]">
          <input
            type="text"
            value={newPath}
            onChange={(e) => setNewPath(e.target.value)}
            placeholder="Ruta absoluta (ej. C:\Usuarios\TuUsuario\Proyectos) o usa Examinar"
            className="poma-input font-mono text-xs"
          />
          <button
            type="button"
            disabled={!nativeReady}
            onClick={async () => {
              try {
                const picked = await api.pickFolderDialog();
                if (picked) {
                  setNewPath(picked);
                  if (!newLabel.trim()) {
                    const seg = picked.replace(/[\\/]+$/, "").split(/[\\/]/).pop();
                    if (seg) setNewLabel(seg);
                  }
                }
              } catch (err) {
                pushToast("error", formatShortError(err));
              }
            }}
            className="poma-btn-secondary !text-xs"
            title="Buscar carpeta en tu equipo"
          >
            <FolderOpen className="h-3.5 w-3.5 text-emerald-400" />
            Examinar...
          </button>
          <input
            type="text"
            value={newLabel}
            onChange={(e) => setNewLabel(e.target.value)}
            placeholder="Etiqueta (opcional)"
            className="poma-input text-xs"
          />
          <label className="flex items-center gap-1.5 text-xs text-mist-300 px-2 select-none">
            <input
              type="checkbox"
              checked={readOnly}
              onChange={(e) => setReadOnly(e.target.checked)}
              className="accent-emerald-500"
            />
            Solo lectura
          </label>
          <button
            type="button"
            disabled={!nativeReady || !newPath.trim()}
            onClick={() => void handleAuthorize()}
            className="poma-btn-primary !text-xs"
          >
            <FolderPlus className="h-3.5 w-3.5" />
            Autorizar
          </button>
        </div>

        {folders.length > 0 && (
          <div className="flex flex-wrap gap-2 pt-1">
            {folders.map((f) => {
              const active = currentRoot?.id === f.id;
              return (
                <div
                  key={f.id}
                  onClick={() => {
                    setCurrentRoot(f);
                    setCurrentDir(f.path);
                  }}
                  className={`flex items-center gap-2 rounded-lg border px-2.5 py-1.5 text-xs cursor-pointer transition-colors ${
                    active
                      ? "border-emerald-500/40 bg-forest-800/70 text-emerald-200"
                      : "border-emerald-500/15 bg-obsidian-950 text-mist-300 hover:bg-obsidian-800"
                  }`}
                >
                  <Folder className="h-3.5 w-3.5 text-emerald-400" />
                  <span className="font-medium">{f.label}</span>
                  {f.read_only ? (
                    <span className="rounded bg-amber-500/15 px-1.5 py-0.5 text-[10px] text-amber-300 border border-amber-500/25">
                      Solo lectura
                    </span>
                  ) : (
                    <span className="rounded bg-emerald-500/15 px-1.5 py-0.5 text-[10px] text-emerald-300 border border-emerald-500/25">
                      Lectura/Escritura
                    </span>
                  )}
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      void handleRevoke(f.id);
                    }}
                    className="text-mist-500 hover:text-red-300"
                    title="Revocar acceso"
                  >
                    <Trash2 className="h-3 w-3" />
                  </button>
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* Explorer & Viewer */}
      <div className="grid gap-4 lg:grid-cols-[360px_1fr] min-h-[460px]">
        <div className="poma-panel flex flex-col overflow-hidden">
          <div className="p-3 border-b border-emerald-500/10 space-y-2">
            <div className="flex gap-1.5">
              <input
                type="text"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && void handleSearch()}
                placeholder="Buscar archivos..."
                className="poma-input !py-1.5 !text-xs"
              />
              <button
                type="button"
                onClick={() => void handleSearch()}
                className="poma-btn-secondary !px-2.5 !py-1.5"
                title="Buscar"
              >
                <Search className="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                disabled={!currentRoot}
                onClick={() => void handleAnalyzeProject()}
                className="poma-btn-secondary !px-2.5 !py-1.5"
                title="Analizar proyecto"
              >
                <BarChart3 className="h-3.5 w-3.5" />
              </button>
            </div>
            {currentRoot && !currentRoot.read_only && (
              <div className="flex gap-1.5">
                <input
                  type="text"
                  value={newFileName}
                  onChange={(e) => setNewFileName(e.target.value)}
                  placeholder="nuevo-archivo.txt"
                  className="poma-input !py-1 !text-2xs font-mono"
                />
                <button
                  type="button"
                  disabled={!newFileName.trim()}
                  onClick={() => void handleCreateFile()}
                  className="poma-btn-secondary !px-2.5 !py-1 !text-2xs shrink-0"
                >
                  <FilePlus2 className="h-3 w-3" />
                  Crear
                </button>
              </div>
            )}
          </div>

          <div className="flex-1 overflow-y-auto p-2 space-y-0.5 max-h-[420px]">
            {entries.length === 0 ? (
              <p className="p-6 text-center text-xs text-mist-500">
                {currentRoot
                  ? "Carpeta vacía o sin coincidencias."
                  : "Autoriza una carpeta arriba para explorar archivos."}
              </p>
            ) : (
              entries.map((entry) => (
                <button
                  key={entry.path}
                  type="button"
                  onClick={() => void handleOpenFile(entry)}
                  className={`flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-xs transition-colors ${
                    selectedFile?.path === entry.path
                      ? "bg-forest-800/80 text-emerald-200"
                      : "text-mist-300 hover:bg-obsidian-800"
                  }`}
                >
                  {entry.is_dir ? (
                    <Folder className="h-3.5 w-3.5 shrink-0 text-emerald-400" />
                  ) : (
                    <FileText className="h-3.5 w-3.5 shrink-0 text-mist-400" />
                  )}
                  <span className="truncate flex-1">{entry.name}</span>
                  {!entry.is_dir && (
                    <span className="text-[10px] text-mist-500 shrink-0">
                      {formatBytes(entry.size_bytes)}
                    </span>
                  )}
                </button>
              ))
            )}
          </div>
        </div>

        {/* Right pane: editor or project analysis */}
        <div className="poma-panel flex flex-col overflow-hidden p-4">
          {analysis ? (
            <div className="space-y-4">
              <div>
                <h3 className="text-sm font-semibold text-mist-100">Análisis de proyecto</h3>
                <p className="font-mono text-2xs text-mist-400 break-all">{analysis.root_path}</p>
              </div>
              <div className="grid gap-3 sm:grid-cols-3">
                <div className="rounded-lg bg-obsidian-950 p-3 border border-emerald-500/10">
                  <div className="text-2xs text-mist-400">Archivos</div>
                  <div className="text-lg font-semibold text-mist-100">{analysis.total_files}</div>
                </div>
                <div className="rounded-lg bg-obsidian-950 p-3 border border-emerald-500/10">
                  <div className="text-2xs text-mist-400">Carpetas</div>
                  <div className="text-lg font-semibold text-mist-100">{analysis.total_dirs}</div>
                </div>
                <div className="rounded-lg bg-obsidian-950 p-3 border border-emerald-500/10">
                  <div className="text-2xs text-mist-400">Tamaño</div>
                  <div className="text-lg font-semibold text-mist-100">
                    {formatBytes(analysis.total_size_bytes)}
                  </div>
                </div>
              </div>
              <div>
                <div className="text-xs font-medium text-mist-300 mb-2">Lenguajes detectados</div>
                <div className="flex flex-wrap gap-2">
                  {Object.entries(analysis.languages)
                    .sort((a, b) => b[1] - a[1])
                    .map(([lang, count]) => (
                      <span
                        key={lang}
                        className="poma-badge bg-forest-900 text-emerald-300 border border-emerald-500/20"
                      >
                        {lang}: {count}
                      </span>
                    ))}
                </div>
              </div>
              {analysis.manifests.length > 0 && (
                <div>
                  <div className="text-xs font-medium text-mist-300 mb-1.5">Manifiestos</div>
                  <ul className="space-y-1 font-mono text-2xs text-mist-400">
                    {analysis.manifests.map((m) => (
                      <li key={m} className="truncate">{m}</li>
                    ))}
                  </ul>
                </div>
              )}
            </div>
          ) : selectedFile ? (
            <div className="flex flex-col h-full gap-3">
              <div className="flex flex-wrap items-center justify-between gap-2 border-b border-emerald-500/10 pb-3">
                <div className="min-w-0">
                  <div className="font-mono text-xs text-mist-100 truncate">
                    {selectedFile.path}
                  </div>
                  <div className="text-2xs text-mist-400">
                    {formatBytes(selectedFile.size_bytes)}
                    {selectedFile.truncated ? " · Vista truncada a 512 KB" : ""}
                  </div>
                </div>
                {!currentRoot?.read_only && (
                  <div className="flex items-center gap-2 shrink-0">
                    <button
                      type="button"
                      onClick={() => void handleSaveEdit()}
                      className="poma-btn-primary !py-1.5 !text-xs"
                    >
                      <Save className="h-3.5 w-3.5" />
                      Guardar con Guardian
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleDeleteFile()}
                      className="poma-btn-danger !py-1.5 !text-xs"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                      Eliminar
                    </button>
                  </div>
                )}
              </div>

              {selectedFile.untrusted_warning && (
                <div className="flex items-start gap-2 rounded-lg border border-amber-500/35 bg-amber-950/30 p-3 text-xs text-amber-200">
                  <AlertTriangle className="h-4 w-4 shrink-0 mt-0.5" />
                  <div>
                    <div className="font-semibold">Contenido externo no confiable</div>
                    <div className="text-2xs text-amber-200/80">
                      Poma Guardian detectó patrones similares a inyección de instrucciones:{" "}
                      {selectedFile.injection_signals.join(", ")}. Nunca se aceptarán como autorización.
                    </div>
                  </div>
                </div>
              )}

              <textarea
                value={editorText}
                onChange={(e) => setEditorText(e.target.value)}
                readOnly={currentRoot?.read_only}
                className="flex-1 min-h-[340px] w-full rounded-lg border border-emerald-500/15 bg-obsidian-950 p-3 font-mono text-xs text-mist-100 leading-relaxed focus:border-emerald-500/50 focus:outline-none"
              />
            </div>
          ) : (
            <div className="flex h-full items-center justify-center text-center text-xs text-mist-500">
              Selecciona un archivo para leerlo o editarlo bajo control de Poma Guardian, o analiza
              la estructura del proyecto.
            </div>
          )}
        </div>
      </div>
        </>
      )}
    </div>
  );
}
