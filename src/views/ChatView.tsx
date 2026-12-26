import {
  AlertCircle,
  Check,
  Copy,
  MessageSquarePlus,
  RotateCcw,
  Send,
  Square,
  Trash2,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { MarkdownView } from "../components/MarkdownView";
import { formatShortError } from "../lib/format";
import { api } from "../lib/tauri";
import type { ConversationRecord, MessageRecord } from "../lib/types";
import { useApp } from "../store/appStore";

function kindBadge(kind: MessageRecord["kind"]) {
  if (kind === "plan") {
    return (
      <span className="rounded px-1.5 py-0.5 text-[10px] font-medium bg-emerald-500/15 text-emerald-300 border border-emerald-500/25">
        Plan
      </span>
    );
  }
  if (kind === "proposal") {
    return (
      <span className="rounded px-1.5 py-0.5 text-[10px] font-medium bg-amber-500/15 text-amber-300 border border-amber-500/25">
        Propuesta de acción
      </span>
    );
  }
  if (kind === "execution") {
    return (
      <span className="rounded px-1.5 py-0.5 text-[10px] font-medium bg-forest-800 text-emerald-200 border border-emerald-500/30">
        Resultado
      </span>
    );
  }
  if (kind === "error") {
    return (
      <span className="rounded px-1.5 py-0.5 text-[10px] font-medium bg-red-500/15 text-red-300 border border-red-500/30">
        Error
      </span>
    );
  }
  return null;
}

export function ChatView() {
  const {
    nativeReady,
    selectedProviderId,
    selectedModelId,
    ollamaStatus,
    pushToast,
    setActiveSection,
    refreshOverview,
  } = useApp();

  const [conversations, setConversations] = useState<ConversationRecord[]>([]);
  const [activeConvId, setActiveConvId] = useState<string | null>(null);
  const [messages, setMessages] = useState<MessageRecord[]>([]);
  const [input, setInput] = useState("");
  const [streaming, setStreaming] = useState(false);
  const [streamingText, setStreamingText] = useState("");
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const endRef = useRef<HTMLDivElement>(null);

  const loadConversations = useCallback(async () => {
    if (!nativeReady) return;
    try {
      const list = await api.listConversations();
      setConversations(list);
      setActiveConvId((prev) => prev ?? list[0]?.id ?? null);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  }, [nativeReady, pushToast]);

  const loadMessages = useCallback(
    async (convId: string) => {
      if (!nativeReady) return;
      try {
        const msgs = await api.getMessages(convId);
        setMessages(msgs);
      } catch (err) {
        pushToast("error", formatShortError(err));
      }
    },
    [nativeReady, pushToast]
  );

  useEffect(() => {
    void loadConversations();
  }, [loadConversations]);

  useEffect(() => {
    if (activeConvId) {
      void loadMessages(activeConvId);
    } else {
      setMessages([]);
    }
  }, [activeConvId, loadMessages]);

  useEffect(() => {
    endRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages, streamingText]);

  useEffect(() => {
    let unlistenChunk: (() => void) | undefined;
    let unlistenErr: (() => void) | undefined;
    let unlistenCancel: (() => void) | undefined;

    void api
      .onChatChunk((chunk) => {
        if (chunk.conversation_id === activeConvId) {
          if (chunk.delta) {
            setStreamingText((prev) => prev + chunk.delta);
          }
        }
      })
      .then((fn) => (unlistenChunk = fn));

    void api
      .onChatError((payload) => {
        if (payload.conversation_id === activeConvId) {
          setStreaming(false);
          setStreamingText("");
        }
      })
      .then((fn) => (unlistenErr = fn));

    void api
      .onChatCancelled((payload) => {
        if (payload.conversation_id === activeConvId) {
          setStreaming(false);
          setStreamingText("");
        }
      })
      .then((fn) => (unlistenCancel = fn));

    return () => {
      unlistenChunk?.();
      unlistenErr?.();
      unlistenCancel?.();
    };
  }, [activeConvId]);

  const handleNewConversation = async () => {
    if (!nativeReady) {
      pushToast("warning", "Requiere ejecutar Poma AI como aplicación de escritorio.");
      return;
    }
    try {
      const conv = await api.createConversation(null, selectedProviderId, selectedModelId);
      setConversations((prev) => [conv, ...prev]);
      setActiveConvId(conv.id);
      setMessages([]);
      void refreshOverview();
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const handleDeleteConversation = async (id: string) => {
    try {
      await api.deleteConversation(id);
      setConversations((prev) => {
        const next = prev.filter((c) => c.id !== id);
        if (activeConvId === id) {
          setActiveConvId(next[0]?.id ?? null);
        }
        return next;
      });
      void refreshOverview();
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const dispatchMessage = async (text: string, regenerate = false) => {
    if (!nativeReady) {
      pushToast("warning", "Chat local disponible solo en la app nativa Tauri.");
      return;
    }
    if (!selectedModelId) {
      pushToast("warning", "Selecciona primero un modelo detectado en Ollama.");
      return;
    }

    let convId = activeConvId;
    if (!convId) {
      const conv = await api.createConversation(null, selectedProviderId, selectedModelId);
      setConversations((prev) => [conv, ...prev]);
      setActiveConvId(conv.id);
      convId = conv.id;
    }

    setStreaming(true);
    setStreamingText("");
    if (!regenerate) {
      setInput("");
      const optimistic: MessageRecord = {
        id: `temp-${Date.now()}`,
        conversation_id: convId,
        role: "user",
        kind: "response",
        content: text,
        model_id: selectedModelId,
        eval_count: null,
        duration_ms: null,
        created_at: new Date().toISOString(),
      };
      setMessages((prev) => [...prev, optimistic]);
    } else {
      setMessages((prev) => {
        const copy = [...prev];
        if (copy[copy.length - 1]?.role === "assistant") {
          copy.pop();
        }
        return copy;
      });
    }

    try {
      await api.sendChatMessage(convId, text, selectedProviderId, selectedModelId, regenerate);
      await loadMessages(convId);
      await loadConversations();
      void refreshOverview();
    } catch (err) {
      const msg = formatShortError(err);
      if (!msg.toLowerCase().includes("cancel")) {
        pushToast("error", msg);
      }
      await loadMessages(convId);
    } finally {
      setStreaming(false);
      setStreamingText("");
    }
  };

  const handleStop = async () => {
    if (!activeConvId) return;
    try {
      await api.cancelChatGeneration(activeConvId);
    } catch (err) {
      pushToast("error", formatShortError(err));
    }
  };

  const copyMessage = async (m: MessageRecord) => {
    try {
      await navigator.clipboard.writeText(m.content);
      setCopiedId(m.id);
      window.setTimeout(() => setCopiedId(null), 1500);
    } catch {
      // ignore
    }
  };

  return (
    <div className="flex h-[calc(100vh-108px)] min-h-[480px] gap-4 max-w-[1400px] mx-auto">
      {/* Conversations list */}
      <aside className="w-[240px] shrink-0 poma-panel flex flex-col overflow-hidden">
        <div className="p-3 border-b border-emerald-500/10">
          <button
            type="button"
            onClick={() => void handleNewConversation()}
            className="poma-btn-primary w-full !py-2 !text-xs"
          >
            <MessageSquarePlus className="h-3.5 w-3.5" />
            Nueva conversación
          </button>
        </div>

        <div className="flex-1 overflow-y-auto p-2 space-y-1">
          {conversations.length === 0 ? (
            <p className="px-2 py-6 text-center text-xs text-mist-500">
              Aún no hay conversaciones guardadas.
            </p>
          ) : (
            conversations.map((c) => {
              const active = c.id === activeConvId;
              return (
                <div
                  key={c.id}
                  className={`group flex items-center gap-1.5 rounded-lg px-2.5 py-2 cursor-pointer transition-colors ${
                    active ? "bg-forest-800/80 text-emerald-200" : "text-mist-300 hover:bg-obsidian-800"
                  }`}
                  onClick={() => setActiveConvId(c.id)}
                >
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-xs font-medium">{c.title}</div>
                    <div className="truncate text-[10px] text-mist-500 font-mono">
                      {c.model_id || "Sin modelo"}
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      void handleDeleteConversation(c.id);
                    }}
                    title="Eliminar conversación"
                    className="opacity-0 group-hover:opacity-100 rounded p-1 text-mist-400 hover:text-red-300 transition-opacity"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              );
            })
          )}
        </div>
      </aside>

      {/* Main chat pane */}
      <section className="flex-1 min-w-0 poma-panel flex flex-col overflow-hidden">
        {!ollamaStatus?.reachable && (
          <div className="flex items-center justify-between gap-3 border-b border-amber-500/20 bg-amber-950/25 px-4 py-2 text-xs text-amber-200">
            <span className="flex items-center gap-2">
              <AlertCircle className="h-4 w-4 shrink-0" />
              Ollama no responde. Puedes consultar tu historial o ajustar la conexión en Configuración.
            </span>
            <button
              type="button"
              onClick={() => setActiveSection("settings")}
              className="underline hover:text-amber-100 shrink-0"
            >
              Configurar
            </button>
          </div>
        )}

        <div className="flex-1 overflow-y-auto p-5 space-y-4">
          {messages.length === 0 && !streamingText ? (
            <div className="flex h-full flex-col items-center justify-center text-center space-y-2 py-12">
              <img src="/poma-logo.svg" alt="" className="h-12 w-12 opacity-90" />
              <h3 className="text-base font-semibold text-mist-100">
                ¿En qué trabajamos hoy?
              </h3>
              <p className="max-w-md text-xs text-mist-400 leading-relaxed">
                Puedes cambiar de modelo en cualquier momento desde el selector superior sin perder
                el contexto de esta conversación.
              </p>
            </div>
          ) : (
            messages.map((m, idx) => {
              const isUser = m.role === "user";
              const isLastAssistant = !isUser && idx === messages.length - 1;
              return (
                <div
                  key={m.id}
                  className={`flex flex-col ${isUser ? "items-end" : "items-start"}`}
                >
                  <div
                    className={`max-w-[82%] rounded-xl px-4 py-3 ${
                      isUser
                        ? "bg-forest-800/80 text-mist-100 border border-emerald-500/20"
                        : m.kind === "error"
                        ? "bg-red-950/35 text-red-200 border border-red-500/30"
                        : "bg-obsidian-950/90 text-mist-100 border border-emerald-500/12"
                    }`}
                  >
                    <div className="mb-1.5 flex items-center gap-2 text-[10px] text-mist-400">
                      <span className="font-semibold text-mist-300">
                        {isUser ? "Tú" : "Poma AI"}
                      </span>
                      {!isUser && m.model_id && (
                        <span className="font-mono text-mist-500">{m.model_id}</span>
                      )}
                      {kindBadge(m.kind)}
                    </div>
                    {isUser ? (
                      <div className="text-sm whitespace-pre-wrap leading-relaxed">{m.content}</div>
                    ) : (
                      <MarkdownView content={m.content} />
                    )}
                    {!isUser && (
                      <div className="mt-2.5 flex items-center justify-between gap-4 border-t border-emerald-500/10 pt-2 text-[10px] text-mist-500">
                        <div className="flex items-center gap-3">
                          {m.eval_count != null && <span>{m.eval_count} tokens</span>}
                          {m.duration_ms != null && <span>{(m.duration_ms / 1000).toFixed(2)}s</span>}
                        </div>
                        <div className="flex items-center gap-1.5">
                          <button
                            type="button"
                            onClick={() => void copyMessage(m)}
                            className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 hover:bg-obsidian-800 hover:text-emerald-300 transition-colors"
                          >
                            {copiedId === m.id ? (
                              <Check className="h-3 w-3 text-emerald-400" />
                            ) : (
                              <Copy className="h-3 w-3" />
                            )}
                            {copiedId === m.id ? "Copiado" : "Copiar"}
                          </button>
                          {isLastAssistant && !streaming && (
                            <button
                              type="button"
                              onClick={() => void dispatchMessage("", true)}
                              className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 hover:bg-obsidian-800 hover:text-emerald-300 transition-colors"
                            >
                              <RotateCcw className="h-3 w-3" />
                              Regenerar
                            </button>
                          )}
                        </div>
                      </div>
                    )}
                  </div>
                </div>
              );
            })
          )}

          {streaming && (
            <div className="flex flex-col items-start">
              <div className="max-w-[82%] rounded-xl px-4 py-3 bg-obsidian-950/90 border border-emerald-500/25">
                <div className="mb-1.5 flex items-center gap-2 text-[10px] text-emerald-300">
                  <span className="h-1.5 w-1.5 rounded-full bg-emerald-400 animate-pulse" />
                  <span>Generando con {selectedModelId}</span>
                </div>
                {streamingText ? (
                  <MarkdownView content={streamingText} />
                ) : (
                  <span className="text-xs text-mist-400">Esperando respuesta del modelo…</span>
                )}
              </div>
            </div>
          )}
          <div ref={endRef} />
        </div>

        {/* Composer */}
        <div className="border-t border-emerald-500/10 bg-obsidian-950/80 p-3">
          <div className="flex items-end gap-2">
            <textarea
              value={input}
              onChange={(e) => setInput(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.shiftKey) {
                  e.preventDefault();
                  if (!streaming && input.trim()) {
                    void dispatchMessage(input);
                  }
                }
              }}
              rows={2}
              placeholder={
                selectedModelId
                  ? `Escribe un mensaje para ${selectedModelId} (Enter para enviar, Shift+Enter nueva línea)...`
                  : "Conecta Ollama y elige un modelo para comenzar..."
              }
              className="poma-input resize-none min-h-[46px] max-h-36"
            />
            {streaming ? (
              <button
                type="button"
                onClick={() => void handleStop()}
                className="poma-btn-danger shrink-0 h-[46px]"
              >
                <Square className="h-3.5 w-3.5 fill-current" />
                Detener
              </button>
            ) : (
              <button
                type="button"
                disabled={!input.trim() || !selectedModelId}
                onClick={() => void dispatchMessage(input)}
                className="poma-btn-primary shrink-0 h-[46px]"
              >
                <Send className="h-4 w-4" />
                Enviar
              </button>
            )}
          </div>
        </div>
      </section>
    </div>
  );
}
