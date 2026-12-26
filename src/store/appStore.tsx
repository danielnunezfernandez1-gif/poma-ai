import React, { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import { api, isTauriRuntime } from "../lib/tauri";
import { formatShortError } from "../lib/format";
import { playNotificationSound } from "../lib/sound";
import type {
  AppOverview,
  BrowserAccessRequestRecord,
  ExternalProviderDescriptor,
  FolderAccessRequestRecord,
  ModelInfo,
  NavSection,
  OllamaPullProgress,
  PendingAuthorization,
  ProviderStatus,
  SystemAlert,
  UpdateCheckResult,
  UpdateProgressEvent,
  VersionInfo,
} from "../lib/types";

export interface ToastItem {
  id: string;
  tone: "success" | "error" | "info" | "warning";
  message: string;
}

export interface ActiveGeneration {
  conversationId: string;
  turnId: string;
  model: string;
  startedAt: number;
  stage: string;
}

interface GuardianPromptState {
  auth: PendingAuthorization;
  resolve: (approved: boolean) => void;
}

interface AppContextValue {
  activeSection: NavSection;
  setActiveSection: (s: NavSection) => void;
  nativeReady: boolean;
  overview: AppOverview | null;
  providerStatuses: ProviderStatus[];
  externalAdapters: ExternalProviderDescriptor[];
  models: ModelInfo[];
  selectedProviderId: string;
  selectedModelId: string;
  selectedModel: ModelInfo | null;
  discovering: boolean;
  startingOllama: boolean;
  stoppingOllama: boolean;
  startOllama: () => Promise<void>;
  stopOllama: () => Promise<void>;
  ollamaPulls: Record<string, OllamaPullProgress>;
  clearOllamaPull: (model: string) => void;
  monitoringIntervalMs: number;
  setMonitoringIntervalMs: (ms: number) => Promise<void>;
  refreshDiscovery: (silent?: boolean) => Promise<void>;
  refreshOverview: () => Promise<void>;
  selectModel: (providerId: string, modelId: string) => Promise<void>;
  ollamaStatus: ProviderStatus | null;
  toasts: ToastItem[];
  pushToast: (tone: ToastItem["tone"], message: string) => void;
  dismissToast: (id: string) => void;
  guardianPrompt: GuardianPromptState | null;
  confirmWithGuardian: (auth: PendingAuthorization) => Promise<boolean>;
  resolveGuardianPrompt: (approved: boolean, rememberForFolder?: boolean) => Promise<void>;
  // Global persistent state
  vigilanceEnabled: boolean;
  setVigilanceEnabled: (enabled: boolean) => void;
  activeGenerations: Record<string, ActiveGeneration>;
  beginGeneration: (conversationId: string, model: string) => void;
  endGeneration: (conversationId: string, cancelled?: boolean) => void;
  systemAlerts: SystemAlert[];
  setSystemAlerts: (alerts: SystemAlert[]) => void;
  pendingFolderRequests: FolderAccessRequestRecord[];
  refreshFolderRequests: () => Promise<void>;
  pendingBrowserRequests: BrowserAccessRequestRecord[];
  refreshBrowserRequests: () => Promise<void>;
  // Persistent version & update state (survives tab switches)
  versionInfo: VersionInfo | null;
  updateCheckResult: UpdateCheckResult | null;
  checkingUpdates: boolean;
  installingUpdate: boolean;
  updateProgress: UpdateProgressEvent | null;
  installedUpdateVersion: string | null;
  checkForUpdates: (silent?: boolean) => Promise<void>;
  installUpdate: () => Promise<void>;
}

const AppContext = createContext<AppContextValue | null>(null);

export function AppProvider({ children }: { children: React.ReactNode }) {
  const nativeReady = isTauriRuntime();
  const [activeSection, setActiveSection] = useState<NavSection>("home");
  const [overview, setOverview] = useState<AppOverview | null>(null);
  const [providerStatuses, setProviderStatuses] = useState<ProviderStatus[]>([]);
  const [externalAdapters, setExternalAdapters] = useState<ExternalProviderDescriptor[]>([]);
  const [models, setModels] = useState<ModelInfo[]>([]);
  const [selectedProviderId, setSelectedProviderId] = useState<string>("ollama-local");
  const [selectedModelId, setSelectedModelId] = useState<string>("");
  const [discovering, setDiscovering] = useState<boolean>(false);
  const [startingOllama, setStartingOllama] = useState<boolean>(false);
  const [stoppingOllama, setStoppingOllama] = useState<boolean>(false);
  const [ollamaPulls, setOllamaPulls] = useState<Record<string, OllamaPullProgress>>({});
  const [monitoringIntervalMs, setMonitoringIntervalState] = useState<number>(3000);
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const [guardianQueue, setGuardianQueue] = useState<GuardianPromptState[]>([]);
  const guardianPrompt = guardianQueue[0] ?? null;
  const [vigilanceEnabled, setVigilanceEnabled] = useState<boolean>(false);
  const [activeGenerations, setActiveGenerations] = useState<Record<string, ActiveGeneration>>({});
  const [systemAlerts, setSystemAlerts] = useState<SystemAlert[]>([]);
  const [pendingFolderRequests, setPendingFolderRequests] = useState<FolderAccessRequestRecord[]>([]);
  const [pendingBrowserRequests, setPendingBrowserRequests] = useState<BrowserAccessRequestRecord[]>([]);
  const [versionInfo, setVersionInfo] = useState<VersionInfo | null>(null);
  const [updateCheckResult, setUpdateCheckResult] = useState<UpdateCheckResult | null>(null);
  const [checkingUpdates, setCheckingUpdates] = useState<boolean>(false);
  const [installingUpdate, setInstallingUpdate] = useState<boolean>(false);
  const [updateProgress, setUpdateProgress] = useState<UpdateProgressEvent | null>(null);
  const [installedUpdateVersion, setInstalledUpdateVersion] = useState<string | null>(null);
  const initializedRef = useRef(false);
  // Tracks cancelled turn IDs and short cancel timestamps so late IPC events never resurrect a stopped spinner.
  const cancelledTurnsRef = useRef<Set<string>>(new Set());
  const cancelledConvUntilRef = useRef<Record<string, number>>({});

  const pushToast = useCallback((tone: ToastItem["tone"], message: string) => {
    const id = `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
    setToasts((prev) => [...prev.slice(-3), { id, tone, message }]);
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 5000);
  }, []);

  const dismissToast = useCallback((id: string) => {
    setToasts((prev) => prev.filter((t) => t.id !== id));
  }, []);

  const beginGeneration = useCallback((conversationId: string, model: string) => {
    delete cancelledConvUntilRef.current[conversationId];
    setActiveGenerations((prev) => ({
      ...prev,
      [conversationId]: {
        conversationId,
        turnId: "pending",
        model,
        startedAt: Date.now(),
        stage: "Preparando respuesta...",
      },
    }));
  }, []);

  const endGeneration = useCallback((conversationId: string, cancelled = false) => {
    if (cancelled) {
      cancelledConvUntilRef.current[conversationId] = Date.now() + 2500;
    }
    setActiveGenerations((prev) => {
      const existing = prev[conversationId];
      if (cancelled && existing?.turnId && existing.turnId !== "pending") {
        cancelledTurnsRef.current.add(existing.turnId);
      }
      if (!(conversationId in prev)) return prev;
      const next = { ...prev };
      delete next[conversationId];
      return next;
    });
  }, []);

  const refreshOverview = useCallback(async () => {
    if (!nativeReady) return;
    try {
      const ov = await api.getAppOverview();
      setOverview(ov);
      setVigilanceEnabled(ov.settings.background_monitoring_enabled === "true");
      const savedInterval = Number(ov.settings.monitoring_interval_ms || "3000");
      if (Number.isFinite(savedInterval) && savedInterval >= 1000) {
        setMonitoringIntervalState(savedInterval);
      }
      if (ov.settings.last_selected_provider) {
        setSelectedProviderId(ov.settings.last_selected_provider);
      }
      if (ov.settings.last_selected_model) {
        setSelectedModelId(ov.settings.last_selected_model);
      }
    } catch (err) {
      pushToast("error", `No se pudo leer el estado local: ${formatShortError(err)}`);
    }
  }, [nativeReady, pushToast]);

  const refreshFolderRequests = useCallback(async () => {
    if (!nativeReady) return;
    try {
      const reqs = await api.listFolderAccessRequests(true);
      setPendingFolderRequests(reqs);
    } catch {
      // ignore on init
    }
  }, [nativeReady]);

  const refreshBrowserRequests = useCallback(async () => {
    if (!nativeReady) return;
    try {
      const reqs = await api.listBrowserAccessRequests(true);
      setPendingBrowserRequests(reqs);
    } catch {
      // ignore on init
    }
  }, [nativeReady]);

  const refreshDiscovery = useCallback(
    async (silent = false) => {
      if (!nativeReady) return;
      setDiscovering(true);
      try {
        const res = await api.discoverProvidersAndModels();
        setProviderStatuses(res.statuses);
        setModels(res.models);
        setExternalAdapters(res.external_adapters);

        setSelectedModelId((current) => {
          if (current && res.models.some((m) => m.id === current)) {
            return current;
          }
          if (res.models.length > 0) {
            const first = res.models[0];
            setSelectedProviderId(first.provider_id);
            void api.selectDefaultModel(first.provider_id, first.id);
            return first.id;
          }
          return current;
        });

        if (!silent) {
          const online = res.statuses.some((s) => s.reachable);
          pushToast(
            online ? "success" : "warning",
            online
              ? `Ollama conectado · ${res.models.length} modelo(s) detectado(s)`
              : "Ollama no responde. Verifica que el servicio esté activo."
          );
        }
      } catch (err) {
        if (!silent) {
          pushToast("error", `Error al detectar proveedores: ${formatShortError(err)}`);
        }
      } finally {
        setDiscovering(false);
      }
    },
    [nativeReady, pushToast]
  );

  const startOllama = useCallback(async () => {
    if (!nativeReady) return;
    setStartingOllama(true);
    try {
      const msg = await api.startOllamaService();
      pushToast("success", msg);
      await refreshDiscovery(false);
    } catch (err) {
      pushToast("error", formatShortError(err));
    } finally {
      setStartingOllama(false);
    }
  }, [nativeReady, pushToast, refreshDiscovery]);

  const stopOllama = useCallback(async () => {
    if (!nativeReady) return;
    setStoppingOllama(true);
    try {
      const msg = await api.stopOllamaService();
      pushToast("info", msg);
      await refreshDiscovery(true);
    } catch (err) {
      pushToast("error", formatShortError(err));
    } finally {
      setStoppingOllama(false);
    }
  }, [nativeReady, pushToast, refreshDiscovery]);

  const clearOllamaPull = useCallback((model: string) => {
    setOllamaPulls((prev) => {
      const next = { ...prev };
      delete next[model];
      return next;
    });
  }, []);

  const selectModel = useCallback(
    async (providerId: string, modelId: string) => {
      setSelectedProviderId(providerId);
      setSelectedModelId(modelId);
      if (nativeReady) {
        try {
          await api.selectDefaultModel(providerId, modelId);
        } catch (err) {
          pushToast("error", formatShortError(err));
        }
      }
    },
    [nativeReady, pushToast]
  );

  const setMonitoringIntervalMs = useCallback(
    async (ms: number) => {
      const clamped = Math.max(1000, Math.min(30000, ms));
      setMonitoringIntervalState(clamped);
      if (nativeReady) {
        await api.setSetting("monitoring_interval_ms", String(clamped));
      }
    },
    [nativeReady]
  );

  const confirmWithGuardian = useCallback((auth: PendingAuthorization): Promise<boolean> => {
    return new Promise((resolve) => {
      setGuardianQueue((prev) => [...prev, { auth, resolve }]);
    });
  }, []);

  const resolveGuardianPrompt = useCallback(
    async (approved: boolean, rememberForFolder = false) => {
      if (!guardianPrompt) return;
      const { auth, resolve } = guardianPrompt;
      setGuardianQueue((prev) => prev.slice(1));
      try {
        if (approved) {
          await api.approveAuthorization(auth.id, auth.operation_hash, rememberForFolder);
          resolve(true);
        } else {
          await api.denyAuthorization(auth.id);
          pushToast("info", "Operación cancelada por Poma Guardian.");
          resolve(false);
        }
      } catch (err) {
        pushToast("error", formatShortError(err));
        resolve(false);
      }
    },
    [guardianPrompt, pushToast]
  );

  const checkForUpdates = useCallback(
    async (silent = false) => {
      if (!nativeReady) return;
      setCheckingUpdates(true);
      if (!silent) {
        setInstalledUpdateVersion(null);
        setUpdateProgress(null);
      }
      try {
        const res = await api.checkForUpdates();
        setUpdateCheckResult(res);
        if (!silent) {
          if (res.status === "update_available") {
            pushToast("info", `Nueva versión disponible: v${res.next_version}`);
          } else if (res.status === "up_to_date") {
            pushToast("success", "Poma AI está actualizado.");
          }
        }
      } catch (e) {
        if (!silent) {
          pushToast("error", `Error al comprobar actualizaciones: ${formatShortError(e)}`);
        }
      } finally {
        setCheckingUpdates(false);
      }
    },
    [nativeReady, pushToast]
  );

  const installUpdate = useCallback(async () => {
    if (!nativeReady) return;
    setInstallingUpdate(true);
    setUpdateProgress({ stage: "downloading", downloaded: 0, total: null, percent: 0 });
    try {
      const res = await api.installUpdate();
      setInstalledUpdateVersion(res.installed_version);
      pushToast("success", res.message);
    } catch (e) {
      setUpdateProgress(null);
      pushToast("error", formatShortError(e));
    } finally {
      setInstallingUpdate(false);
    }
  }, [nativeReady, pushToast]);

  useEffect(() => {
    if (initializedRef.current) return;
    initializedRef.current = true;
    void refreshOverview();
    void refreshDiscovery(true);
    void refreshFolderRequests();
    void refreshBrowserRequests();
    if (nativeReady) {
      api
        .getVersionInfo()
        .then(setVersionInfo)
        .catch(() => {});
      void checkForUpdates(true);
    }
  }, [nativeReady, refreshOverview, refreshDiscovery, refreshFolderRequests, refreshBrowserRequests, checkForUpdates]);

  // If user disables Poma Vigilance while viewing it, navigate away safely
  useEffect(() => {
    if (!vigilanceEnabled && activeSection === "vigilance") {
      setActiveSection("settings");
    }
  }, [vigilanceEnabled, activeSection]);

  // Global event listeners so status, alerts, and Guardian requests persist across tab switches!
  useEffect(() => {
    if (!nativeReady) return;
    const unlisteners: Array<() => void> = [];

    void api
      .onChatStatus((ev) => {
        if (cancelledTurnsRef.current.has(ev.turn_id)) return;
        const blockedUntil = cancelledConvUntilRef.current[ev.conversation_id] ?? 0;
        if (Date.now() < blockedUntil) return;

        setActiveGenerations((prev) => {
          const existing = prev[ev.conversation_id];
          // Never re-create a generation if none was started or if it was already ended
          if (!existing) return prev;
          return {
            ...prev,
            [ev.conversation_id]: {
              conversationId: ev.conversation_id,
              turnId: ev.turn_id,
              model: ev.model || existing.model,
              startedAt: existing.startedAt,
              stage: ev.stage || existing.stage,
            },
          };
        });
      })
      .then((u) => unlisteners.push(u));

    void api
      .onChatDone(({ conversation_id, turn_id }) => {
        if (turn_id) cancelledTurnsRef.current.delete(turn_id);
        endGeneration(conversation_id);
      })
      .then((u) => unlisteners.push(u));

    void api
      .onChatError(({ conversation_id }) => {
        endGeneration(conversation_id);
      })
      .then((u) => unlisteners.push(u));

    void api
      .onChatCancelled(({ conversation_id, turn_id }) => {
        if (turn_id) cancelledTurnsRef.current.add(turn_id);
        endGeneration(conversation_id, true);
      })
      .then((u) => unlisteners.push(u));

    void api
      .onSystemAlerts((alerts) => {
        setSystemAlerts(alerts);
        if (alerts.length > 0) {
          pushToast("warning", `Alerta de sistema: ${alerts[0].title}`);
        }
      })
      .then((u) => unlisteners.push(u));

    void api
      .onFolderAccessRequest((req) => {
        setPendingFolderRequests((prev) => [req, ...prev.filter((r) => r.id !== req.id)]);
        pushToast(
          "warning",
          `El modelo solicita acceso a ${req.requested_paths.length} carpeta(s). Revísalo en Poma Guardian.`
        );
      })
      .then((u) => unlisteners.push(u));

    void api
      .onFolderAccessResolved((req) => {
        setPendingFolderRequests((prev) => prev.filter((r) => r.id !== req.id));
      })
      .then((u) => unlisteners.push(u));

    void api
      .onBrowserAccessRequest((req) => {
        setPendingBrowserRequests((prev) => [req, ...prev.filter((r) => r.id !== req.id)]);
        pushToast(
          "warning",
          `El modelo solicita acceso al navegador ${req.browser_kind} (${req.profile_name}). Revísalo en Poma Guardian.`
        );
      })
      .then((u) => unlisteners.push(u));

    void api
      .onBrowserAccessResolved((req) => {
        setPendingBrowserRequests((prev) => prev.filter((r) => r.id !== req.id));
      })
      .then((u) => unlisteners.push(u));

    void api
      .onBrowserActionRequest(async (ev) => {
        const ok = await confirmWithGuardian(ev.auth);
        if (!ok) return;
        try {
          const msg = await api.executeBrowserAction({
            authId: ev.auth.id,
            browserKind: ev.browser_kind,
            profilePath: ev.profile_path,
            action: ev.action,
            url: ev.url,
            selector: ev.selector,
            text: ev.text,
          });
          pushToast("success", msg);
        } catch (err) {
          pushToast("error", `Error en navegador: ${formatShortError(err)}`);
        }
      })
      .then((u) => unlisteners.push(u));

    void api
      .onAutomationRan((res) => {
        pushToast(res.ok ? "info" : "error", `Poma Auto '${res.name}': ${res.summary}`);
      })
      .then((u) => unlisteners.push(u));

    void api
      .onAiWriteRequest(async (ev) => {
        const ok = await confirmWithGuardian(ev.auth);
        if (!ok) return;
        try {
          await api.executeWriteFile(ev.auth.id, ev.file_path, ev.content);
          pushToast("success", `Archivo creado/guardado: ${ev.file_path}`);
          void refreshOverview();
        } catch (err) {
          pushToast("error", `Error al escribir archivo: ${formatShortError(err)}`);
        }
      })
      .then((u) => unlisteners.push(u));

    void api
      .onAiActionRequest(async (ev) => {
        const ok = await confirmWithGuardian(ev.auth);
        if (!ok) return;
        try {
          if (ev.kind === "write") {
            await api.executeWriteFile(ev.auth.id, ev.file_path, ev.content ?? "");
            pushToast("success", `Archivo creado/guardado: ${ev.file_path}`);
          } else if (ev.kind === "mkdir") {
            await api.executeCreateDirectory(ev.auth.id, ev.file_path);
            pushToast("success", `Carpeta creada: ${ev.file_path}`);
          } else if (ev.kind === "move" && ev.destination_path) {
            await api.executeMoveFile(ev.auth.id, ev.file_path, ev.destination_path);
            pushToast("success", `Movido/renombrado: ${ev.file_path} → ${ev.destination_path}`);
          } else if (ev.kind === "batch_move" && ev.destination_path && ev.sources?.length) {
            await api.executeBatchMove(
              ev.auth.id,
              ev.sources,
              ev.destination_path,
              Boolean(ev.create_destination_dir)
            );
            pushToast("success", `${ev.sources.length} archivo(s) movido(s) a ${ev.destination_path}`);
          } else if (ev.kind === "batch_copy" && ev.destination_path && ev.sources?.length) {
            await api.executeBatchCopy(
              ev.auth.id,
              ev.sources,
              ev.destination_path,
              Boolean(ev.create_destination_dir)
            );
            pushToast("success", `${ev.sources.length} archivo(s) copiado(s) a ${ev.destination_path}`);
          } else if (ev.kind === "delete") {
            await api.executeDeleteFile(ev.auth.id, ev.file_path);
            pushToast("success", `Archivo eliminado (con copia recuperable): ${ev.file_path}`);
          }
          void refreshOverview();
        } catch (err) {
          pushToast("error", `Error en operación de archivo: ${formatShortError(err)}`);
        }
      })
      .then((u) => unlisteners.push(u));

    void api
      .onUpdateProgress((ev) => {
        setUpdateProgress(ev);
      })
      .then((u) => unlisteners.push(u));

    void api
      .onOllamaPullProgress((ev) => {
        setOllamaPulls((prev) => {
          if (ev.done && !ev.paused && !ev.error) {
            const next = { ...prev };
            delete next[ev.model];
            return next;
          }
          return { ...prev, [ev.model]: ev };
        });
      })
      .then((u) => unlisteners.push(u));

    void api
      .onPlaySound((ev) => {
        void playNotificationSound(ev.mode, ev.path);
      })
      .then((u) => unlisteners.push(u));

    return () => {
      for (const u of unlisteners) u();
    };
  }, [nativeReady, endGeneration, pushToast, confirmWithGuardian, refreshOverview]);

  const ollamaStatus = useMemo(
    () => providerStatuses.find((s) => s.kind === "ollama") ?? null,
    [providerStatuses]
  );

  const selectedModel = useMemo(
    () => models.find((m) => m.id === selectedModelId) ?? null,
    [models, selectedModelId]
  );

  const value = useMemo<AppContextValue>(
    () => ({
      activeSection,
      setActiveSection,
      nativeReady,
      overview,
      providerStatuses,
      externalAdapters,
      models,
      selectedProviderId,
      selectedModelId,
      selectedModel,
      discovering,
      startingOllama,
      stoppingOllama,
      startOllama,
      stopOllama,
      ollamaPulls,
      clearOllamaPull,
      monitoringIntervalMs,
      setMonitoringIntervalMs,
      refreshDiscovery,
      refreshOverview,
      selectModel,
      ollamaStatus,
      toasts,
      pushToast,
      dismissToast,
      guardianPrompt,
      confirmWithGuardian,
      resolveGuardianPrompt,
      vigilanceEnabled,
      setVigilanceEnabled,
      activeGenerations,
      beginGeneration,
      endGeneration,
      systemAlerts,
      setSystemAlerts,
      pendingFolderRequests,
      refreshFolderRequests,
      pendingBrowserRequests,
      refreshBrowserRequests,
      versionInfo,
      updateCheckResult,
      checkingUpdates,
      installingUpdate,
      updateProgress,
      installedUpdateVersion,
      checkForUpdates,
      installUpdate,
    }),
    [
      activeSection,
      nativeReady,
      overview,
      providerStatuses,
      externalAdapters,
      models,
      selectedProviderId,
      selectedModelId,
      selectedModel,
      discovering,
      startingOllama,
      stoppingOllama,
      startOllama,
      stopOllama,
      ollamaPulls,
      clearOllamaPull,
      monitoringIntervalMs,
      setMonitoringIntervalMs,
      refreshDiscovery,
      refreshOverview,
      selectModel,
      ollamaStatus,
      toasts,
      pushToast,
      dismissToast,
      guardianPrompt,
      confirmWithGuardian,
      resolveGuardianPrompt,
      vigilanceEnabled,
      activeGenerations,
      beginGeneration,
      endGeneration,
      systemAlerts,
      pendingFolderRequests,
      refreshFolderRequests,
      pendingBrowserRequests,
      refreshBrowserRequests,
      versionInfo,
      updateCheckResult,
      checkingUpdates,
      installingUpdate,
      updateProgress,
      installedUpdateVersion,
      checkForUpdates,
      installUpdate,
    ]
  );

  return <AppContext.Provider value={value}>{children}</AppContext.Provider>;
}

export function useApp(): AppContextValue {
  const ctx = useContext(AppContext);
  if (!ctx) throw new Error("useApp must be used inside AppProvider");
  return ctx;
}
