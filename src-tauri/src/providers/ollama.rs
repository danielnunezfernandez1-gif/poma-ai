use crate::error::{PomaError, PomaResult};
use crate::providers::{
    tokio_util_compat::CancelFlag, AIProvider, BoxFuture, ChatRequest, ModelCapabilities,
    ModelInfo, ProviderStatus,
};
use chrono::Utc;
use futures_util::StreamExt;
use reqwest::Client;
use serde::Deserialize;
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const DEFAULT_OLLAMA_URL: &str = "http://localhost:11434";

pub struct OllamaProvider {
    id: String,
    name: String,
    base_url: String,
    client: Client,
}

#[derive(Debug, Deserialize)]
struct OllamaVersionResp {
    version: String,
}

#[derive(Debug, Deserialize)]
struct OllamaTagsResp {
    #[serde(default)]
    models: Vec<OllamaTagModel>,
}

#[derive(Debug, Deserialize)]
struct OllamaTagModel {
    name: String,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    modified_at: Option<String>,
    #[serde(default)]
    size: Option<u64>,
    #[serde(default)]
    details: Option<OllamaModelDetails>,
}

#[derive(Debug, Deserialize)]
struct OllamaModelDetails {
    #[serde(default)]
    family: Option<String>,
    #[serde(default)]
    parameter_size: Option<String>,
    #[serde(default)]
    quantization_level: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OllamaPsResp {
    #[serde(default)]
    models: Vec<OllamaPsModel>,
}

#[derive(Debug, Deserialize)]
struct OllamaPsModel {
    name: String,
    #[serde(default)]
    size_vram: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct OllamaShowResp {
    #[serde(default)]
    capabilities: Vec<String>,
    #[serde(default)]
    model_info: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct OllamaChatChunk {
    #[serde(default)]
    message: Option<OllamaChunkMessage>,
    #[serde(default)]
    done: bool,
    #[serde(default)]
    eval_count: Option<i64>,
    #[serde(default)]
    total_duration: Option<u64>,
    #[serde(default)]
    error: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OllamaChunkMessage {
    #[serde(default)]
    content: String,
}

impl OllamaProvider {
    pub fn new(id: String, name: String, base_url: String) -> PomaResult<Self> {
        let cleaned = normalize_url(&base_url)?;
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(300))
            .pool_max_idle_per_host(2)
            .build()?;
        Ok(Self {
            id,
            name,
            base_url: cleaned,
            client,
        })
    }

    async fn detect_cli_installed() -> Option<bool> {
        let output = tokio::time::timeout(
            Duration::from_secs(2),
            {
                let mut cmd = tokio::process::Command::new("ollama");
                cmd.arg("--version");
                #[cfg(target_os = "windows")]
                {
                    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
                }
                cmd.output()
            },
        )
        .await;

        match output {
            Ok(Ok(o)) => Some(o.status.success()),
            Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => Some(false),
            _ => None,
        }
    }

    pub async fn start_local_service(base_url: &str) -> PomaResult<String> {
        let cleaned = normalize_url(base_url)?;
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(3))
            .build()?;

        // Check if already running
        if let Ok(r) = client.get(format!("{cleaned}/api/version")).send().await {
            if r.status().is_success() {
                return Ok("Ollama ya estaba en ejecución y respondiendo.".to_string());
            }
        }

        // Resolve executable path (on Windows prefer GUI 'ollama app.exe' so zero CMD consoles ever appear)
        let mut spawned = false;
        let mut last_err = String::new();

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
                let gui_app = format!("{local_app}\\Programs\\Ollama\\ollama app.exe");
                if std::path::Path::new(&gui_app).exists() {
                    let mut cmd = std::process::Command::new(&gui_app);
                    cmd.stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .creation_flags(0x08000000); // CREATE_NO_WINDOW
                    if cmd.spawn().is_ok() {
                        spawned = true;
                    }
                }
            }
        }

        if !spawned {
            #[allow(unused_mut)]
            let mut candidates: Vec<String> = vec!["ollama".to_string()];
            #[cfg(target_os = "windows")]
            {
                if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
                    let win_path = format!("{local_app}\\Programs\\Ollama\\ollama.exe");
                    if std::path::Path::new(&win_path).exists() {
                        candidates.insert(0, win_path);
                    }
                }
            }

