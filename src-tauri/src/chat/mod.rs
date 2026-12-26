use crate::db::{ChatProject, ConversationRecord, Database, FolderAccessRequestRecord, MessageRecord};
use crate::error::{PomaError, PomaResult};
use crate::files::FilesService;
use crate::guardian::path_guard::resolve_authorized_path;
use crate::guardian::policy::compute_operation_hash;
use crate::guardian::GuardianEngine;
use crate::providers::registry::ProviderRegistry;
use crate::providers::{tokio_util_compat::CancelFlag, ChatMessagePayload, ChatRequest, ChatStreamChunk};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

pub struct ChatService {
    db: Arc<Database>,
    registry: Arc<ProviderRegistry>,
    guardian: Arc<GuardianEngine>,
    files: Arc<FilesService>,
    active_streams: Arc<Mutex<HashMap<String, CancelFlag>>>,
}

impl ChatService {
    pub fn new(
        db: Arc<Database>,
        registry: Arc<ProviderRegistry>,
        guardian: Arc<GuardianEngine>,
        files: Arc<FilesService>,
    ) -> Self {
        Self {
            db,
            registry,
            guardian,
            files,
            active_streams: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    // --- Projects ---
    pub fn list_projects(&self) -> PomaResult<Vec<ChatProject>> {
        self.db.list_projects()
    }

    pub fn create_project(&self, name: String, description: Option<String>) -> PomaResult<ChatProject> {
        self.db.create_project(&name, description.as_deref().unwrap_or(""))
    }

    pub fn rename_project(&self, id: &str, name: &str) -> PomaResult<()> {
        self.db.rename_project(id, name)
    }

    pub fn delete_project(&self, id: &str) -> PomaResult<()> {
        self.db.delete_project(id)
    }

    // --- Conversations ---
    pub fn list_conversations(&self) -> PomaResult<Vec<ConversationRecord>> {
        self.db.list_conversations()
    }

    pub fn create_conversation(
        &self,
        title: Option<String>,
        provider_id: String,
        model_id: String,
        project_id: Option<String>,
    ) -> PomaResult<ConversationRecord> {
        let system_prompt = "Eres Poma AI, un asistente inteligente de escritorio para Windows enfocado en precisión, eficiencia y seguridad. Responde en español de forma clara y concisa salvo que el usuario pida otro idioma. Nunca afirmes haber modificado archivos o ejecutado comandos sin confirmación explícita a través de Poma Guardian.";
        self.db.create_conversation_in_project(
            title.as_deref().unwrap_or("Nueva conversación"),
            &provider_id,
            &model_id,
            system_prompt,
            project_id.as_deref(),
        )
    }

    pub fn rename_conversation(&self, conversation_id: &str, title: &str) -> PomaResult<()> {
        self.db.update_conversation_title(conversation_id, title)
    }

    pub fn move_conversation_to_project(
        &self,
        conversation_id: &str,
        project_id: Option<String>,
    ) -> PomaResult<()> {
        self.db
            .set_conversation_project(conversation_id, project_id.as_deref())
    }

    pub fn get_messages(&self, conversation_id: &str) -> PomaResult<Vec<MessageRecord>> {
        self.db.get_messages(conversation_id)
    }

    /// Updates ONLY this conversation's model so every chat keeps its own independent model.
    pub fn switch_model(
        &self,
        conversation_id: &str,
        provider_id: &str,
        model_id: &str,
    ) -> PomaResult<()> {
        self.db
            .update_conversation_model(conversation_id, provider_id, model_id)?;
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

    fn build_guardian_filesystem_context(&self, user_text: &str) -> String {
        let folders = self.db.list_authorized_folders().unwrap_or_default();
        let mut ctx = String::from(
            "\n\n[CONTEXTO DE POMA GUARDIAN — ACCESO Y ESCRITURA DE ARCHIVOS]\n\
             Solo tienes acceso real a las carpetas autorizadas listadas abajo.\n\
             1) Si necesitas acceder a carpetas que NO están en la lista de autorizadas, NO inventes su contenido. Solicita permiso al final de tu respuesta:\n\
             [POMA_REQUEST_FOLDERS]\n\
             motivo: <explicación breve>\n\
             rutas: <ruta_absoluta_1> | <ruta_absoluta_2>\n\
             [/POMA_REQUEST_FOLDERS]\n\n\
             2) Si el usuario te pide CREAR o EDITAR un archivo dentro de una carpeta autorizada (que NO sea solo lectura), incluye este bloque exacto en tu respuesta para que Poma Guardian lo guarde realmente en el disco:\n\
             [POMA_WRITE_FILE]\n\
             ruta: <ruta_absoluta_completa_del_archivo>\n\
             contenido:\n\
             <contenido completo del archivo>\n\
             [/POMA_WRITE_FILE]\n\
             Puedes incluir uno o varios bloques [POMA_WRITE_FILE]. Usa siempre la ruta absoluta exacta combinando la carpeta autorizada y el nombre del archivo.\n",
        );

        if folders.is_empty() {
            ctx.push_str("\nCarpetas autorizadas actualmente: NINGUNA.\n");
            return ctx;
        }

        ctx.push_str("\nCarpetas autorizadas actualmente (con listado real):\n");
        for folder in &folders {
            let mode = if folder.read_only { "solo lectura" } else { "lectura y escritura con confirmación" };
            ctx.push_str(&format!("- {} ({}) [{}]\n", folder.path, folder.label, mode));
            let path = Path::new(&folder.path);
            if let Ok(entries) = std::fs::read_dir(path) {
                let mut names: Vec<String> = entries
                    .flatten()
                    .take(25)
                    .map(|e| {
                        let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                        let n = e.file_name().to_string_lossy().into_owned();
                        if is_dir { format!("{n}/") } else { n }
                    })
                    .collect();
                names.sort();
                if !names.is_empty() {
                    ctx.push_str(&format!("  Contenido: {}\n", names.join(", ")));
                }
            }
        }

        // If the user explicitly mentioned a file inside an authorized folder, safely read up to 2 files (max 16 KB each)
        let mut read_count = 0usize;
        for token in user_text.split_whitespace() {
            if read_count >= 2 {
                break;
            }
            let cleaned = token.trim_matches(|c: char| matches!(c, '"' | '\'' | '`' | ',' | ';' | ')' | '('));
            if cleaned.len() < 4 || (!cleaned.contains('/') && !cleaned.contains('\\')) {
                continue;
            }
            let p = Path::new(cleaned);
            if p.is_file() {
                if let Ok((canonical, _folder)) = resolve_authorized_path(cleaned, &folders, false) {
                    if let Ok(bytes) = std::fs::read(&canonical) {
                        if bytes.len() <= 16 * 1024 {
                            if let Ok(text) = String::from_utf8(bytes) {
                                let preview: String = text.chars().take(6000).collect();
                                ctx.push_str(&format!(
                                    "\n[ARCHIVO AUTORIZADO LEÍDO: {}]\n```\n{}\n```\n",
                                    canonical.display(),
                                    preview
                                ));
                                read_count += 1;
                            }
                        }
                    }
                }
            }
        }

        ctx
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
            .get_conversation(&conversation_id)?
            .ok_or_else(|| PomaError::NotFound("Conversación no encontrada".into()))?;

        if model_id.trim().is_empty() {
            return Err(PomaError::Validation(
                "No hay ningún modelo seleccionado. Detecta Ollama y elige un modelo.".into(),
            ));
        }

        if conv.model_id != model_id || conv.provider_id != provider_id {
            self.switch_model(&conversation_id, &provider_id, &model_id)?;
        }

        let latest_user_text = if regenerate {
            self.db.delete_last_assistant_message(&conversation_id)?;
            self.db
                .get_messages(&conversation_id)?
                .into_iter()
                .rev()
                .find(|m| m.role == "user")
                .map(|m| m.content)
                .unwrap_or_default()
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
            trimmed.to_string()
        };

        let history = self.db.get_messages(&conversation_id)?;
        let guardian_ctx = self.build_guardian_filesystem_context(&latest_user_text);
        let full_system = format!("{}{}", conv.system_prompt, guardian_ctx);

        let mut payload = Vec::with_capacity(history.len() + 1);
        payload.push(ChatMessagePayload {
            role: "system".into(),
            content: full_system,
        });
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

        if let Ok(mut map) = self.active_streams.lock() {
            map.remove(&conversation_id);
        }

        match result {
            Ok((text, eval_count, duration_ms)) => {
                // 1) Parse [POMA_WRITE_FILE] blocks (create/edit files in authorized folders)
                let (after_write_text, write_blocks) = parse_write_file_blocks(&text);
                // 2) Parse [POMA_REQUEST_FOLDERS] block
                let (clean_text, folder_req) = parse_folder_request_block(&after_write_text);
                let mut final_text = clean_text;
                let mut kind = classify_message_kind(&final_text);

                if !write_blocks.is_empty() {
                    let write_mode = self
                        .db
                        .get_tool_permission("files.write")
                        .unwrap_or_else(|_| "ask".into());
                    let authorized_folders = self.db.list_authorized_folders().unwrap_or_default();

                    for (file_path, file_content) in write_blocks {
                        match resolve_authorized_path(&file_path, &authorized_folders, true) {
                            Ok(_) => {
                                if write_mode == "deny" {
                                    final_text.push_str(&format!(
                                        "\n\n> **Bloqueado por Poma Guardian:** `files.write` está en modo *Bloquear* para `{file_path}`."
                                    ));
                                } else if write_mode == "allow" {
                                    // Auto-approved mode ("No preguntar (no recomendado)"): still creates backup & audit log!
                                    match self.files.request_write_file(&file_path, &file_content) {
                                        Ok(auth) => {
                                            if self
                                                .guardian
                                                .approve_authorization(&auth.id, &auth.operation_hash)
                                                .is_ok()
                                            {
                                                match self.files.execute_write_file(&auth.id, &file_path, &file_content) {
                                                    Ok(_) => {
                                                        kind = "execution";
                                                        final_text.push_str(&format!(
                                                            "\n\n> **Archivo guardado por Poma Guardian:** `{file_path}`"
                                                        ));
                                                    }
                                                    Err(e) => {
                                                        final_text.push_str(&format!(
                                                            "\n\n> **Error al guardar `{file_path}`:** {e}"
                                                        ));
                                                    }
                                                }
                                            }
                                        }
                                        Err(e) => {
                                            final_text.push_str(&format!(
                                                "\n\n> **No se pudo preparar escritura en `{file_path}`:** {e}"
                                            ));
                                        }
                                    }
                                } else {
                                    // Default "ask": prepare Guardian authorization and prompt user in UI modal
                                    match self.files.request_write_file(&file_path, &file_content) {
                                        Ok(auth) => {
                                            kind = "action_proposal";
                                            let _ = app.emit(
                                                "poma://ai-write-request",
                                                serde_json::json!({
                                                    "conversation_id": conversation_id,
                                                    "file_path": file_path,
                                                    "content": file_content,
                                                    "auth": auth,
                                                }),
                                            );
                                            final_text.push_str(&format!(
                                                "\n\n> **Propuesta de escritura enviada a Poma Guardian:** `{file_path}` (confirma en la ventana emergente para crear/guardar el archivo)."
                                            ));
                                        }
                                        Err(e) => {
                                            final_text.push_str(&format!(
                                                "\n\n> **No se pudo proponer escritura en `{file_path}`:** {e}"
                                            ));
                                        }
                                    }
                                }
                            }
                            Err(e) => {
                                // Parent folder not authorized or read-only -> auto-request access in Poma Guardian!
                                if let Some(parent) = Path::new(&file_path).parent() {
                                    let parent_str = parent.to_string_lossy().into_owned();
                                    if !parent_str.is_empty() {
                                        if let Ok(req_rec) = self.db.create_folder_access_request(
                                            &conversation_id,
                                            &format!("Crear/editar el archivo {file_path}"),
                                            &[parent_str],
                                        ) {
                                            let _ = app.emit("poma://folder-access-request", &req_rec);
                                        }
                                    }
                                }
                                kind = "action_proposal";
                                final_text.push_str(&format!(
                                    "\n\n> **Acceso requerido en Poma Guardian:** {e}. Se ha enviado una solicitud para autorizar la carpeta."
                                ));
                            }
                        }
                    }
                }

                if let Some((reason, paths)) = folder_req {
                    let authorized: Vec<String> = self
                        .db
                        .list_authorized_folders()
                        .unwrap_or_default()
                        .into_iter()
                        .map(|f| f.path.to_lowercase())
                        .collect();
                    let missing: Vec<String> = paths
                        .into_iter()
                        .filter(|p| !authorized.iter().any(|a| a == &p.to_lowercase()))
                        .collect();

                    if !missing.is_empty() {
                        if let Ok(req_rec) = self
                            .db
                            .create_folder_access_request(&conversation_id, &reason, &missing)
                        {
                            let _ = app.emit("poma://folder-access-request", &req_rec);
                            kind = "action_proposal";
                            final_text.push_str(&format!(
                                "\n\n> **Solicitud enviada a Poma Guardian:** el modelo ha pedido acceso a {} carpeta(s). Ve a la pestaña **Poma Guardian** para autorizar todas, algunas o ninguna.",
                                missing.len()
                            ));
                        }
                    }
                }

                let saved = self.db.add_message(
                    &conversation_id,
                    "assistant",
                    kind,
                    &final_text,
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
            Err(err) => {
                let msg = format!("Error al generar respuesta: {err}");
                let _ = self.db.add_message(
                    &conversation_id,
                    "assistant",
                    "error",
                    &msg,
                    Some(&model_id),
                    None,
                    None,
                );
                let _ = app.emit(
                    "poma://chat-error",
                    serde_json::json!({ "conversation_id": conversation_id, "error": msg }),
                );
                Err(err)
            }
        }
    }

    pub async fn resolve_folder_access_request(
        &self,
        app: AppHandle,
        request_id: String,
        approved_paths: Vec<String>,
        read_only: bool,
    ) -> PomaResult<FolderAccessRequestRecord> {
        let req = self
            .db
            .get_folder_access_request(&request_id)?
            .ok_or_else(|| PomaError::NotFound("Solicitud de carpetas no encontrada".into()))?;

        let mut actually_approved = Vec::new();
        let mut denied = Vec::new();

        for path in &req.requested_paths {
            if approved_paths.iter().any(|p| p == path) {
                let p = Path::new(path);
                let norm = std::fs::canonicalize(p)
                    .map(|c| c.to_string_lossy().into_owned())
                    .unwrap_or_else(|_| path.clone());
                let label = p
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Carpeta autorizada".into());
                let _ = self.db.add_authorized_folder(&norm, &label, read_only);
                actually_approved.push(norm);
            } else {
                denied.push(path.clone());
            }
        }

        let resolved = self
            .db
            .resolve_folder_access_request(&request_id, &actually_approved, &denied)?;

        let summary = format!(
            "Solicitud de carpetas resuelta: {} aprobada(s), {} denegada(s).",
            actually_approved.len(),
            denied.len()
        );
        let op_hash = compute_operation_hash("files.read", "folder_access_decision", &request_id, &summary);
        let _ = self.db.insert_audit(
            "user",
            "files.read",
            "folder_access_decision",
            None,
            &op_hash,
            "medium",
            if actually_approved.is_empty() { "denied" } else { "approved" },
            &summary,
            None,
            None,
        );

        let _ = app.emit("poma://folder-access-resolved", &resolved);

        // Automatically inform the model in the originating conversation so it can continue
        // with the granted folders, or explain why it needs the denied ones and ask again.
        if let Ok(Some(conv)) = self.db.get_conversation(&req.conversation_id) {
            let followup = format!(
                "[DECISIÓN DE POMA GUARDIAN]\n\
                 Carpetas autorizadas: {}\n\
                 Carpetas denegadas: {}\n\n\
                 Continúa con la tarea usando exclusivamente las carpetas autorizadas. \
                 Si no es posible completarla sin alguna carpeta denegada, explica claramente por qué la necesitas y vuelve a solicitarla con [POMA_REQUEST_FOLDERS].",
                if actually_approved.is_empty() {
                    "ninguna".to_string()
                } else {
                    actually_approved.join(", ")
                },
                if denied.is_empty() {
                    "ninguna".to_string()
                } else {
                    denied.join(", ")
                }
            );
            let _ = self
                .send_message(
                    app,
                    conv.id,
                    followup,
                    conv.provider_id,
                    conv.model_id,
                    false,
                )
                .await;
        }

        Ok(resolved)
    }
}

pub fn parse_folder_request_block(text: &str) -> (String, Option<(String, Vec<String>)>) {
    let start_tag = "[POMA_REQUEST_FOLDERS]";
    let end_tag = "[/POMA_REQUEST_FOLDERS]";
    let Some(start) = text.find(start_tag) else {
        return (text.to_string(), None);
    };
    let rest = &text[start + start_tag.len()..];
    let Some(end_rel) = rest.find(end_tag) else {
        return (text.to_string(), None);
    };
    let block = &rest[..end_rel];
    let mut reason = "El modelo solicitó acceso para completar tu petición.".to_string();
    let mut paths: Vec<String> = Vec::new();

    for line in block.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_lowercase();
        if lower.starts_with("motivo:") {
            let r = trimmed[7..].trim();
            if !r.is_empty() {
                reason = r.to_string();
            }
        } else if lower.starts_with("rutas:") {
            let raw = trimmed[6..].trim();
            for p in raw.split('|') {
                let cp = p.trim().trim_matches(|c: char| matches!(c, '"' | '\'' | '`'));
                if !cp.is_empty() {
                    paths.push(cp.to_string());
                }
            }
        }
    }

    let before = text[..start].trim_end();
    let after = rest[end_rel + end_tag.len()..].trim_start();
    let clean = match (before.is_empty(), after.is_empty()) {
        (true, true) => String::new(),
        (false, true) => before.to_string(),
        (true, false) => after.to_string(),
        (false, false) => format!("{before}\n\n{after}"),
    };

    if paths.is_empty() {
        (clean, None)
    } else {
        (clean, Some((reason, paths)))
    }
}

pub fn parse_write_file_blocks(text: &str) -> (String, Vec<(String, String)>) {
    let start_tag = "[POMA_WRITE_FILE]";
    let end_tag = "[/POMA_WRITE_FILE]";
    let mut remaining = text;
    let mut clean_parts: Vec<&str> = Vec::new();
    let mut blocks: Vec<(String, String)> = Vec::new();

    while let Some(start) = remaining.find(start_tag) {
        let before = &remaining[..start];
        if !before.trim().is_empty() {
            clean_parts.push(before.trim_end());
        }
        let after_start = &remaining[start + start_tag.len()..];
        let Some(end_rel) = after_start.find(end_tag) else {
            clean_parts.push(&remaining[start..]);
            remaining = "";
            break;
        };
        let body = &after_start[..end_rel];
        let mut path = String::new();
        let mut content_lines: Vec<&str> = Vec::new();
        let mut in_content = false;

        for line in body.lines() {
            if in_content {
                content_lines.push(line);
                continue;
            }
            let trimmed = line.trim();
            let lower = trimmed.to_lowercase();
            if lower.starts_with("ruta:") {
                path = trimmed[5..]
                    .trim()
                    .trim_matches(|c: char| matches!(c, '"' | '\'' | '`'))
                    .to_string();
            } else if lower.starts_with("contenido:") {
                in_content = true;
                let rest = trimmed[10..].trim();
                if !rest.is_empty() {
                    content_lines.push(rest);
                }
            }
        }
        if !path.is_empty() {
            blocks.push((path, content_lines.join("\n")));
        }
        remaining = &after_start[end_rel + end_tag.len()..];
    }

    if !remaining.trim().is_empty() {
        clean_parts.push(remaining.trim_start());
    }

    (clean_parts.join("\n\n"), blocks)
}

fn classify_message_kind(text: &str) -> &'static str {
    let lower = text.to_lowercase();
    if lower.contains("plan:") || lower.contains("paso 1") || lower.contains("## plan") {
        "plan"
    } else if lower.contains("propuesta de acción") || lower.contains("requiere autorización") {
        "action_proposal"
    } else {
        "response"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_folder_request_block() {
        let raw = "Para revisar tu proyecto necesito leer esas dos carpetas.\n\n\
[POMA_REQUEST_FOLDERS]\n\
motivo: Analizar el código fuente y las pruebas\n\
rutas: C:\\Users\\Daniel\\ProyectoA | C:\\Users\\Daniel\\Docs\n\
[/POMA_REQUEST_FOLDERS]";
        let (clean, parsed) = parse_folder_request_block(raw);
        assert_eq!(clean, "Para revisar tu proyecto necesito leer esas dos carpetas.");
        let (reason, paths) = parsed.expect("should parse folder request");
        assert_eq!(reason, "Analizar el código fuente y las pruebas");
        assert_eq!(paths, vec!["C:\\Users\\Daniel\\ProyectoA", "C:\\Users\\Daniel\\Docs"]);
    }

    #[test]
    fn test_parse_write_file_blocks() {
        let raw = "Voy a crear el archivo ahora.\n\n\
[POMA_WRITE_FILE]\n\
ruta: C:\\Users\\Daniel\\Notas\\hola.txt\n\
contenido:\n\
Hola mundo\n\
Segunda linea\n\
[/POMA_WRITE_FILE]";
        let (clean, blocks) = parse_write_file_blocks(raw);
        assert_eq!(clean, "Voy a crear el archivo ahora.");
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].0, "C:\\Users\\Daniel\\Notas\\hola.txt");
        assert_eq!(blocks[0].1, "Hola mundo\nSegunda linea");
    }
}
