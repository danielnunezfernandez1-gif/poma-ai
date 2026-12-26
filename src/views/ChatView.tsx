import {
  AlertCircle,
  ArrowDown,
  Check,
  Clock,
  Copy,
  Folder,
  FolderPlus,
  MessageSquarePlus,
  Pencil,
  Play,
  RotateCcw,
  Send,
  ShieldAlert,
  Square,
  Trash2,
  X,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ChatActivityDrawer } from "../components/ChatActivityDrawer";
import { MarkdownView } from "../components/MarkdownView";
import { formatShortError } from "../lib/format";
import { api } from "../lib/tauri";
import type { ChatActivityEvent, ChatProject, ConversationRecord, MessageRecord, ProjectFolder } from "../lib/types";
import { useApp } from "../store/appStore";

function formatElapsed(ms: number): string {
  const totalSec = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(totalSec / 60);
  const s = totalSec % 60;
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export function ChatView() {
  const {
    nativeReady,
    models,
    selectedProviderId,
    selectedModelId,
    ollamaStatus,
    startingOllama,
    startOllama,
    pushToast,
    setActiveSection,
    refreshOverview,
    activeGenerations,
    beginGeneration,
    endGeneration,
    pendingFolderRequests,
  } = useApp();

  const [projects, setProjects] = useState<ChatProject[]>([]);
  const [projectFolders, setProjectFolders] = useState<ProjectFolder[]>([]);
  const [selectedProjectFilter, setSelectedProjectFilter] = useState<string>("all"); // "all" | "none" | projectId
  const [selectedFolderFilter, setSelectedFolderFilter] = useState<string | null>(null);
  const [creatingProject, setCreatingProject] = useState(false);
  const [newProjectName, setNewProjectName] = useState("");
  const [renamingProjectId, setRenamingProjectId] = useState<string | null>(null);
  const [renameProjectText, setRenameProjectText] = useState("");

  const [creatingFolderProjectId, setCreatingFolderProjectId] = useState<string | null>(null);
  const [newFolderName, setNewFolderName] = useState("");
  const [renamingFolderId, setRenamingFolderId] = useState<string | null>(null);
  const [renameFolderText, setRenameFolderText] = useState("");

  const [conversations, setConversations] = useState<ConversationRecord[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [renamingConvId, setRenamingConvId] = useState<string | null>(null);
  const [renameConvText, setRenameConvText] = useState("");

  const [messages, setMessages] = useState<MessageRecord[]>([]);
  const [activityEvents, setActivityEvents] = useState<ChatActivityEvent[]>([]);
  const [showActivity, setShowActivity] = useState(false);
  const [isAtBottom, setIsAtBottom] = useState(true);
  const [input, setInput] = useState("");
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [nowTick, setNowTick] = useState<number>(Date.now());
  const scrollRef = useRef<HTMLDivElement>(null);

  const scrollToBottom = useCallback((behavior: ScrollBehavior = "smooth") => {
    const el = scrollRef.current;
    if (!el) return;
    el.scrollTo({ top: el.scrollHeight, behavior });
    setIsAtBottom(true);
  }, []);

  const handleScroll = useCallback(() => {
    const el = scrollRef.current;
    if (!el) return;
    const distance = el.scrollHeight - el.scrollTop - el.clientHeight;
    setIsAtBottom(distance <= 48);
  }, []);

  const activeConv = useMemo(
    () => conversations.find((c) => c.id === activeId) ?? null,
    [conversations, activeId]
  );

  const activeGen = activeId ? activeGenerations[activeId] : undefined;
  const isStreaming = Boolean(activeGen);
  const prevStreamingRef = useRef(false);

  // Live timer tick every second while the AI is working
  useEffect(() => {
    if (!isStreaming) return;
    setNowTick(Date.now());
    const id = window.setInterval(() => setNowTick(Date.now()), 500);
    return () => window.clearInterval(id);
  }, [isStreaming]);

  const loadSidebarData = useCallback(async () => {
    if (!nativeReady) return;
    try {
      const [projs, folders, convs] = await Promise.all([
        api.listProjects(),
        api.listProjectFolders(),
        api.listConversations(),
      ]);
      setProjects(projs);
      setProjectFolders(folders);
      setConversations(convs);
      setActiveId((cur) => cur ?? (convs[0]?.id ?? null));
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  }, [nativeReady, pushToast]);

  const loadMessages = useCallback(
    async (convId: string) => {
      if (!nativeReady) return;
      try {
        const list = await api.getMessages(convId);
        setMessages(list);
      } catch (err) {
        pushToast("error", formatShortError(err));
      }
    },
    [nativeReady, pushToast]
  );

  const loadActivity = useCallback(
    async (convId: string) => {
      if (!nativeReady) return;
      try {
        const list = await api.listChatActivity(convId, 150);
        setActivityEvents(list);
      } catch {
        // ignore if empty
      }
    },
    [nativeReady]
  );

  useEffect(() => {
    void loadSidebarData();
  }, [loadSidebarData]);

  useEffect(() => {
    if (activeId) {
      void loadMessages(activeId);
      void loadActivity(activeId);
      setIsAtBottom(true);
    } else {
      setMessages([]);
      setActivityEvents([]);
    }
  }, [activeId, loadMessages, loadActivity]);

  // Live subscription to per-chat activity events
  useEffect(() => {
    if (!nativeReady || !activeId) return;
    let unlisten: (() => void) | undefined;
    void api
      .onChatActivity((ev) => {
        if (ev.conversation_id === activeId) {
          setActivityEvents((prev) => [ev, ...prev.filter((p) => p.id !== ev.id)]);
        }
      })
      .then((u) => {
        unlisten = u;
      });
    return () => {
      if (unlisten) unlisten();
    };
  }, [nativeReady, activeId]);

  // Reload persisted messages automatically when a background generation finishes!
  useEffect(() => {
    if (prevStreamingRef.current && !isStreaming && activeId) {
      void loadMessages(activeId);
      void loadActivity(activeId);
      void loadSidebarData();
    }
    prevStreamingRef.current = isStreaming;
  }, [isStreaming, activeId, loadMessages, loadActivity, loadSidebarData]);

  // Only auto-scroll if the user is already near the bottom! Never fight user scrolling up.
  useEffect(() => {
    if (isAtBottom && scrollRef.current) {
      scrollRef.current.scrollTop = scrollRef.current.scrollHeight;
    }
  }, [messages.length, isStreaming, isAtBottom]);

  const filteredConversations = useMemo(() => {
    if (selectedProjectFilter === "all") return conversations;
    if (selectedProjectFilter === "none") return conversations.filter((c) => !c.project_id);
    return conversations.filter((c) => {
      if (c.project_id !== selectedProjectFilter) return false;
      if (selectedFolderFilter) return c.folder_id === selectedFolderFilter;
      return true;
    });
  }, [conversations, selectedProjectFilter, selectedFolderFilter]);

  const handleCreateProject = async () => {
    if (!newProjectName.trim()) return;
    try {
      const created = await api.createProject(newProjectName.trim());
      setProjects((prev) => [created, ...prev]);
      setSelectedProjectFilter(created.id);
      setSelectedFolderFilter(null);
      setNewProjectName("");
      setCreatingProject(false);
      pushToast("success", `Proyecto "${created.name}" creado.`);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleRenameProject = async (id: string) => {
    if (!renameProjectText.trim()) return;
    try {
      await api.renameProject(id, renameProjectText.trim());
      setProjects((prev) =>
        prev.map((p) => (p.id === id ? { ...p, name: renameProjectText.trim() } : p))
      );
      setRenamingProjectId(null);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleDeleteProject = async (id: string) => {
    try {
      await api.deleteProject(id);
      setProjects((prev) => prev.filter((p) => p.id !== id));
      setProjectFolders((prev) => prev.filter((f) => f.project_id !== id));
      setConversations((prev) =>
        prev.map((c) => (c.project_id === id ? { ...c, project_id: null, folder_id: null } : c))
      );
      if (selectedProjectFilter === id) {
        setSelectedProjectFilter("all");
        setSelectedFolderFilter(null);
      }
      pushToast("info", "Proyecto eliminado (los chats pasan a «Sin proyecto»).");
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleCreateProjectFolder = async (projectId: string) => {
    if (!newFolderName.trim()) return;
    try {
      const created = await api.createProjectFolder(projectId, newFolderName.trim());
      setProjectFolders((prev) => [created, ...prev]);
      setSelectedProjectFilter(projectId);
      setSelectedFolderFilter(created.id);
      setNewFolderName("");
      setCreatingFolderProjectId(null);
      pushToast("success", `Carpeta "${created.name}" creada en el proyecto.`);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleRenameProjectFolder = async (id: string) => {
    if (!renameFolderText.trim()) return;
    try {
      await api.renameProjectFolder(id, renameFolderText.trim());
      setProjectFolders((prev) =>
        prev.map((f) => (f.id === id ? { ...f, name: renameFolderText.trim() } : f))
      );
      setRenamingFolderId(null);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleDeleteProjectFolder = async (id: string) => {
    try {
      await api.deleteProjectFolder(id);
      setProjectFolders((prev) => prev.filter((f) => f.id !== id));
      setConversations((prev) =>
        prev.map((c) => (c.folder_id === id ? { ...c, folder_id: null } : c))
      );
      if (selectedFolderFilter === id) setSelectedFolderFilter(null);
      pushToast("info", "Carpeta eliminada (las conversaciones siguen en el proyecto).");
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleNewConversation = async () => {
    if (!nativeReady) return;
    const defaultModel = selectedModelId || models[0]?.id || "";
    const targetProject =
      selectedProjectFilter !== "all" && selectedProjectFilter !== "none"
        ? selectedProjectFilter
        : null;
    const targetFolder = targetProject ? selectedFolderFilter : null;
    try {
      const created = await api.createConversation(
        null,
        selectedProviderId,
        defaultModel,
        targetProject,
        targetFolder
      );
      setConversations((prev) => [created, ...prev]);
      setActiveId(created.id);
      setMessages([]);
      void refreshOverview();
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleRenameConversation = async (convId: string) => {
    if (!renameConvText.trim()) return;
    try {
      await api.renameConversation(convId, renameConvText.trim());
      setConversations((prev) =>
        prev.map((c) => (c.id === convId ? { ...c, title: renameConvText.trim() } : c))
      );
      setRenamingConvId(null);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleMoveConversation = async (
    convId: string,
    projectId: string | null,
    folderId: string | null = null
  ) => {
    try {
      await api.moveConversationToFolder(convId, projectId, folderId);
      setConversations((prev) =>
        prev.map((c) =>
          c.id === convId ? { ...c, project_id: projectId, folder_id: folderId } : c
        )
      );
      void loadSidebarData();
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handlePerChatModelChange = async (modelId: string) => {
    if (!activeConv) return;
    const modelObj = models.find((m) => m.id === modelId);
    const providerId = modelObj?.provider_id || activeConv.provider_id || selectedProviderId;
    try {
      await api.switchConversationModel(activeConv.id, providerId, modelId);
      setConversations((prev) =>
        prev.map((c) =>
          c.id === activeConv.id ? { ...c, provider_id: providerId, model_id: modelId } : c
        )
      );
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleDeleteConversation = async (id: string) => {
    try {
      await api.deleteConversation(id);
      endGeneration(id);
      setConversations((prev) => prev.filter((c) => c.id !== id));
      if (activeId === id) {
        const next = conversations.find((c) => c.id !== id);
        setActiveId(next?.id ?? null);
      }
      void refreshOverview();
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleSend = async (regenerate = false) => {
    if (!nativeReady) return;
    let targetConv = activeConv;
    let targetId = activeId;

    const effectiveModel =
      targetConv?.model_id && models.some((m) => m.id === targetConv?.model_id)
        ? targetConv.model_id
        : selectedModelId || models[0]?.id || "";
    const effectiveProvider = targetConv?.provider_id || selectedProviderId;

    if (!effectiveModel) {
      pushToast("warning", "Selecciona primero un modelo detectado en Ollama.");
      return;
    }

    if (!targetId || !targetConv) {
      const targetProject =
        selectedProjectFilter !== "all" && selectedProjectFilter !== "none"
          ? selectedProjectFilter
          : null;
      const created = await api.createConversation(
        null,
        effectiveProvider,
        effectiveModel,
        targetProject
      );
      setConversations((prev) => [created, ...prev]);
      setActiveId(created.id);
      targetId = created.id;
      targetConv = created;
    }

    const prompt = input.trim();
    if (!regenerate && !prompt) return;
    if (!regenerate) setInput("");

    beginGeneration(targetId, effectiveModel);
    if (!regenerate) {
      setMessages((prev) => [
        ...prev,
        {
          id: `temp-${Date.now()}`,
          conversation_id: targetId,
          role: "user",
          kind: "response",
          content: prompt,
          model_id: effectiveModel,
          eval_count: null,
          duration_ms: null,
          created_at: new Date().toISOString(),
        },
      ]);
    }

    try {
      await api.sendChatMessage(targetId, prompt, effectiveProvider, effectiveModel, regenerate);
      await loadMessages(targetId);
      await loadSidebarData();
      void refreshOverview();
    } catch (err) {
      const text = formatShortError(err);
      if (!text.toLowerCase().includes("cancel")) {
        pushToast("error", text);
      }
      await loadMessages(targetId);
    } finally {
      endGeneration(targetId);
    }
  };

  const handleCancel = async () => {
    if (!activeId) return;
    endGeneration(activeId, true);
    try {
      await api.cancelChatGeneration(activeId);
      pushToast("info", "Generación detenida.");
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleCopy = async (id: string, text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedId(id);
      window.setTimeout(() => setCopiedId(null), 1600);
    } catch {
      pushToast("error", "No se pudo copiar al portapapeles.");
    }
  };

  const activeChatModel =
    activeConv?.model_id && models.some((m) => m.id === activeConv.model_id)
      ? activeConv.model_id
      : activeConv?.model_id || selectedModelId || "";

  return (
    <div className="flex h-full gap-4 overflow-hidden">
      {/* Left sidebar: Projects + Conversations */}
      <aside className="flex w-72 shrink-0 flex-col poma-panel overflow-hidden">
        <div className="p-3 border-b border-emerald-500/10 space-y-2">
          <div className="flex gap-2">
            <button
              type="button"
              onClick={() => void handleNewConversation()}
              disabled={!nativeReady}
              className="poma-btn-primary flex-1 !py-1.5 !text-xs"
            >
              <MessageSquarePlus className="h-3.5 w-3.5" />
              Nuevo chat
            </button>
            <button
              type="button"
              onClick={() => setCreatingProject((v) => !v)}
              disabled={!nativeReady}
              title="Crear proyecto (carpeta de chats)"
              className="poma-btn-secondary !px-2.5 !py-1.5 !text-xs"
            >
              <FolderPlus className="h-3.5 w-3.5" />
            </button>
          </div>

          {creatingProject && (
            <div className="flex gap-1.5">
              <input
                type="text"
                value={newProjectName}
                onChange={(e) => setNewProjectName(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && void handleCreateProject()}
                placeholder="Nombre del proyecto..."
                className="poma-input !py-1 !text-xs flex-1"
                autoFocus
              />
              <button
                type="button"
                onClick={() => void handleCreateProject()}
                className="poma-btn-primary !px-2 !py-1 !text-xs"
              >
                <Check className="h-3.5 w-3.5" />
              </button>
            </div>
          )}
        </div>

        {/* Projects list */}
        <div className="border-b border-emerald-500/10 p-2 space-y-0.5 max-h-44 overflow-y-auto">
          <div className="px-2 py-1 text-2xs uppercase tracking-wider text-mist-500">
            Proyectos
          </div>
          <button
            type="button"
            onClick={() => {
              setSelectedProjectFilter("all");
              setSelectedFolderFilter(null);
            }}
            className={`flex w-full items-center justify-between rounded-md px-2.5 py-1.5 text-xs transition-colors ${
              selectedProjectFilter === "all"
                ? "bg-forest-800/70 text-emerald-300"
                : "text-mist-300 hover:bg-obsidian-800"
            }`}
          >
            <span>Todos los chats</span>
            <span className="text-2xs text-mist-500">{conversations.length}</span>
          </button>
          <button
            type="button"
            onClick={() => {
              setSelectedProjectFilter("none");
              setSelectedFolderFilter(null);
            }}
            className={`flex w-full items-center justify-between rounded-md px-2.5 py-1.5 text-xs transition-colors ${
              selectedProjectFilter === "none"
                ? "bg-forest-800/70 text-emerald-300"
                : "text-mist-300 hover:bg-obsidian-800"
            }`}
          >
            <span>Sin proyecto</span>
            <span className="text-2xs text-mist-500">
              {conversations.filter((c) => !c.project_id).length}
            </span>
          </button>

          {projects.map((p) => {
            const pFolders = projectFolders.filter((f) => f.project_id === p.id);
            const isProjSelected = selectedProjectFilter === p.id;
            return (
              <div key={p.id} className="space-y-0.5">
                <div
                  className={`group flex items-center gap-1.5 rounded-md px-2 py-1.5 text-xs ${
                    isProjSelected && !selectedFolderFilter
                      ? "bg-forest-800/70 text-emerald-300"
                      : isProjSelected
                        ? "bg-forest-900/40 text-emerald-200"
                        : "text-mist-300 hover:bg-obsidian-800"
                  }`}
                >
                  <Folder className="h-3.5 w-3.5 text-emerald-400 shrink-0" />
                  {renamingProjectId === p.id ? (
                    <div className="flex flex-1 items-center gap-1">
                      <input
                        type="text"
                        value={renameProjectText}
                        onChange={(e) => setRenameProjectText(e.target.value)}
                        onKeyDown={(e) => {
                          if (e.key === "Enter") void handleRenameProject(p.id);
                          if (e.key === "Escape") setRenamingProjectId(null);
                        }}
                        className="poma-input !py-0.5 !px-1.5 !text-xs flex-1"
                        autoFocus
                      />
                      <button type="button" onClick={() => void handleRenameProject(p.id)}>
                        <Check className="h-3 w-3 text-emerald-400" />
                      </button>
                    </div>
                  ) : (
                    <>
                      <button
                        type="button"
                        onClick={() => {
                          setSelectedProjectFilter(p.id);
                          setSelectedFolderFilter(null);
                        }}
                        className="flex-1 truncate text-left"
                      >
                        {p.name}
                      </button>
                      <span className="text-2xs text-mist-500">{p.conversation_count}</span>
                      <button
                        type="button"
                        onClick={() => {
                          setCreatingFolderProjectId((cur) => (cur === p.id ? null : p.id));
                          setNewFolderName("");
                        }}
                        className="opacity-0 group-hover:opacity-100 text-mist-400 hover:text-emerald-300"
                        title="Nueva carpeta de conversaciones en este proyecto"
                      >
                        <FolderPlus className="h-3 w-3" />
                      </button>
                      <button
                        type="button"
                        onClick={() => {
                          setRenamingProjectId(p.id);
                          setRenameProjectText(p.name);
                        }}
                        className="opacity-0 group-hover:opacity-100 text-mist-400 hover:text-emerald-300"
                        title="Renombrar proyecto"
                      >
                        <Pencil className="h-3 w-3" />
                      </button>
                      <button
                        type="button"
                        onClick={() => void handleDeleteProject(p.id)}
                        className="opacity-0 group-hover:opacity-100 text-mist-400 hover:text-red-300"
                        title="Eliminar proyecto"
                      >
                        <Trash2 className="h-3 w-3" />
                      </button>
                    </>
                  )}
                </div>

                {/* Inline create folder input */}
                {creatingFolderProjectId === p.id && (
                  <div className="flex items-center gap-1 pl-5 pr-1 py-1">
                    <input
                      type="text"
                      value={newFolderName}
                      onChange={(e) => setNewFolderName(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") void handleCreateProjectFolder(p.id);
                        if (e.key === "Escape") setCreatingFolderProjectId(null);
                      }}
                      placeholder="Nombre de carpeta..."
                      className="poma-input !py-0.5 !px-2 !text-2xs flex-1"
                      autoFocus
                    />
                    <button
                      type="button"
                      onClick={() => void handleCreateProjectFolder(p.id)}
                      className="text-emerald-400 hover:text-emerald-300"
                    >
                      <Check className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      onClick={() => setCreatingFolderProjectId(null)}
                      className="text-mist-400 hover:text-mist-200"
                    >
                      <X className="h-3.5 w-3.5" />
                    </button>
                  </div>
                )}

                {/* Nested folders inside project */}
                {pFolders.length > 0 && (
                  <div className="pl-4 space-y-0.5 border-l border-emerald-500/15 ml-3">
                    {pFolders.map((f) => {
                      const activeFolder = isProjSelected && selectedFolderFilter === f.id;
                      return (
                        <div
                          key={f.id}
                          className={`group flex items-center gap-1.5 rounded-md px-2 py-1 text-2xs ${
                            activeFolder
                              ? "bg-forest-800/80 text-emerald-300"
                              : "text-mist-400 hover:bg-obsidian-800 hover:text-mist-200"
                          }`}
                        >
                          <Folder className="h-3 w-3 text-emerald-400/80 shrink-0" />
                          {renamingFolderId === f.id ? (
                            <div className="flex flex-1 items-center gap-1">
                              <input
                                type="text"
                                value={renameFolderText}
                                onChange={(e) => setRenameFolderText(e.target.value)}
                                onKeyDown={(e) => {
                                  if (e.key === "Enter") void handleRenameProjectFolder(f.id);
                                  if (e.key === "Escape") setRenamingFolderId(null);
                                }}
                                className="poma-input !py-0.5 !px-1.5 !text-2xs flex-1"
                                autoFocus
                              />
                              <button type="button" onClick={() => void handleRenameProjectFolder(f.id)}>
                                <Check className="h-3 w-3 text-emerald-400" />
                              </button>
                            </div>
                          ) : (
                            <>
                              <button
                                type="button"
                                onClick={() => {
                                  setSelectedProjectFilter(p.id);
                                  setSelectedFolderFilter(f.id);
                                }}
                                className="flex-1 truncate text-left"
                              >
                                {f.name}
                              </button>
                              <span className="text-[10px] text-mist-500">{f.conversation_count}</span>
                              <button
                                type="button"
                                onClick={() => {
                                  setRenamingFolderId(f.id);
                                  setRenameFolderText(f.name);
                                }}
                                className="opacity-0 group-hover:opacity-100 text-mist-400 hover:text-emerald-300"
                                title="Renombrar carpeta"
                              >
                                <Pencil className="h-2.5 w-2.5" />
                              </button>
                              <button
                                type="button"
                                onClick={() => void handleDeleteProjectFolder(f.id)}
                                className="opacity-0 group-hover:opacity-100 text-mist-400 hover:text-red-300"
                                title="Eliminar carpeta"
                              >
                                <Trash2 className="h-2.5 w-2.5" />
                              </button>
                            </>
                          )}
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>
            );
          })}
        </div>

        {/* Conversations list */}
        <div className="flex-1 overflow-y-auto p-2 space-y-1">
          {filteredConversations.length === 0 ? (
            <div className="px-3 py-8 text-center text-xs text-mist-500">
              No hay conversaciones en esta vista.
            </div>
          ) : (
            filteredConversations.map((c) => {
              const active = c.id === activeId;
              const working = Boolean(activeGenerations[c.id]);
              return (
                <div
                  key={c.id}
                  onClick={() => setActiveId(c.id)}
                  className={`group flex items-start justify-between gap-2 rounded-lg px-2.5 py-2 cursor-pointer transition-colors ${
                    active
                      ? "bg-forest-800/80 text-emerald-200 border border-emerald-500/25"
                      : "text-mist-300 hover:bg-obsidian-800 border border-transparent"
                  }`}
                >
                  <div className="min-w-0 flex-1">
                    {renamingConvId === c.id ? (
                      <div
                        className="flex items-center gap-1"
                        onClick={(e) => e.stopPropagation()}
                      >
                        <input
                          type="text"
                          value={renameConvText}
                          onChange={(e) => setRenameConvText(e.target.value)}
                          onKeyDown={(e) => {
                            if (e.key === "Enter") void handleRenameConversation(c.id);
                            if (e.key === "Escape") setRenamingConvId(null);
                          }}
                          className="poma-input !py-0.5 !px-1.5 !text-xs flex-1"
                          autoFocus
                        />
                        <button type="button" onClick={() => void handleRenameConversation(c.id)}>
                          <Check className="h-3 w-3 text-emerald-400" />
                        </button>
                        <button type="button" onClick={() => setRenamingConvId(null)}>
                          <X className="h-3 w-3 text-mist-400" />
                        </button>
                      </div>
                    ) : (
                      <>
                        <div className="flex items-center gap-1.5 text-xs font-medium truncate">
                          {working && (
                            <span className="h-1.5 w-1.5 rounded-full bg-emerald-400 animate-ping shrink-0" />
                          )}
                          <span className="truncate">{c.title}</span>
                        </div>
                        <div className="text-2xs text-mist-400 truncate mt-0.5">
                          {c.model_id || "Sin modelo"} · {c.message_count} msg
                        </div>
                      </>
                    )}
                  </div>
                  {renamingConvId !== c.id && (
                    <div className="flex items-center gap-1 opacity-0 group-hover:opacity-100 shrink-0">
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          setRenamingConvId(c.id);
                          setRenameConvText(c.title);
                        }}
                        className="p-1 text-mist-400 hover:text-emerald-300"
                        title="Renombrar chat"
                      >
                        <Pencil className="h-3 w-3" />
                      </button>
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          void handleDeleteConversation(c.id);
                        }}
                        className="p-1 text-mist-400 hover:text-red-300"
                        title="Eliminar conversación"
                      >
                        <Trash2 className="h-3 w-3" />
                      </button>
                    </div>
                  )}
                </div>
              );
            })
          )}
        </div>
      </aside>

      {/* Main chat pane */}
      <div className="flex flex-1 min-w-0 flex-col poma-panel overflow-hidden">
        {/* Per-chat header: independent model selector & project selector */}
        {activeConv && (
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-emerald-500/10 bg-obsidian-950/60 px-4 py-2.5">
            <div className="min-w-0 flex items-center gap-2">
              <span className="text-xs font-semibold text-mist-100 truncate max-w-[260px]">
                {activeConv.title}
              </span>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <select
                value={activeConv.project_id ?? ""}
                onChange={(e) =>
                  void handleMoveConversation(activeConv.id, e.target.value || null, null)
                }
                className="poma-input !w-auto !py-1 !text-xs"
                aria-label="Proyecto de la conversación"
                title="Asignar chat a un proyecto"
              >
                <option value="">Sin proyecto</option>
                {projects.map((p) => (
                  <option key={p.id} value={p.id}>
                    Proyecto: {p.name}
                  </option>
                ))}
              </select>

              {activeConv.project_id &&
                projectFolders.some((f) => f.project_id === activeConv.project_id) && (
                  <select
                    value={activeConv.folder_id ?? ""}
                    onChange={(e) =>
                      void handleMoveConversation(
                        activeConv.id,
                        activeConv.project_id,
                        e.target.value || null
                      )
                    }
                    className="poma-input !w-auto !py-1 !text-xs"
                    aria-label="Carpeta dentro del proyecto"
                    title="Asignar chat a una carpeta del proyecto"
                  >
                    <option value="">Raíz del proyecto</option>
                    {projectFolders
                      .filter((f) => f.project_id === activeConv.project_id)
                      .map((f) => (
                        <option key={f.id} value={f.id}>
                          Carpeta: {f.name}
                        </option>
                      ))}
                  </select>
                )}

              <select
                value={activeChatModel}
                onChange={(e) => void handlePerChatModelChange(e.target.value)}
                disabled={models.length === 0 || isStreaming}
                className="poma-input !w-auto !py-1 !text-xs max-w-[220px]"
                aria-label="Modelo independiente de este chat"
                title="Modelo de IA asignado a este chat"
              >
                {models.length === 0 ? (
                  <option value="">Sin modelos detectados</option>
                ) : (
                  models.map((m) => (
                    <option key={m.id} value={m.id}>
                      Modelo: {m.name}
                    </option>
                  ))
                )}
              </select>
            </div>
          </div>
        )}

        {/* Offline Ollama banner */}
        {!ollamaStatus?.reachable && (
          <div className="flex flex-wrap items-center justify-between gap-3 border-b border-amber-500/20 bg-amber-950/30 px-4 py-2.5 text-xs text-amber-200">
            <span className="flex items-center gap-2">
              <AlertCircle className="h-4 w-4 shrink-0" />
              Ollama no responde. Puedes iniciarlo directamente o revisar la configuración.
            </span>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => void startOllama()}
                disabled={startingOllama}
                className="inline-flex items-center gap-1 rounded-md bg-emerald-500 px-2.5 py-1 text-2xs font-semibold text-obsidian-950 hover:bg-emerald-400 disabled:opacity-50"
              >
                <Play className="h-3 w-3" />
                {startingOllama ? "Iniciando..." : "Ejecutar Ollama"}
              </button>
              <button
                type="button"
                onClick={() => setActiveSection("ollama")}
                className="underline hover:text-amber-100"
              >
                Configurar
              </button>
            </div>
          </div>
        )}

        {/* Pending Guardian folder access banner */}
        {pendingFolderRequests.length > 0 && (
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-amber-500/25 bg-amber-950/25 px-4 py-2 text-xs text-amber-200">
            <span className="flex items-center gap-2">
              <ShieldAlert className="h-4 w-4 text-amber-400 shrink-0" />
              El modelo espera tu autorización de carpetas en Poma Guardian ({pendingFolderRequests.length} pendiente(s)).
            </span>
            <button
              type="button"
              onClick={() => setActiveSection("files")}
              className="rounded-md bg-amber-500/20 border border-amber-500/40 px-2.5 py-1 text-2xs font-medium text-amber-200 hover:bg-amber-500/30"
            >
              Revisar en Poma Guardian →
            </button>
          </div>
        )}

        {/* Messages */}
        <div className="relative flex-1 min-h-0">
        <div
          ref={scrollRef}
          onScroll={handleScroll}
          className="h-full overflow-y-auto px-6 py-5 space-y-5"
        >
          {messages.length === 0 && !isStreaming && (
            <div className="flex h-full flex-col items-center justify-center text-center max-w-md mx-auto space-y-3">
              <img src="/poma-logo.png" alt="Poma AI" className="h-12 w-12 rounded-xl opacity-90 object-cover" />
              <div className="text-base font-semibold text-mist-100">¿En qué trabajamos hoy?</div>
              <p className="text-xs text-mist-400 leading-relaxed">
                Cada chat conserva su propio modelo de IA y puede agruparse en proyectos. Las respuestas aparecen completas al finalizar, y cada proceso o investigación se registra en <strong>Actividad</strong> e <strong>Historial</strong>.
              </p>
            </div>
          )}

          {messages.map((m, idx) => {
            const isUser = m.role === "user";
            const isLastAssistant = !isUser && idx === messages.length - 1;
            const kindLabel =
              m.kind === "plan"
                ? "Plan"
                : m.kind === "proposal" || m.kind === "action_proposal"
                  ? "Propuesta / Solicitud Guardian"
                  : m.kind === "execution"
                    ? "Resultado de ejecución"
                    : m.kind === "error"
                      ? "Error"
                      : null;

            return (
              <div key={m.id} className={`flex flex-col ${isUser ? "items-end" : "items-start"}`}>
                <div
                  className={`max-w-[85%] rounded-xl px-4 py-3 ${
                    isUser
                      ? "bg-forest-800/90 border border-emerald-500/25 text-mist-100"
                      : m.kind === "error"
                        ? "bg-red-950/50 border border-red-500/30 text-red-200"
                        : "bg-obsidian-950/80 border border-emerald-500/10 text-mist-100"
                  }`}
                >
                  {!isUser && (
                    <div className="mb-1.5 flex items-center gap-2 text-2xs text-mist-400">
                      <span className="font-medium text-emerald-400">Poma AI</span>
                      {m.model_id && <span>· {m.model_id}</span>}
                      {kindLabel && (
                        <span className="rounded bg-forest-900 px-1.5 py-0.5 text-emerald-300 border border-emerald-500/20">
                          {kindLabel}
                        </span>
                      )}
                    </div>
                  )}
                  {isUser ? (
                    <p className="text-sm whitespace-pre-wrap">{m.content}</p>
                  ) : (
                    <MarkdownView content={m.content} />
                  )}
                </div>

                {!isUser && (
                  <div className="mt-1.5 flex items-center gap-2 text-2xs text-mist-500">
                    <button
                      type="button"
                      onClick={() => void handleCopy(m.id, m.content)}
                      className="inline-flex items-center gap-1 hover:text-mist-200"
                    >
                      {copiedId === m.id ? (
                        <Check className="h-3 w-3 text-emerald-400" />
                      ) : (
                        <Copy className="h-3 w-3" />
                      )}
                      {copiedId === m.id ? "Copiado" : "Copiar"}
                    </button>
                    {isLastAssistant && !isStreaming && (
                      <button
                        type="button"
                        onClick={() => void handleSend(true)}
                        className="inline-flex items-center gap-1 hover:text-mist-200"
                      >
                        <RotateCcw className="h-3 w-3" />
                        Regenerar
                      </button>
                    )}
                    {m.duration_ms != null && (
                      <span>· {(m.duration_ms / 1000).toFixed(1)}s</span>
                    )}
                  </div>
                )}
              </div>
            );
          })}

          {/* Persistent working indicator + live timer (NO partial text displayed until finalized) */}
          {isStreaming && activeGen && (
            <div className="flex flex-col items-start">
              <div className="max-w-[85%] rounded-xl bg-obsidian-950/80 border border-emerald-500/30 px-4 py-3 space-y-1.5">
                <div className="flex items-center gap-2 text-2xs text-emerald-300">
                  <span className="h-2 w-2 rounded-full bg-emerald-400 animate-ping" />
                  <span className="font-medium">
                    Poma AI está trabajando ({activeGen.model || activeChatModel})
                  </span>
                  <span className="inline-flex items-center gap-1 rounded bg-forest-900/90 px-1.5 py-0.5 font-mono text-emerald-200 border border-emerald-500/25">
                    <Clock className="h-3 w-3" />
                    {formatElapsed(nowTick - activeGen.startedAt)}
                  </span>
                </div>
                <div className="text-xs text-mist-400">
                  {activeGen.stage || "Generando respuesta..."} (el texto aparecerá completo al finalizar)
                </div>
              </div>
            </div>
          )}
        </div>

        {/* Floating scroll-to-bottom button */}
        {!isAtBottom && (
          <button
            type="button"
            onClick={() => scrollToBottom("smooth")}
            className="absolute bottom-4 right-5 inline-flex items-center gap-1.5 rounded-full border border-emerald-500/40 bg-obsidian-900/95 px-3 py-1.5 text-xs font-medium text-emerald-300 shadow-lg hover:bg-forest-900 transition-colors"
            title="Bajar al final de la conversación"
          >
            <ArrowDown className="h-3.5 w-3.5" />
            Ir abajo
          </button>
        )}
        </div>

        {/* Composer */}
        <div className="border-t border-emerald-500/10 p-3.5 bg-obsidian-950/70">
          <div className="flex items-end gap-2">
            <textarea
              rows={2}
              value={input}
              onChange={(e) => setInput(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.shiftKey) {
                  e.preventDefault();
                  void handleSend(false);
                }
              }}
              placeholder={
                ollamaStatus?.reachable
                  ? `Escribe a ${activeChatModel || "tu modelo local"}... (Enter para enviar)`
                  : "Conecta o ejecuta Ollama para comenzar..."
              }
              disabled={!ollamaStatus?.reachable || !activeChatModel || isStreaming}
              className="poma-input resize-none flex-1"
            />
            {isStreaming ? (
              <button type="button" onClick={() => void handleCancel()} className="poma-btn-danger h-10">
                <Square className="h-3.5 w-3.5" />
                Detener
              </button>
            ) : (
              <button
                type="button"
                onClick={() => void handleSend(false)}
                disabled={!input.trim() || !ollamaStatus?.reachable || !activeChatModel}
                className="poma-btn-primary h-10"
              >
                <Send className="h-3.5 w-3.5" />
                Enviar
              </button>
            )}
          </div>
        </div>
      </div>

      {/* Per-chat Activity Drawer */}
      <ChatActivityDrawer
        open={showActivity && Boolean(activeId)}
        onClose={() => setShowActivity(false)}
        events={activityEvents}
        onRefresh={() => {
          if (activeId) void loadActivity(activeId);
        }}
      />
    </div>
  );
}