            for bin in &candidates {
                let mut cmd = std::process::Command::new(bin);
                cmd.arg("serve")
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null());
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    // CREATE_NO_WINDOW only (without DETACHED_PROCESS, which causes child processes to spawn visible consoles)
                    cmd.creation_flags(0x08000000);
                }
                match cmd.spawn() {
                    Ok(_child) => {
                        spawned = true;
                        break;
                    }
                    Err(e) => {
                        last_err = e.to_string();
                    }
                }
            }
        }

        if !spawned {
            return Err(PomaError::Provider {
                provider: "ollama".into(),
                message: format!(
                    "No se pudo iniciar Ollama ({last_err}). Comprueba que Ollama está instalado en el equipo."
                ),
            });
        }

        // Wait up to 6 seconds for Ollama API to accept connections
        for _ in 0..12 {
            tokio::time::sleep(Duration::from_millis(500)).await;
            if let Ok(r) = client.get(format!("{cleaned}/api/version")).send().await {
                if r.status().is_success() {
                    return Ok("Ollama iniciado correctamente.".to_string());
                }
            }
        }

        Ok("Se lanzó el proceso de Ollama; puede tardar unos segundos adicionales en responder.".to_string())
    }

    async fn fetch_capabilities(&self, model_name: &str) -> ModelCapabilities {
        let url = format!("{}/api/show", self.base_url);
        let resp = self
            .client
            .post(&url)
            .timeout(Duration::from_secs(4))
            .json(&serde_json::json!({ "model": model_name }))
            .send()
            .await;

        let Ok(r) = resp else {
            return ModelCapabilities::default();
        };
        if !r.status().is_success() {
            return ModelCapabilities::default();
        }
        let Ok(parsed) = r.json::<OllamaShowResp>().await else {
            return ModelCapabilities::default();
        };

        let mut caps = ModelCapabilities {
            vision: parsed.capabilities.iter().any(|c| c == "vision"),
            tools: parsed.capabilities.iter().any(|c| c == "tools"),
            thinking: parsed.capabilities.iter().any(|c| c == "thinking"),
            completion: parsed.capabilities.iter().any(|c| c == "completion")
                || parsed.capabilities.is_empty(),
            ..Default::default()
        };

        // Extract documented context_length key from model_info if present
        for (k, v) in parsed.model_info {
            if k.ends_with(".context_length") {
                if let Some(n) = v.as_u64() {
                    caps.context_length = Some(n);
                    break;
                }
            }
        }
        caps
    }

    async fn fetch_running_models(&self) -> HashMap<String, Option<u64>> {
        let url = format!("{}/api/ps", self.base_url);
        let mut map = HashMap::new();
        if let Ok(resp) = self
            .client
            .get(&url)
            .timeout(Duration::from_secs(3))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(ps) = resp.json::<OllamaPsResp>().await {
                    for m in ps.models {
                        map.insert(m.name, m.size_vram);
                    }
                }
            }
        }
        map
    }
}

pub fn normalize_url(raw: &str) -> PomaResult<String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Ok(DEFAULT_OLLAMA_URL.to_string());
    }
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        return Err(PomaError::Validation(
            "La dirección de Ollama debe empezar por http:// o https://".into(),
        ));
    }
    Ok(trimmed.to_string())
}

