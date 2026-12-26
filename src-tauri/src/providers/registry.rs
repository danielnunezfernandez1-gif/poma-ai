use crate::db::{Database, ProviderConfig};
use crate::error::{PomaError, PomaResult};
use crate::providers::ollama::OllamaProvider;
use crate::providers::{AIProvider, ModelInfo, ProviderStatus};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Metadata for planned external adapters so Poma AI never couples to Ollama.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalProviderDescriptor {
    pub kind: String,
    pub display_name: String,
    pub status: String,
    pub description: String,
    pub supports_streaming: bool,
    pub supports_tools: bool,
}

pub struct ProviderRegistry {
    db: Arc<Database>,
    cache: std::sync::Mutex<std::collections::HashMap<String, (String, Arc<dyn AIProvider>)>>,
}

impl ProviderRegistry {
    pub fn new(db: Arc<Database>) -> Self {
        Self {
            db,
            cache: std::sync::Mutex::new(std::collections::HashMap::new()),
        }
    }

    pub fn build_provider(&self, cfg: &ProviderConfig) -> PomaResult<Arc<dyn AIProvider>> {
        match cfg.kind.as_str() {
            "ollama" => Ok(Arc::new(OllamaProvider::new(
                cfg.id.clone(),
                cfg.name.clone(),
                cfg.base_url.clone(),
            )?)),
            other => Err(PomaError::NotImplemented(format!(
                "El adaptador de proveedor '{other}' está preparado en la arquitectura para una versión futura."
            ))),
        }
    }

    pub fn get_provider(&self, id: &str) -> PomaResult<Arc<dyn AIProvider>> {
        let cfg = self
            .db
            .get_provider(id)?
            .ok_or_else(|| PomaError::NotFound(format!("Proveedor '{id}' no encontrado")))?;
        if let Ok(guard) = self.cache.lock() {
            if let Some((cached_url, cached_provider)) = guard.get(id) {
                if cached_url == &cfg.base_url {
                    return Ok(cached_provider.clone());
                }
            }
        }
        let built = self.build_provider(&cfg)?;
        if let Ok(mut guard) = self.cache.lock() {
            guard.insert(id.to_string(), (cfg.base_url.clone(), built.clone()));
        }
        Ok(built)
    }

    pub fn list_configs(&self) -> PomaResult<Vec<ProviderConfig>> {
        self.db.list_providers()
    }

    pub async fn check_all_statuses(&self) -> PomaResult<Vec<ProviderStatus>> {
        let configs = self.db.list_providers()?;
        let mut results = Vec::new();
        for cfg in configs {
            if !cfg.is_enabled {
                continue;
            }
            if let Ok(provider) = self.build_provider(&cfg) {
                results.push(provider.check_status().await);
            }
        }
        Ok(results)
    }

    pub async fn discover_all_models(&self) -> PomaResult<(Vec<ProviderStatus>, Vec<ModelInfo>)> {
        let configs = self.db.list_providers()?;
        let mut statuses = Vec::new();
        let mut models = Vec::new();
        for cfg in configs {
            if !cfg.is_enabled {
                continue;
            }
            let Ok(provider) = self.build_provider(&cfg) else { continue };
            let status = provider.check_status().await;
            if status.reachable {
                if let Ok(mut found) = provider.list_models().await {
                    models.append(&mut found);
                }
            }
            statuses.push(status);
        }
        Ok((statuses, models))
    }

    pub fn planned_external_providers() -> Vec<ExternalProviderDescriptor> {
        vec![
            ExternalProviderDescriptor {
                kind: "openai-compatible".into(),
                display_name: "API compatible con OpenAI".into(),
                status: "architecture_ready".into(),
                description: "LM Studio, vLLM, OpenRouter u OpenAI. Pendiente de almacén seguro de claves (Windows Credential Manager).".into(),
                supports_streaming: true,
                supports_tools: true,
            },
            ExternalProviderDescriptor {
                kind: "anthropic".into(),
                display_name: "Anthropic Claude".into(),
                status: "architecture_ready".into(),
                description: "Adaptador preparado sobre el trait común AIProvider. Sin almacenamiento de claves en texto plano.".into(),
                supports_streaming: true,
                supports_tools: true,
            },
        ]
    }
}
