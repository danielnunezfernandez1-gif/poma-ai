use crate::error::{PomaError, PomaResult};
use crate::providers::{
    tokio_util_compat::CancelFlag, AIProvider, BoxFuture, ChatRequest, ChatStreamResult,
    ModelCapabilities, ModelInfo, ProviderStatus, ToolCall,
};
use chrono::Utc;
use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

pub const DEFAULT_OLLAMA_URL: &str = "http://localhost:11434";

/// Control state for an active Ollama pull stream: 0 = running, 1 = paused, 2 = cancelled.
const PULL_RUNNING: u8 = 0;
const PULL_PAUSED: u8 = 1;
const PULL_CANCELLED: u8 = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaPullProgress {
    pub model: String,
    pub status: String,
    pub completed: u64,
    pub total: u64,
    pub percent: Option<u8>,
    pub done: bool,
    pub paused: bool,
    pub cancelled: bool,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OllamaPullChunk {
    #[serde(default)]
    status: String,
    #[serde(default)]
    total: Option<u64>,
    #[serde(default)]
    completed: Option<u64>,
    #[serde(default)]
    error: Option<String>,
}

pub struct OllamaPullManager {
    active: Mutex<HashMap<String, Arc<AtomicU8>>>,
}

impl Default for OllamaPullManager {
    fn default() -> Self {
        Self::new()
    }
}

impl OllamaPullManager {
    pub fn new() -> Self {
        Self {
            active: Mutex::new(HashMap::new()),
        }
    }

    pub fn pause(&self, model: &str) -> bool {
        if let Ok(guard) = self.active.lock() {
            if let Some(flag) = guard.get(model) {
                flag.store(PULL_PAUSED, Ordering::SeqCst);
                return true;
            }
        }
        false
    }

    pub fn cancel(&self, model: &str) -> bool {
        if let Ok(guard) = self.active.lock() {
            if let Some(flag) = guard.get(model) {
                flag.store(PULL_CANCELLED, Ordering::SeqCst);
                return true;
            }
        }
        false
    }

    pub async fn pull_model(
        &self,
        app: &AppHandle,
        base_url: &str,
        model_name: &str,
    ) -> PomaResult<OllamaPullProgress> {
        let model = model_name.trim().to_string();
        if model.is_empty() {
            return Err(PomaError::Validation("Indica el nombre del modelo a instalar.".into()));
        }
        let cleaned = normalize_url(base_url)?;
        let flag = Arc::new(AtomicU8::new(PULL_RUNNING));
        if let Ok(mut guard) = self.active.lock() {
            guard.insert(model.clone(), flag.clone());
        }

        let client = Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .build()?;

        let emit = |p: &OllamaPullProgress| {
            let _ = app.emit("poma://ollama-pull-progress", p);
        };

        let start_progress = OllamaPullProgress {
            model: model.clone(),
            status: "Conectando con Ollama...".into(),
            completed: 0,
            total: 0,
            percent: Some(0),
            done: false,
            paused: false,
            cancelled: false,
            error: None,
        };
        emit(&start_progress);

        let resp = client
            .post(format!("{cleaned}/api/pull"))
            .json(&serde_json::json!({ "name": model, "stream": true }))
            .send()
            .await;

        let resp = match resp {
            Ok(r) if r.status().is_success() => r,
            Ok(r) => {
                let code = r.status();
                let body = r.text().await.unwrap_or_default();
                if let Ok(mut guard) = self.active.lock() {
                    guard.remove(&model);
                }
                let err_msg = format!("Ollama devolvió HTTP {code}: {body}");
                let p = OllamaPullProgress {
                    model: model.clone(),
                    status: "Error".into(),
                    completed: 0,
                    total: 0,
                    percent: None,
                    done: true,
                    paused: false,
                    cancelled: false,
                    error: Some(err_msg.clone()),
                };
                emit(&p);
                return Err(PomaError::Provider {
                    provider: "ollama".into(),
                    message: err_msg,
                });
            }
            Err(e) => {
                if let Ok(mut guard) = self.active.lock() {
                    guard.remove(&model);
                }
                let err_msg = format!("No se pudo conectar con Ollama: {e}");
                let p = OllamaPullProgress {
                    model: model.clone(),
                    status: "Error".into(),
                    completed: 0,
                    total: 0,
                    percent: None,
                    done: true,
                    paused: false,
                    cancelled: false,
                    error: Some(err_msg.clone()),
                };
                emit(&p);
                return Err(PomaError::Provider {
                    provider: "ollama".into(),
                    message: err_msg,
                });
            }
        };

        let mut stream = resp.bytes_stream();
        let mut line_buf = String::new();
        let mut last_completed = 0u64;
        let mut last_total = 0u64;
        let mut last_percent: Option<u8> = Some(0);
        let mut last_emit = Instant::now() - Duration::from_secs(1);

        while let Some(chunk_res) = stream.next().await {
            let state = flag.load(Ordering::SeqCst);
            if state == PULL_PAUSED || state == PULL_CANCELLED {
                let paused = state == PULL_PAUSED;
                let p = OllamaPullProgress {
                    model: model.clone(),
                    status: if paused {
                        "Descarga pausada (puedes reanudar desde donde se quedó)".into()
                    } else {
                        "Descarga cancelada".into()
                    },
                    completed: last_completed,
                    total: last_total,
                    percent: last_percent,
                    done: true,
                    paused,
                    cancelled: !paused,
                    error: None,
                };
                emit(&p);
                if let Ok(mut guard) = self.active.lock() {
                    guard.remove(&model);
                }
                return Ok(p);
            }

            let bytes = match chunk_res {
                Ok(b) => b,
                Err(e) => {
                    let p = OllamaPullProgress {
                        model: model.clone(),
                        status: "Error de red".into(),
                        completed: last_completed,
                        total: last_total,
                        percent: last_percent,
                        done: true,
                        paused: false,
                        cancelled: false,
                        error: Some(e.to_string()),
                    };
                    emit(&p);
                    if let Ok(mut guard) = self.active.lock() {
                        guard.remove(&model);
                    }
                    return Err(PomaError::Network(e.to_string()));
                }
            };

            line_buf.push_str(&String::from_utf8_lossy(&bytes));
            while let Some(pos) = line_buf.find('\n') {
                let line = line_buf[..pos].trim().to_string();
                line_buf.drain(..=pos);
                if line.is_empty() {
                    continue;
                }
                if let Ok(ev) = serde_json::from_str::<OllamaPullChunk>(&line) {
                    if let Some(err) = ev.error {
                        let p = OllamaPullProgress {
                            model: model.clone(),
                            status: "Error".into(),
                            completed: last_completed,
                            total: last_total,
                            percent: last_percent,
                            done: true,
                            paused: false,
                            cancelled: false,
                            error: Some(err.clone()),
                        };
                        emit(&p);
                        if let Ok(mut guard) = self.active.lock() {
                            guard.remove(&model);
                        }
                        return Err(PomaError::Provider {
                            provider: "ollama".into(),
                            message: err,
                        });
                    }
                    if let Some(t) = ev.total {
                        if t > 0 {
                            last_total = t;
                        }
                    }
                    if let Some(c) = ev.completed {
                        last_completed = c;
                    }
                    if last_total > 0 {
                        last_percent = Some(((last_completed.min(last_total) * 100) / last_total) as u8);
                    }
                    let is_success = ev.status.eq_ignore_ascii_case("success");
                    if is_success || last_emit.elapsed() >= Duration::from_millis(120) {
                        last_emit = Instant::now();
                        emit(&OllamaPullProgress {
                            model: model.clone(),
                            status: if is_success { "Instalado correctamente".into() } else { ev.status },
                            completed: last_completed,
                            total: last_total,
                            percent: if is_success { Some(100) } else { last_percent },
                            done: is_success,
                            paused: false,
                            cancelled: false,
                            error: None,
                        });
                    }
                }
            }
        }

        if let Ok(mut guard) = self.active.lock() {
            guard.remove(&model);
        }

        let final_progress = OllamaPullProgress {
            model,
            status: "Instalado correctamente".into(),
            completed: last_total.max(last_completed),
            total: last_total.max(last_completed),
            percent: Some(100),
            done: true,
            paused: false,
            cancelled: false,
            error: None,
        };
        emit(&final_progress);
        Ok(final_progress)
    }
}

pub struct OllamaProvider {
    id: String,
    name: String,
    base_url: String,
    client: Client,
    /// Cached `/api/show` capabilities per model (5-minute TTL) to avoid repeating HTTP calls per turn.
    capabilities_cache: Arc<Mutex<HashMap<String, (Instant, ModelCapabilities)>>>,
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
    #[serde(default)]
    thinking: String,
    #[serde(default)]
    tool_calls: Option<Vec<ToolCall>>,
}

impl OllamaProvider {
    pub fn new(id: String, name: String, base_url: String) -> PomaResult<Self> {
        let cleaned = normalize_url(&base_url)?;
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .read_timeout(Duration::from_secs(120))
            .pool_max_idle_per_host(4)
            .build()?;
        Ok(Self {
            id,
            name,
            base_url: cleaned,
            client,
            capabilities_cache: Arc::new(Mutex::new(HashMap::new())),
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

        // Always launch Ollama strictly headless (`ollama serve`) in the background with
        // CREATE_NO_WINDOW (0x08000000) so neither the Ollama GUI window nor any CMD window opens.
        let mut spawned = false;
        let mut last_err = String::new();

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
                // CREATE_NO_WINDOW only (without DETACHED_PROCESS) keeps both ollama.exe and its
                // child processes completely invisible in the background.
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

        Ok("Se lanzó el proceso de Ollama en segundo plano; puede tardar unos segundos adicionales en responder.".to_string())
    }

    pub async fn stop_local_service() -> PomaResult<String> {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            for img in ["ollama.exe", "ollama app.exe", "ollama_llama_server.exe"] {
                let mut cmd = std::process::Command::new("taskkill");
                cmd.args(["/F", "/IM", img, "/T"])
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .creation_flags(0x08000000);
                let _ = cmd.output();
            }
            return Ok("Servicio de Ollama detenido.".to_string());
        }

        #[cfg(not(target_os = "windows"))]
        {
            let _ = std::process::Command::new("pkill")
                .args(["-f", "ollama serve"])
                .output();
            Ok("Servicio de Ollama detenido.".to_string())
        }
    }

    pub async fn delete_local_model(base_url: &str, model_name: &str) -> PomaResult<String> {
        let model = model_name.trim();
        if model.is_empty() {
            return Err(PomaError::Validation("Indica el modelo a eliminar.".into()));
        }
        let cleaned = normalize_url(base_url)?;
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(4))
            .timeout(Duration::from_secs(30))
            .build()?;

        let resp = client
            .delete(format!("{cleaned}/api/delete"))
            .json(&serde_json::json!({ "name": model }))
            .send()
            .await?;

        if !resp.status().is_success() {
            let code = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(PomaError::Provider {
                provider: "ollama".into(),
                message: format!("No se pudo eliminar '{model}' (HTTP {code}): {body}"),
            });
        }

        Ok(format!("Modelo '{model}' eliminado correctamente de Ollama."))
    }

    pub async fn search_library_online(query: &str) -> PomaResult<Vec<OnlineCatalogModel>> {
        let q = query.trim();
        let url = if q.is_empty() {
            "https://ollama.com/library".to_string()
        } else {
            let encoded: String = url::form_urlencoded::byte_serialize(q.as_bytes()).collect();
            format!("https://ollama.com/search?q={encoded}")
        };
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(4))
            .timeout(Duration::from_secs(8))
            .user_agent("PomaAI/0.5.0")
            .build()?;
        let resp = client
            .get(&url)
            .send()
            .await
            .map_err(|e| PomaError::Network(format!("No se pudo consultar la biblioteca de Ollama: {e}")))?;
        if !resp.status().is_success() {
            return Err(PomaError::Network(format!(
                "ollama.com respondió HTTP {}.",
                resp.status()
            )));
        }
        let html = resp
            .text()
            .await
            .map_err(|e| PomaError::Network(format!("Error leyendo biblioteca de Ollama: {e}")))?;
        Ok(parse_ollama_search_html(&html))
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnlineCatalogModel {
    pub slug: String,
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
}

pub fn parse_ollama_search_html(html: &str) -> Vec<OnlineCatalogModel> {
    use scraper::{Html, Selector};
    let doc = Html::parse_document(html);
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let Ok(link_sel) = Selector::parse("a[href^='/library/']") else {
        return out;
    };
    let desc_sel = Selector::parse("p").ok();
    let tag_sel = Selector::parse("span").ok();

    for el in doc.select(&link_sel) {
        let href = el.value().attr("href").unwrap_or("").trim();
        let slug = href
            .trim_start_matches("/library/")
            .split(['/', '?', '#'])
            .next()
            .unwrap_or("")
            .trim()
            .to_lowercase();
        if slug.is_empty() || !seen.insert(slug.clone()) {
            continue;
        }
        let description = desc_sel
            .as_ref()
            .and_then(|s| el.select(s).next())
            .map(|p| {
                p.text()
                    .collect::<String>()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default();
        let mut tags = Vec::new();
        if let Some(ref ts) = tag_sel {
            for sp in el.select(ts) {
                let t = sp.text().collect::<String>().trim().to_lowercase();
                if !t.is_empty()
                    && t.len() <= 16
                    && (t.ends_with('b') || t.ends_with('m') || matches!(t.as_str(), "tools" | "vision" | "thinking" | "embedding"))
                    && !tags.contains(&t)
                {
                    tags.push(t);
                }
            }
        }
        out.push(OnlineCatalogModel {
            name: friendly_model_display_name(&slug),
            slug,
            description,
            tags,
        });
        if out.len() >= 40 {
            break;
        }
    }
    out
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

    fn get_model_capabilities(&self, model: &str) -> BoxFuture<'_, ModelCapabilities> {
        let model_name = model.to_string();
        Box::pin(async move {
            const CAP_TTL: Duration = Duration::from_secs(300);
            if let Ok(guard) = self.capabilities_cache.lock() {
                if let Some((cached_at, caps)) = guard.get(&model_name) {
                    if cached_at.elapsed() < CAP_TTL {
                        return caps.clone();
                    }
                }
            }

            let url = format!("{}/api/show", self.base_url);
            let resp = self
                .client
                .post(&url)
                .timeout(Duration::from_secs(4))
                .json(&serde_json::json!({ "model": model_name }))
                .send()
                .await;

            let caps = match resp {
                Ok(r) if r.status().is_success() => match r.json::<OllamaShowResp>().await {
                    Ok(parsed) => {
                        let empty = parsed.capabilities.is_empty();
                        let mut c = ModelCapabilities {
                            vision: parsed.capabilities.iter().any(|x| x == "vision"),
                            tools: empty || parsed.capabilities.iter().any(|x| x == "tools"),
                            thinking: parsed.capabilities.iter().any(|x| x == "thinking"),
                            completion: empty || parsed.capabilities.iter().any(|x| x == "completion"),
                            ..Default::default()
                        };
                        for (k, v) in parsed.model_info {
                            if k.ends_with(".context_length") {
                                if let Some(n) = v.as_u64() {
                                    c.context_length = Some(n);
                                    break;
                                }
                            }
                        }
                        c
                    }
                    Err(_) => ModelCapabilities {
                        tools: true,
                        completion: true,
                        ..Default::default()
                    },
                },
                _ => ModelCapabilities {
                    tools: true,
                    completion: true,
                    ..Default::default()
                },
            };

            if let Ok(mut guard) = self.capabilities_cache.lock() {
                guard.insert(model_name, (Instant::now(), caps.clone()));
            }
            caps
        })
    }

    fn model_supports_tools(&self, model: &str) -> BoxFuture<'_, bool> {
        let model_name = model.to_string();
        Box::pin(async move { self.get_model_capabilities(&model_name).await.tools })
    }

    fn stream_chat(
        &self,
        req: ChatRequest,
        mut cancel: CancelFlag,
        on_chunk: Box<dyn Fn(String, bool, Option<i64>, Option<i64>) + Send + Sync>,
    ) -> BoxFuture<'_, PomaResult<ChatStreamResult>> {
        Box::pin(async move {
            let started = Instant::now();
            let url = format!("{}/api/chat", self.base_url);
            let keep_alive = req.keep_alive.unwrap_or_else(|| "10m".to_string());
            let mut body = serde_json::json!({
                "model": req.model,
                "messages": req.messages,
                "stream": true,
                "keep_alive": keep_alive,
            });
            if let Some(temp) = req.temperature {
                body["options"] = serde_json::json!({ "temperature": temp });
            }
            let mut sent_tools = if let Some(ref tools) = req.tools {
                if !tools.is_empty() {
                    body["tools"] = serde_json::json!(tools);
                    true
                } else {
                    false
                }
            } else {
                false
            };
            let mut sent_think = if let Some(t) = req.think {
                body["think"] = serde_json::json!(t);
                true
            } else {
                false
            };
            let mut think_suppressed = req.think == Some(false);
            let mut retries: u32 = 0;

            let mut resp = tokio::select! {
                _ = cancel.cancelled() => {
                    return Err(PomaError::Cancelled);
                }
                r = self.client.post(&url).json(&body).send() => {
                    r.map_err(|e| PomaError::Provider {
                        provider: "ollama".into(),
                        message: format!("Error al conectar con Ollama: {e}"),
                    })?
                }
            };

            // Transparent fallback (up to 2 retries) if server/model rejects `think` or `tools` with HTTP 400
            for _ in 0..2 {
                if cancel.is_cancelled() {
                    return Err(PomaError::Cancelled);
                }
                if resp.status().is_success() || resp.status() != reqwest::StatusCode::BAD_REQUEST {
                    break;
                }
                let err_txt = tokio::select! {
                    _ = cancel.cancelled() => return Err(PomaError::Cancelled),
                    t = resp.text() => t.unwrap_or_default(),
                };
                let err_lower = err_txt.to_lowercase();
                let mut stripped = false;
                if sent_think && (err_lower.contains("think") || err_lower.contains("unknown field")) {
                    if let Some(obj) = body.as_object_mut() {
                        obj.remove("think");
                    }
                    sent_think = false;
                    think_suppressed = false;
                    stripped = true;
                }
                if sent_tools && err_lower.contains("tool") {
                    if let Some(obj) = body.as_object_mut() {
                        obj.remove("tools");
                    }
                    sent_tools = false;
                    stripped = true;
                }
                if !stripped {
                    return Err(PomaError::Provider {
                        provider: "ollama".into(),
                        message: format!("HTTP 400: {err_txt}"),
                    });
                }
                retries += 1;
                resp = tokio::select! {
                    _ = cancel.cancelled() => {
                        return Err(PomaError::Cancelled);
                    }
                    r = self.client.post(&url).json(&body).send() => {
                        r.map_err(|e| PomaError::Provider {
                            provider: "ollama".into(),
                            message: format!("Error al conectar con Ollama: {e}"),
                        })?
                    }
                };
            }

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
            let mut collected_tool_calls: Vec<ToolCall> = Vec::new();
            let mut thinking_chars: usize = 0;
            let mut eval_count: Option<i64> = None;
            let mut duration_ms: Option<i64> = None;

            loop {
                if cancel.is_cancelled() {
                    return Err(PomaError::Cancelled);
                }
                tokio::select! {
                    _ = cancel.cancelled() => {
                        return Err(PomaError::Cancelled);
                    }
                    next = stream.next() => {
                        match next {
                            Some(Ok(bytes)) => {
                                buffer.push_str(&String::from_utf8_lossy(&bytes));
                                while let Some(newline_pos) = buffer.find('\n') {
                                    if cancel.is_cancelled() {
                                        return Err(PomaError::Cancelled);
                                    }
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
                                    let mut delta = String::new();
                                    if let Some(msg) = chunk.message {
                                        delta = msg.content;
                                        if !msg.thinking.is_empty() {
                                            thinking_chars += msg.thinking.chars().count();
                                        }
                                        if let Some(tcs) = msg.tool_calls {
                                            collected_tool_calls.extend(tcs);
                                        }
                                    }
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
                                        return Ok(ChatStreamResult {
                                            content: full_text,
                                            tool_calls: collected_tool_calls,
                                            eval_count,
                                            duration_ms,
                                            thinking_chars,
                                            retries,
                                            think_suppressed,
                                        });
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
            Ok(ChatStreamResult {
                content: full_text,
                tool_calls: collected_tool_calls,
                eval_count,
                duration_ms: duration_ms.or(Some(elapsed)),
                thinking_chars,
                retries,
                think_suppressed,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::ChatMessagePayload;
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
    async fn test_ollama_stream_chat_collects_tool_calls() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            let Ok((mut socket, _)) = listener.accept().await else { return };
            let mut buf = [0u8; 4096];
            let _ = socket.read(&mut buf).await;
            let body = concat!(
                r#"{"message":{"role":"assistant","content":"","tool_calls":[{"function":{"name":"write_file","arguments":{"path":"C:\\Docs\\nota.txt","content":"hola"}}}]},"done":false}"#,
                "\n",
                r#"{"message":{"role":"assistant","content":"Listo."},"done":true,"eval_count":12,"total_duration":250000000}"#,
                "\n"
            );
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        });

        let provider = OllamaProvider::new(
            "ollama-local".into(),
            "Ollama Local".into(),
            format!("http://{addr}"),
        )
        .unwrap();

        let res = provider
            .stream_chat(
                ChatRequest {
                    model: "qwen2.5:7b".into(),
                    messages: vec![ChatMessagePayload {
                        role: "user".into(),
                        content: "Crea nota.txt".into(),
                        tool_calls: None,
                        tool_name: None,
                    }],
                    temperature: Some(0.2),
                    tools: Some(vec![serde_json::json!({"type":"function","function":{"name":"write_file"}})]),
                    think: None,
                    keep_alive: None,
                },
                CancelFlag::new(),
                Box::new(|_, _, _, _| {}),
            )
            .await
            .unwrap();

        assert_eq!(res.content, "Listo.");
        assert_eq!(res.tool_calls.len(), 1);
        assert_eq!(res.tool_calls[0].function.name, "write_file");
        assert_eq!(res.tool_calls[0].function.arguments["content"], "hola");
    }

    #[tokio::test]
    async fn test_ollama_stream_chat_falls_back_on_http_400_tools_error() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            // 1st request: reject tools with HTTP 400
            if let Ok((mut s1, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                let n = s1.read(&mut buf).await.unwrap_or(0);
                let req1 = String::from_utf8_lossy(&buf[..n]);
                assert!(req1.contains("\"tools\""));
                let err_body = r#"{"error":"registry.ollama.ai/library/tiny:latest does not support tools"}"#;
                let resp = format!(
                    "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    err_body.len(),
                    err_body
                );
                let _ = s1.write_all(resp.as_bytes()).await;
            }
            // 2nd request: must NOT include tools
            if let Ok((mut s2, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                let n = s2.read(&mut buf).await.unwrap_or(0);
                let req2 = String::from_utf8_lossy(&buf[..n]);
                assert!(!req2.contains("\"tools\""));
                let ok_body = "{\"message\":{\"role\":\"assistant\",\"content\":\"Fallback OK\"},\"done\":true}\n";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    ok_body.len(),
                    ok_body
                );
                let _ = s2.write_all(resp.as_bytes()).await;
            }
        });

        let provider = OllamaProvider::new(
            "ollama-local".into(),
            "Ollama Local".into(),
            format!("http://{addr}"),
        )
        .unwrap();

        let res = provider
            .stream_chat(
                ChatRequest {
                    model: "tiny:latest".into(),
                    messages: vec![ChatMessagePayload {
                        role: "user".into(),
                        content: "Hola".into(),
                        tool_calls: None,
                        tool_name: None,
                    }],
                    temperature: Some(0.2),
                    tools: Some(vec![serde_json::json!({"type":"function","function":{"name":"read_file"}})]),
                    think: None,
                    keep_alive: None,
                },
                CancelFlag::new(),
                Box::new(|_, _, _, _| {}),
            )
            .await
            .unwrap();

        assert_eq!(res.content, "Fallback OK");
        assert!(res.tool_calls.is_empty());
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

    #[test]
    fn test_parse_ollama_search_html_extracts_slug_desc_and_tags() {
        let html = r#"
        <html><body>
          <a href="/library/qwen3">
            <p>Latest Qwen 3 family models for chat and reasoning.</p>
            <span>0.6b</span><span>4b</span><span>8b</span><span>tools</span><span>thinking</span>
          </a>
          <a href="/library/gemma3">
            <p>Lightweight multimodal models from Google.</p>
            <span>1b</span><span>4b</span><span>vision</span>
          </a>
        </body></html>
        "#;
        let parsed = parse_ollama_search_html(html);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].slug, "qwen3");
        assert!(parsed[0].description.contains("Qwen 3"));
        assert!(parsed[0].tags.contains(&"4b".to_string()));
        assert!(parsed[0].tags.contains(&"tools".to_string()));
        assert_eq!(parsed[1].slug, "gemma3");
        assert!(parsed[1].tags.contains(&"vision".to_string()));
    }

    #[tokio::test]
    async fn test_ollama_cancel_aborts_waiting_headers_immediately() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            if let Ok((mut s, _)) = listener.accept().await {
                let mut buf = [0u8; 2048];
                let _ = s.read(&mut buf).await;
                // Delay response headers by 5 seconds to simulate slow TTFT / reasoning
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        });

        let provider = OllamaProvider::new(
            "ollama-local".into(),
            "Ollama Local".into(),
            format!("http://{addr}"),
        )
        .unwrap();

        let cancel = CancelFlag::new();
        let cancel_trigger = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(80)).await;
            cancel_trigger.cancel();
        });

        let start = std::time::Instant::now();
        let err = provider
            .stream_chat(
                ChatRequest {
                    model: "qwen3:8b".into(),
                    messages: vec![ChatMessagePayload {
                        role: "user".into(),
                        content: "Hola".into(),
                        tool_calls: None,
                        tool_name: None,
                    }],
                    temperature: Some(0.2),
                    tools: None,
                    think: Some(false),
                    keep_alive: None,
                },
                cancel,
                Box::new(|_, _, _, _| {}),
            )
            .await
            .unwrap_err();

        assert!(matches!(err, PomaError::Cancelled), "Expected Cancelled, got {err:?}");
        assert!(
            start.elapsed() < Duration::from_millis(800),
            "Cancellation took too long: {:?}",
            start.elapsed()
        );
    }
}