fn friendly_model_display_name(tag: &str) -> String {
    let base = tag.split(':').next().unwrap_or(tag);
    base.replace(['-', '_'], " ")
        .split_whitespace()
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl AIProvider for OllamaProvider {
    fn id(&self) -> &str {
        &self.id
    }

    fn kind(&self) -> &str {
        "ollama"
    }

    fn base_url(&self) -> &str {
        &self.base_url
    }

    fn check_status(&self) -> BoxFuture<'_, ProviderStatus> {
        Box::pin(async move {
            let checked_at = Utc::now().to_rfc3339();
            let cli_installed = Self::detect_cli_installed().await;

            let version_url = format!("{}/api/version", self.base_url);
            let version_res = self
                .client
                .get(&version_url)
                .timeout(Duration::from_secs(3))
                .send()
                .await;

            let version = match version_res {
                Ok(resp) if resp.status().is_success() => {
                    resp.json::<OllamaVersionResp>().await.ok().map(|v| v.version)
                }
                Ok(resp) => {
                    return ProviderStatus {
                        provider_id: self.id.clone(),
                        kind: "ollama".into(),
                        name: self.name.clone(),
                        base_url: self.base_url.clone(),
                        installed: cli_installed,
                        running: false,
                        reachable: false,
                        version: None,
                        model_count: 0,
                        error: Some(format!("HTTP {} al consultar /api/version", resp.status())),
                        checked_at,
                    };
                }
                Err(e) => {
                    let msg = if cli_installed == Some(false) {
                        "Ollama no está instalado ni responde en la dirección configurada.".to_string()
                    } else if cli_installed == Some(true) {
                        "Ollama está instalado, pero el servicio no está activo o no responde.".to_string()
                    } else {
                        format!("No se pudo conectar con Ollama en {}: {e}", self.base_url)
                    };
                    return ProviderStatus {
                        provider_id: self.id.clone(),
                        kind: "ollama".into(),
                        name: self.name.clone(),
                        base_url: self.base_url.clone(),
                        installed: cli_installed,
                        running: false,
                        reachable: false,
                        version: None,
                        model_count: 0,
                        error: Some(msg),
                        checked_at,
                    };
                }
            };

            let model_count = match self
                .client
                .get(format!("{}/api/tags", self.base_url))
                .timeout(Duration::from_secs(4))
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => r
                    .json::<OllamaTagsResp>()
                    .await
                    .map(|t| t.models.len())
                    .unwrap_or(0),
                _ => 0,
            };

            ProviderStatus {
                provider_id: self.id.clone(),
                kind: "ollama".into(),
                name: self.name.clone(),
                base_url: self.base_url.clone(),
                installed: Some(true),
                running: true,
                reachable: true,
                version,
                model_count,
                error: None,
                checked_at,
            }
        })
    }

    fn list_models(&self) -> BoxFuture<'_, PomaResult<Vec<ModelInfo>>> {
        Box::pin(async move {
            let url = format!("{}/api/tags", self.base_url);
            let resp = self
                .client
                .get(&url)
                .timeout(Duration::from_secs(5))
                .send()
                .await
                .map_err(|e| PomaError::Provider {
                    provider: "ollama".into(),
                    message: format!("No se pudo conectar con {}: {e}", self.base_url),
                })?;

            if !resp.status().is_success() {
                return Err(PomaError::Provider {
                    provider: "ollama".into(),
                    message: format!("HTTP {} al listar modelos", resp.status()),
                });
            }

            let tags = resp.json::<OllamaTagsResp>().await?;
            let running = self.fetch_running_models().await;

            let mut out = Vec::with_capacity(tags.models.len());
            // Query /api/show only up to 16 models sequentially with short timeout to stay light
            for (idx, m) in tags.models.into_iter().enumerate() {
                let model_id = m.model.unwrap_or_else(|| m.name.clone());
                let (loaded, vram_bytes) = match running.get(&m.name).or_else(|| running.get(&model_id)) {
                    Some(v) => (true, *v),
                    None => (false, None),
                };

                let mut caps = if idx < 16 {
                    self.fetch_capabilities(&model_id).await
                } else {
                    ModelCapabilities::default()
                };
                if let Some(details) = m.details {
                    caps.family = details.family;
                    caps.parameter_size = details.parameter_size;
                    caps.quantization = details.quantization_level;
                }

                out.push(ModelInfo {
                    name: friendly_model_display_name(&model_id),
                    id: model_id,
                    provider_id: self.id.clone(),
                    provider_kind: "ollama".into(),
                    size_bytes: m.size,
                    modified_at: m.modified_at,
                    available: true,
                    loaded,
                    vram_bytes,
                    capabilities: caps,
                });
            }

            Ok(out)
        })
    }

    fn stream_chat(
        &self,
        req: ChatRequest,
        mut cancel: CancelFlag,
        on_chunk: Box<dyn Fn(String, bool, Option<i64>, Option<i64>) + Send + Sync>,
    ) -> BoxFuture<'_, PomaResult<(String, Option<i64>, Option<i64>)>> {
        Box::pin(async move {
            let started = Instant::now();
            let url = format!("{}/api/chat", self.base_url);
            let mut body = serde_json::json!({
                "model": req.model,
                "messages": req.messages,
                "stream": true,
            });
            if let Some(temp) = req.temperature {
                body["options"] = serde_json::json!({ "temperature": temp });
            }

            let resp = self
                .client
                .post(&url)
                .json(&body)
                .send()
                .await
                .map_err(|e| PomaError::Provider {
                    provider: "ollama".into(),
                    message: format!("Error al conectar con Ollama: {e}"),
                })?;

            if !resp.status().is_success() {
                let status = resp.status();
                let txt = resp.text().await.unwrap_or_default();
                return Err(PomaError::Provider {
                    provider: "ollama".into(),
                    message: format!("HTTP {status}: {txt}"),
                });
            }

            let mut stream = resp.bytes_stream();
            let mut buffer = String::new();
            let mut full_text = String::new();
            let mut eval_count: Option<i64> = None;
            let mut duration_ms: Option<i64> = None;

            loop {
                tokio::select! {
                    _ = cancel.cancelled() => {
                        return Err(PomaError::Cancelled);
                    }
                    next = stream.next() => {
                        match next {
                            Some(Ok(bytes)) => {
                                buffer.push_str(&String::from_utf8_lossy(&bytes));
                                while let Some(newline_pos) = buffer.find('\n') {
                                    let line = buffer[..newline_pos].trim().to_string();
                                    buffer.drain(..=newline_pos);
                                    if line.is_empty() {
                                        continue;
                                    }
                                    let chunk: OllamaChatChunk = serde_json::from_str(&line).map_err(|e| {
                                        PomaError::Provider {
                                            provider: "ollama".into(),
                                            message: format!("Respuesta NDJSON inválida: {e}"),
                                        }
                                    })?;
                                    if let Some(err) = chunk.error {
                                        return Err(PomaError::Provider {
                                            provider: "ollama".into(),
                                            message: err,
                                        });
                                    }
                                    let delta = chunk.message.map(|m| m.content).unwrap_or_default();
                                    if !delta.is_empty() {
                                        full_text.push_str(&delta);
                                    }
                                    if chunk.done {
                                        eval_count = chunk.eval_count;
                                        duration_ms = chunk
                                            .total_duration
                                            .map(|ns| (ns / 1_000_000) as i64)
                                            .or_else(|| Some(started.elapsed().as_millis() as i64));
                                        on_chunk(delta, true, eval_count, duration_ms);
                                        return Ok((full_text, eval_count, duration_ms));
                                    } else if !delta.is_empty() {
                                        on_chunk(delta, false, None, None);
                                    }
                                }
                            }
                            Some(Err(e)) => {
                                return Err(PomaError::Network(format!("Error en stream: {e}")));
                            }
                            None => break,
                        }
                    }
                }
            }

            let elapsed = started.elapsed().as_millis() as i64;
            on_chunk(String::new(), true, eval_count, duration_ms.or(Some(elapsed)));
            Ok((full_text, eval_count, duration_ms.or(Some(elapsed))))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn test_normalize_and_display_name() {
        assert_eq!(normalize_url("http://localhost:11434/").unwrap(), "http://localhost:11434");
        assert_eq!(normalize_url("").unwrap(), DEFAULT_OLLAMA_URL);
        assert!(normalize_url("ftp://bad").is_err());
        assert_eq!(friendly_model_display_name("qwen2.5-coder:7b"), "Qwen2.5 Coder");
    }

    #[tokio::test]
    async fn test_ollama_mock_detection_and_models() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            for _ in 0..5 {
                let Ok((mut socket, _)) = listener.accept().await else { break };
                let mut buf = [0u8; 2048];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let body = if req.starts_with("GET /api/version") {
                    r#"{"version":"0.6.1"}"#
                } else if req.starts_with("GET /api/tags") {
                    r#"{"models":[{"name":"llama3.2:3b","model":"llama3.2:3b","size":2019393189,"details":{"family":"llama","parameter_size":"3.2B","quantization_level":"Q4_K_M"}}]}"#
                } else if req.starts_with("GET /api/ps") {
                    r#"{"models":[{"name":"llama3.2:3b","size_vram":2100000000}]}"#
                } else if req.starts_with("POST /api/show") {
                    r#"{"capabilities":["completion","tools"],"model_info":{"llama.context_length":131072}}"#
                } else {
                    "{}"
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            }
        });

        let provider = OllamaProvider::new(
            "ollama-local".into(),
            "Ollama Local".into(),
            format!("http://{addr}"),
        )
        .unwrap();

        let status = provider.check_status().await;
        assert!(status.reachable);
        assert_eq!(status.version.as_deref(), Some("0.6.1"));
        assert_eq!(status.model_count, 1);

        let models = provider.list_models().await.unwrap();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, "llama3.2:3b");
        assert!(models[0].loaded);
        assert!(models[0].capabilities.tools);
        assert_eq!(models[0].capabilities.context_length, Some(131072));
    }

    #[tokio::test]
    async fn test_ollama_unreachable_reports_clean_error() {
        // Bind then drop to guarantee an unused port
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);

        let provider = OllamaProvider::new(
            "ollama-local".into(),
            "Ollama Local".into(),
            format!("http://{addr}"),
        )
        .unwrap();

        let status = provider.check_status().await;
        assert!(!status.reachable);
        assert!(!status.running);
        assert!(status.error.is_some());
    }
}
