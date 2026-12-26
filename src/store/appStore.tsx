import React, { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import { api, isTauriRuntime } from "../lib/tauri";
import { formatShortError } from "../lib/format";
import type {
  AppOverview,
  ExternalProviderDescriptor,
  ModelInfo,
  NavSection,
  PendingAuthorization,
  ProviderStatus,
} from "../lib/types";

export interface ToastItem {
  id: string;
  tone: "success" | "error" | "info" | "warning";
  message: string;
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
  resolveGuardianPrompt: (approved: boolean) => Promise<void>;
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
  const [monitoringIntervalMs, setMonitoringIntervalState] = useState<number>(3000);
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const [guardianPrompt, setGuardianPrompt] = useState<GuardianPromptState | null>(null);
  const initializedRef = useRef(false);

  const pushToast = useCallback((tone: ToastItem["tone"], message: string) => {
    const id = `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
    setToasts((prev) => [...prev.slice(-3), { id, tone, message }]);
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 4500);
  }, []);

  const dismissToast = useCallback((id: string) => {
    setToasts((prev) => prev.filter((t) => t.id !== id));
  }, []);

  const refreshOverview = useCallback(async () => {
    if (!nativeReady) return;
    try {
      const ov = await api.getAppOverview();
      setOverview(ov);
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
      setGuardianPrompt({ auth, resolve });
    });
  }, []);

  const resolveGuardianPrompt = useCallback(
    async (approved: boolean) => {
      if (!guardianPrompt) return;
      const { auth, resolve } = guardianPrompt;
      setGuardianPrompt(null);
      try {
        if (approved) {
          await api.approveAuthorization(auth.id, auth.operation_hash);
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

  useEffect(() => {
    if (initializedRef.current) return;
    initializedRef.current = true;
    void refreshOverview();
    void refreshDiscovery(true);
  }, [refreshOverview, refreshDiscovery]);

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
    ]
  );

  return <AppContext.Provider value={value}>{children}</AppContext.Provider>;
}

export function useApp(): AppContextValue {
  const ctx = useContext(AppContext);
  if (!ctx) throw new Error("useApp must be used inside AppProvider");
  return ctx;
}
