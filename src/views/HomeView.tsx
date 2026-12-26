import {
  Activity,
  ArrowRight,
  Cpu,
  HardDrive,
  MessageSquare,
  Play,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Square,
  Workflow,
} from "lucide-react";
import { useEffect, useState } from "react";
import { UsageBar } from "../components/MetricSparkline";
import { formatBytes } from "../lib/format";
import { api } from "../lib/tauri";
import type { SystemSnapshot } from "../lib/types";
import { useApp } from "../store/appStore";

export function HomeView() {
  const {
    nativeReady,
    overview,
    ollamaStatus,
    models,
    selectedModel,
    discovering,
    startingOllama,
    stoppingOllama,
    startOllama,
    stopOllama,
    refreshDiscovery,
    setActiveSection,
  } = useApp();
  const [snapshot, setSnapshot] = useState<SystemSnapshot | null>(null);

  useEffect(() => {
    if (!nativeReady) return;
    let cancelled = false;
    api
      .getSystemSnapshot(false, false)
      .then((s) => {
        if (!cancelled) setSnapshot(s);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [nativeReady]);

  const primaryDisk = snapshot?.disks[0] ?? null;

  return (
    <div className="space-y-6 max-w-6xl mx-auto">
      {/* Status Banner */}
      <div className="poma-panel p-5 flex flex-col gap-4 lg:flex-row lg:items-center lg:justify-between">
        <div className="space-y-1">
          <div className="flex items-center gap-2">
            <span className="h-2 w-2 rounded-full bg-emerald-400" />
            <span className="text-xs font-medium uppercase tracking-wider text-emerald-300">
              Poma AI v{overview?.version ?? "0.4.0"} · Núcleo activo
            </span>
          </div>
          <h2 className="text-xl font-semibold tracking-tight text-mist-100">
            Tu centro de control inteligente, ligero y bajo tu permiso
          </h2>
          <p className="text-sm text-mist-300 max-w-2xl">
            Ejecución local independiente, gestor de modelos Ollama, monitorización inteligente con alertas, Poma Auto y protección obligatoria mediante Poma Guardian.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2.5 shrink-0">
          {!ollamaStatus?.reachable ? (
            <button
              type="button"
              onClick={() => void startOllama()}
              disabled={startingOllama || !nativeReady}
              className="poma-btn-secondary"
            >
              <Play className="h-4 w-4 text-emerald-400" />
              {startingOllama ? "Iniciando Ollama..." : "Ejecutar Ollama"}
            </button>
          ) : (
            <button
              type="button"
              onClick={() => void stopOllama()}
              disabled={stoppingOllama || !nativeReady}
              className="poma-btn-danger"
            >
              <Square className="h-3.5 w-3.5" />
              {stoppingOllama ? "Cerrando..." : "Cerrar Ollama"}
            </button>
          )}
          <button
            type="button"
            onClick={() => void refreshDiscovery(false)}
            disabled={discovering || !nativeReady}
            className="poma-btn-secondary"
          >
            <RefreshCw className={`h-4 w-4 ${discovering ? "animate-spin" : ""}`} />
            Detectar Ollama
          </button>
          <button
            type="button"
            onClick={() => setActiveSection("chat")}
            className="poma-btn-primary"
          >
            Abrir Chat
            <ArrowRight className="h-4 w-4" />
          </button>
        </div>
      </div>

      {/* Key Operational Cards */}
      <div className="grid gap-4 md:grid-cols-3">
        <div className="poma-panel p-4 space-y-2.5">
          <div className="flex items-center justify-between">
            <span className="text-xs font-medium text-mist-400">Proveedor local</span>
            <span
              className={`poma-badge ${
                ollamaStatus?.reachable
                  ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
                  : "bg-amber-500/15 text-amber-300 border border-amber-500/30"
              }`}
            >
              {ollamaStatus?.reachable ? "En línea" : "Desconectado"}
            </span>
          </div>
          <div className="text-lg font-semibold text-mist-100">Ollama</div>
          <div className="text-xs text-mist-400 space-y-0.5">
            <div>
              {ollamaStatus?.version
                ? `Versión detectada: ${ollamaStatus.version}`
                : ollamaStatus?.error ?? "Comprueba que Ollama esté iniciado en localhost:11434"}
            </div>
            <div>{models.length} modelo(s) disponible(s)</div>
          </div>
        </div>

        <div className="poma-panel p-4 space-y-2.5">
          <div className="flex items-center justify-between">
            <span className="text-xs font-medium text-mist-400">Modelo seleccionado</span>
            <Cpu className="h-4 w-4 text-emerald-400" />
          </div>
          <div className="text-lg font-semibold text-mist-100 truncate">
            {selectedModel ? selectedModel.name : "Ninguno"}
          </div>
          <div className="text-xs text-mist-400 space-y-0.5">
            <div className="font-mono truncate">
              {selectedModel ? selectedModel.id : "Selecciona un modelo detectado"}
            </div>
            <div>
              {selectedModel?.size_bytes != null
                ? `Tamaño: ${formatBytes(selectedModel.size_bytes)}`
                : "Sin descarga automática de modelos"}
            </div>
          </div>
        </div>

        <div className="poma-panel p-4 space-y-2.5">
          <div className="flex items-center justify-between">
            <span className="text-xs font-medium text-mist-400">Base local & Seguridad</span>
            <ShieldCheck className="h-4 w-4 text-emerald-400" />
          </div>
          <div className="text-lg font-semibold text-mist-100">Poma Guardian</div>
          <div className="text-xs text-mist-400 space-y-0.5">
            <div>
              {overview
                ? `${overview.counts.authorized_folders} carpeta(s) · ${overview.counts.backups} copia(s)`
                : "Permisos por operación y auditoría SHA-256"}
            </div>
            <div>
              SQLite: {overview ? formatBytes(overview.counts.db_size_bytes) : "—"} ·{" "}
              {overview?.counts.conversations ?? 0} conversación(es)
            </div>
          </div>
        </div>
      </div>

      {/* Hardware Snapshot */}
      <div className="poma-panel p-5 space-y-4">
        <div className="flex items-center justify-between">
          <div>
            <h3 className="text-sm font-semibold text-mist-100">Resumen del equipo</h3>
            <p className="text-2xs text-mist-400">
              Lectura única al abrir Inicio (cero monitorización innecesaria en reposo)
            </p>
          </div>
          <button
            type="button"
            onClick={() => setActiveSection("system")}
            className="text-xs font-medium text-emerald-300 hover:text-emerald-200 flex items-center gap-1"
          >
            Ver monitor completo
            <ArrowRight className="h-3.5 w-3.5" />
          </button>
        </div>

        {snapshot ? (
          <div className="grid gap-4 sm:grid-cols-3">
            <div className="space-y-2 rounded-lg bg-obsidian-950/70 p-3.5 border border-emerald-500/10">
              <div className="flex items-center justify-between text-xs">
                <span className="text-mist-400">CPU</span>
                <span className="font-semibold text-mist-100">
                  {snapshot.cpu.usage_percent.toFixed(1)}%
                </span>
              </div>
              <UsageBar percent={snapshot.cpu.usage_percent} />
              <div className="text-2xs text-mist-400 truncate">
                {snapshot.cpu.brand} ({snapshot.cpu.core_count} hilos)
              </div>
            </div>

            <div className="space-y-2 rounded-lg bg-obsidian-950/70 p-3.5 border border-emerald-500/10">
              <div className="flex items-center justify-between text-xs">
                <span className="text-mist-400">Memoria RAM</span>
                <span className="font-semibold text-mist-100">
                  {snapshot.memory.usage_percent.toFixed(1)}%
                </span>
              </div>
              <UsageBar percent={snapshot.memory.usage_percent} />
              <div className="text-2xs text-mist-400">
                {formatBytes(snapshot.memory.used_bytes)} / {formatBytes(snapshot.memory.total_bytes)}
              </div>
            </div>

            <div className="space-y-2 rounded-lg bg-obsidian-950/70 p-3.5 border border-emerald-500/10">
              <div className="flex items-center justify-between text-xs">
                <span className="text-mist-400 flex items-center gap-1">
                  <HardDrive className="h-3 w-3" />
                  {primaryDisk?.mount_point ?? "Disco"}
                </span>
                <span className="font-semibold text-mist-100">
                  {primaryDisk ? `${primaryDisk.usage_percent.toFixed(1)}%` : "N/D"}
                </span>
              </div>
              <UsageBar percent={primaryDisk?.usage_percent ?? 0} />
              <div className="text-2xs text-mist-400">
                {primaryDisk
                  ? `${formatBytes(primaryDisk.available_bytes)} libres de ${formatBytes(primaryDisk.total_bytes)}`
                  : "Sin unidades reportadas"}
              </div>
            </div>
          </div>
        ) : (
          <div className="text-xs text-mist-400 py-3">
            {nativeReady
              ? "Obteniendo lectura inicial de hardware..."
              : "Inicia la aplicación de escritorio Poma AI para leer métricas reales del hardware."}
          </div>
        )}
      </div>

      {/* Modules Grid */}
      <div className="space-y-3">
        <h3 className="text-sm font-semibold text-mist-100">Módulos y accesos rápidos</h3>
        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
          {[
            {
              id: "chat" as const,
              icon: MessageSquare,
              title: "Chat Inteligente",
              status: "Operativo",
              desc: "Streaming local, código resaltado, historial SQLite y cambio de modelo.",
            },
            {
              id: "files" as const,
              icon: ShieldCheck,
              title: "Poma Guardian",
              status: "Operativo",
              desc: "Solicitudes de acceso del modelo, carpetas autorizadas, diff previo y backups SHA-256.",
            },
            {
              id: "system" as const,
              icon: Activity,
              title: "Poma System",
              status: "Operativo",
              desc: "Gráficas desplegables de CPU, RAM, GPU/VRAM, temperatura y alertas en vivo.",
            },
            {
              id: "optimizer" as const,
              icon: Sparkles,
              title: "Poma Optimizer",
              status: "Operativo",
              desc: "Diagnóstico con evidencia y soluciones seguras autorizadas.",
            },
            {
              id: "history" as const,
              icon: ShieldCheck,
              title: "Historial y Auditoría",
              status: "Operativo",
              desc: "Registro completo de Poma Guardian y restauración verificada.",
            },
            {
              id: "automations" as const,
              icon: Workflow,
              title: "Poma Auto",
              status: "Operativo",
              desc: "Flujos locales con disparadores por hora, intervalo o umbral y acciones personalizables.",
            },
          ].map(({ id, icon: Icon, title, status, desc }) => (
            <button
              key={id}
              type="button"
              onClick={() => setActiveSection(id)}
              className="poma-panel p-4 text-left hover:border-emerald-500/35 hover:bg-obsidian-850 transition-all group"
            >
              <div className="flex items-center justify-between mb-2">
                <Icon className="h-4 w-4 text-emerald-400" />
                <span className="text-[10px] font-medium rounded-full px-2 py-0.5 bg-forest-900 text-emerald-300 border border-emerald-500/20">
                  {status}
                </span>
              </div>
              <div className="text-sm font-semibold text-mist-100 group-hover:text-emerald-200 transition-colors">
                {title}
              </div>
              <p className="mt-1 text-xs text-mist-400 leading-relaxed">{desc}</p>
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}
