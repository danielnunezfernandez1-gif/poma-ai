use crate::db::{ConversationRecord, Database, MessageRecord};
use crate::error::{PomaError, PomaResult};
use crate::providers::registry::ProviderRegistry;
use crate::providers::{tokio_util_compat::CancelFlag, ChatMessagePayload, ChatRequest, ChatStreamChunk};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

pub struct ChatService {
    db: Arc<Database>,
    registry: Arc<ProviderRegistry>,
    active_streams: Arc<Mutex<HashMap<String, CancelFlag>>>,
}

impl ChatService {
    pub fn new(db: Arc<Database>, registry: Arc<ProviderRegistry>) -> Self {
        Self {
            db,
            registry,
            active_streams: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn list_conversations(&self) -> PomaResult<Vec<ConversationRecord>> {
        self.db.list_conversations()
    }

    pub fn create_conversation(
        &self,
        title: Option<String>,
        provider_id: String,
        model_id: String,
    ) -> PomaResult<ConversationRecord> {
        let system_prompt = "Eres Poma AI, un asistente inteligente de escritorio para Windows enfocado en precisión, eficiencia y seguridad. Responde en español de forma clara y concisa salvo que el usuario pida otro idioma. Nunca afirmes haber modificado archivos o ejecutado comandos sin confirmación explícita a través de Poma Guardian.";
        self.db.create_conversation(
            title.as_deref().unwrap_or("Nueva conversación"),
            &provider_id,
            &model_id,
            system_prompt,
        )
    }

    pub fn get_messages(&self, conversation_id: &str) -> PomaResult<Vec<MessageRecord>> {
        self.db.get_messages(conversation_id)
    }

    pub fn switch_model(
        &self,
        conversation_id: &str,
        provider_id: &str,
        model_id: &str,
    ) -> PomaResult<()> {
        self.db
            .update_conversation_model(conversation_id, provider_id, model_id)?;
        self.db.set_setting("last_selected_provider", provider_id)?;
        self.db.set_setting("last_selected_model", model_id)?;
        Ok(())
    }

    pub fn delete_conversation(&self, conversation_id: &str) -> PomaResult<()> {
        self.cancel_generation(conversation_id)?;
        self.db.delete_conversation(conversation_id)
    }

    pub fn cancel_generation(&self, conversation_id: &str) -> PomaResult<()> {
        let mut map = self
            .active_streams
            .lock()
            .map_err(|_| PomaError::Io("Stream lock poisoned".into()))?;
        if let Some(flag) = map.remove(conversation_id) {
            flag.cancel();
        }
        Ok(())
    }

    pub async fn send_message(
        &self,
        app: AppHandle,
        conversation_id: String,
        content: String,
        provider_id: String,
        model_id: String,
        regenerate: bool,
    ) -> PomaResult<MessageRecord> {
        let conv = self
            .db
            .list_conversations()?
            .into_iter()
            .find(|c| c.id == conversation_id)
            .ok_or_else(|| PomaError::NotFound("Conversación no encontrada".into()))?;

        if model_id.trim().is_empty() {
            return Err(PomaError::Validation(
                "No hay ningún modelo seleccionado. Detecta Ollama y elige un modelo.".into(),
            ));
        }

        // Update active model cleanly without losing conversation history
        if conv.model_id != model_id || conv.provider_id != provider_id {
            self.switch_model(&conversation_id, &provider_id, &model_id)?;
        }

        if regenerate {
            self.db.delete_last_assistant_message(&conversation_id)?;
        } else {
            let trimmed = content.trim();
            if trimmed.is_empty() {
                return Err(PomaError::Validation("El mensaje no puede estar vacío.".into()));
            }
            self.db
                .add_message(&conversation_id, "user", "response", trimmed, Some(&model_id), None, None)?;

            if conv.message_count == 0 {
                let short_title: String = trimmed.chars().take(48).collect();
                let title = if trimmed.chars().count() > 48 {
                    format!("{short_title}…")
                } else {
                    short_title
                };
                let _ = self.db.update_conversation_title(&conversation_id, &title);
            }
        }

        let history = self.db.get_messages(&conversation_id)?;
        let mut payload = Vec::with_capacity(history.len() + 1);
        if !conv.system_prompt.is_empty() {
            payload.push(ChatMessagePayload {
                role: "system".into(),
                content: conv.system_prompt,
            });
        }
        for msg in history {
            if msg.kind == "error" {
                continue;
            }
            payload.push(ChatMessagePayload {
                role: msg.role,
                content: msg.content,
            });
        }

        let cancel = CancelFlag::new();
        {
            let mut map = self
                .active_streams
                .lock()
                .map_err(|_| PomaError::Io("Stream lock poisoned".into()))?;
            if let Some(prev) = map.insert(conversation_id.clone(), cancel.clone()) {
                prev.cancel();
            }
        }

        let provider = self.registry.get_provider(&provider_id)?;
        let conv_id_emit = conversation_id.clone();
        let model_emit = model_id.clone();
        let app_emit = app.clone();

        let result = provider
            .stream_chat(
                ChatRequest {
                    model: model_id.clone(),
                    messages: payload,
                    temperature: Some(0.4),
                },
                cancel,
                Box::new(move |delta, done, eval_count, duration_ms| {
                    let _ = app_emit.emit(
                        "poma://chat-chunk",
                        ChatStreamChunk {
                            conversation_id: conv_id_emit.clone(),
                            delta,
                            done,
                            eval_count,
                            duration_ms,
                            model: model_emit.clone(),
                        },
                    );
                }),
            )
            .await;

        // Clean up active stream handle
        if let Ok(mut map) = self.active_streams.lock() {
            map.remove(&conversation_id);
        }

        match result {
            Ok((text, eval_count, duration_ms)) => {
                let kind = classify_message_kind(&text);
                let saved = self.db.add_message(
                    &conversation_id,
                    "assistant",
                    kind,
                    &text,
                    Some(&model_id),
                    eval_count,
                    duration_ms,
                )?;
                Ok(saved)
            }
            Err(PomaError::Cancelled) => {
                let _ = app.emit(
                    "poma://chat-cancelled",
                    serde_json::json!({ "conversation_id": conversation_id }),
                );
                Err(PomaError::Cancelled)
            }
            Err(e) => {
                let err_msg = e.to_string();
                let _ = self.db.add_message(
                    &conversation_id,
                    "assistant",
                    "error",
                    &err_msg,
                    Some(&model_id),
                    None,
                    None,
                );
                let _ = app.emit(
                    "poma://chat-error",
                    serde_json::json!({ "conversation_id": conversation_id, "error": err_msg }),
                );
                Err(e)
            }
        }
    }
}

fn classify_message_kind(text: &str) -> &'static str {
    let lower = text.to_lowercase();
    if lower.contains("propuesta de acción") || lower.contains("acción propuesta") {
        "proposal"
    } else if lower.contains("plan de acción") || (lower.contains("paso 1") && lower.contains("paso 2")) {
        "plan"
    } else {
        "response"
    }
}
