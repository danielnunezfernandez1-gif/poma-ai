pub mod ollama;
pub mod registry;

use crate::error::PomaResult;
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::pin::Pin;
use tokio_util_compat::CancelFlag;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Minimal zero-dependency cancellation token backed by `tokio::sync::watch`.
pub mod tokio_util_compat {
    use tokio::sync::watch;

    #[derive(Clone)]
    pub struct CancelFlag {
        tx: watch::Sender<bool>,
        rx: watch::Receiver<bool>,
    }

    impl Default for CancelFlag {
        fn default() -> Self {
            Self::new()
        }
    }

    impl CancelFlag {
        pub fn new() -> Self {
            let (tx, rx) = watch::channel(false);
            Self { tx, rx }
        }

        pub fn cancel(&self) {
            let _ = self.tx.send(true);
        }

        pub fn is_cancelled(&self) -> bool {
            *self.rx.borrow()
        }

        pub async fn cancelled(&mut self) {
            while !*self.rx.borrow() {
                if self.rx.changed().await.is_err() {
                    break;
                }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModelCapabilities {
    pub vision: bool,
    pub tools: bool,
    pub thinking: bool,
    pub completion: bool,
    pub context_length: Option<u64>,
    pub parameter_size: Option<String>,
    pub quantization: Option<String>,
    pub family: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub provider_id: String,
    pub provider_kind: String,
    pub size_bytes: Option<u64>,
    pub modified_at: Option<String>,
    pub available: bool,
    pub loaded: bool,
    pub vram_bytes: Option<u64>,
    pub capabilities: ModelCapabilities,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderStatus {
    pub provider_id: String,
    pub kind: String,
    pub name: String,
    pub base_url: String,
    pub installed: Option<bool>,
    pub running: bool,
    pub reachable: bool,
    pub version: Option<String>,
    pub model_count: usize,
    pub error: Option<String>,
    pub checked_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolFunctionCall {
    pub name: String,
    #[serde(default)]
    pub arguments: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub function: ToolFunctionCall,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatStreamResult {
    pub content: String,
    pub tool_calls: Vec<ToolCall>,
    pub eval_count: Option<i64>,
    pub duration_ms: Option<i64>,
    #[serde(default)]
    pub thinking_chars: usize,
    #[serde(default)]
    pub retries: u32,
    #[serde(default)]
    pub think_suppressed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessagePayload {
    pub role: String,
    pub content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessagePayload>,
    pub temperature: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<serde_json::Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub think: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_alive: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatStreamChunk {
    pub conversation_id: String,
    pub delta: String,
    pub done: bool,
    pub eval_count: Option<i64>,
    pub duration_ms: Option<i64>,
    pub model: String,
}

/// Common provider contract allowing Poma AI to support Ollama locally and
/// external adapters (OpenAI-compatible, Anthropic, etc.) without coupling UI or business logic.
pub trait AIProvider: Send + Sync {
    fn id(&self) -> &str;
    fn kind(&self) -> &str;
    fn base_url(&self) -> &str;

    fn check_status(&self) -> BoxFuture<'_, ProviderStatus>;
    fn list_models(&self) -> BoxFuture<'_, PomaResult<Vec<ModelInfo>>>;
    fn model_supports_tools(&self, _model: &str) -> BoxFuture<'_, bool> {
        Box::pin(async { false })
    }
    fn get_model_capabilities(&self, model: &str) -> BoxFuture<'_, ModelCapabilities> {
        let model_name = model.to_string();
        Box::pin(async move {
            let tools = self.model_supports_tools(&model_name).await;
            ModelCapabilities {
                tools,
                completion: true,
                ..Default::default()
            }
        })
    }
    fn stream_chat(
        &self,
        req: ChatRequest,
        cancel: CancelFlag,
        on_chunk: Box<dyn Fn(String, bool, Option<i64>, Option<i64>) + Send + Sync>,
    ) -> BoxFuture<'_, PomaResult<ChatStreamResult>>;
}
