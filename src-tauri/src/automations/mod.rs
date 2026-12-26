use crate::db::{AutomationDefinition, Database};
use crate::error::{PomaError, PomaResult};
use crate::guardian::policy::compute_operation_hash;
use crate::guardian::GuardianEngine;
use crate::optimizer::{analyze_snapshot, execute_clean_temp_safe};
use crate::providers::registry::ProviderRegistry;
use crate::providers::{tokio_util_compat::CancelFlag, ChatMessagePayload, ChatRequest};
use crate::system::SystemMonitor;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomationStep {
    pub action: String, // "optimizer_scan" | "clean_temp_safe" | "notify" | "ai_prompt"
    #[serde(default)]
    pub param: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomationCapabilityInfo {
    pub version_target: String,
    pub execution_enabled: bool,
    pub supported_triggers: Vec<String>,
    pub supported_actions: Vec<String>,
    pub security_requirement: String,
    pub definitions: Vec<AutomationDefinition>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomationRunResult {
    pub automation_id: String,
    pub name: String,
    pub ok: bool,
    pub summary: String,
    pub step_outputs: Vec<String>,
}

pub struct AutomationsService {
    db: Arc<Database>,
    guardian: Arc<GuardianEngine>,
    system: Arc<SystemMonitor>,
    registry: Arc<ProviderRegistry>,
}

impl AutomationsService {
    pub fn new(
        db: Arc<Database>,
        guardian: Arc<GuardianEngine>,
        system: Arc<SystemMonitor>,
        registry: Arc<ProviderRegistry>,
    ) -> Self {
        Self {
            db,
            guardian,
            system,
            registry,
        }
    }

    pub fn get_overview(&self) -> PomaResult<AutomationCapabilityInfo> {
        Ok(AutomationCapabilityInfo {
            version_target: "v0.2.0".into(),
            execution_enabled: true,
            supported_triggers: vec![
                "manual".into(),
                "interval:15 (cada 15 min)".into(),
                "interval:60 (cada 1 hora)".into(),
                "threshold:cpu>90".into(),
                "threshold:ram>90".into(),
                "threshold:disk>90".into(),
            ],
            supported_actions: vec![
                "optimizer_scan".into(),
                "clean_temp_safe".into(),
                "notify".into(),
                "ai_prompt".into(),
            ],
            security_requirement:
                "Todas las automatizaciones respetan la política automations.run de Poma Guardian y registran cada ejecución en el historial de auditoría."
                    .into(),
            definitions: self.db.list_automations()?,
        })
    }

    pub fn create_automation(
        &self,
        name: &str,
        description: &str,
        trigger_spec: &str,
        steps: Vec<AutomationStep>,
        enabled: bool,
    ) -> PomaResult<AutomationDefinition> {
        if steps.is_empty() {
            return Err(PomaError::Validation(
                "Añade al menos una acción a la automatización.".into(),
            ));
        }
        for s in &steps {
            if !matches!(
                s.action.as_str(),
                "optimizer_scan" | "clean_temp_safe" | "notify" | "ai_prompt"
            ) {
                return Err(PomaError::Validation(format!(
                    "Acción no soportada: {}",
                    s.action
                )));
            }
        }
        let steps_json = serde_json::to_string(&steps)?;
        self.db
            .create_automation(name, description, trigger_spec, &steps_json, enabled)
    }

    pub fn toggle_automation(&self, id: &str, enabled: bool) -> PomaResult<AutomationDefinition> {
        self.db.set_automation_enabled(id, enabled)
    }

    pub fn delete_automation(&self, id: &str) -> PomaResult<()> {
        self.db.delete_automation(id)
    }

    pub async fn run_automation(&self, id: &str) -> PomaResult<AutomationRunResult> {
        self.guardian.ensure_tool_allowed("automations.run")?;
        let def = self
            .db
            .get_automation(id)?
            .ok_or_else(|| PomaError::NotFound(format!("Automation {id}")))?;
        let steps: Vec<AutomationStep> = serde_json::from_str(&def.steps_json).unwrap_or_default();

        let mut outputs = Vec::new();
        for step in &steps {
            match step.action.as_str() {
                "optimizer_scan" => {
                    let snap = self.system.snapshot(true, false);
                    let findings = analyze_snapshot(&snap);
                    let confirmed = findings
                        .iter()
                        .filter(|f| matches!(f.category, crate::optimizer::FindingCategory::Confirmed))
                        .count();
                    outputs.push(format!(
                        "Diagnóstico: CPU {:.0}%, RAM {:.0}%, {} hallazgo(s) ({} confirmado(s)).",
                        snap.cpu.usage_percent,
                        snap.memory.usage_percent,
                        findings.len(),
                        confirmed
                    ));
                }
                "clean_temp_safe" => {
                    let res = execute_clean_temp_safe();
                    outputs.push(res.summary);
                }
                "notify" => {
                    let msg = if step.param.trim().is_empty() {
                        format!("Automatización '{}' ejecutada.", def.name)
                    } else {
                        step.param.trim().to_string()
                    };
                    outputs.push(format!("Notificación: {msg}"));
                }
                "ai_prompt" => {
                    let prompt = if step.param.trim().is_empty() {
                        "Resume brevemente el estado actual de mi equipo.".to_string()
                    } else {
                        step.param.trim().to_string()
                    };
                    let settings = self.db.get_all_settings().unwrap_or_default();
                    let provider_id = settings
                        .get("last_selected_provider")
                        .cloned()
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "ollama-local".into());
                    let model_id = settings.get("last_selected_model").cloned().unwrap_or_default();
                    if model_id.is_empty() {
                        outputs.push("IA omitida: no hay ningún modelo seleccionado en Ollama.".into());
                    } else if let Ok(provider) = self.registry.get_provider(&provider_id) {
                        let req = ChatRequest {
                            model: model_id.clone(),
                            messages: vec![ChatMessagePayload {
                                role: "user".into(),
                                content: prompt,
                            }],
                            temperature: Some(0.4),
                        };
                        let cancel = CancelFlag::new();
                        match provider.stream_chat(req, cancel, Box::new(|_, _, _, _| {})).await {
                            Ok((acc, _, _)) => {
                                let preview: String = acc.chars().take(240).collect();
                                outputs.push(format!("IA ({model_id}): {preview}"));
                            }
                            Err(e) => outputs.push(format!("Error IA ({model_id}): {e}")),
                        }
                    } else {
                        outputs.push("IA omitida: proveedor no disponible.".into());
                    }
                }
                other => outputs.push(format!("Acción desconocida omitida: {other}")),
            }
        }

        let summary = if outputs.is_empty() {
            "Automatización ejecutada sin pasos.".to_string()
        } else {
            outputs.join(" | ")
        };

        let _ = self.db.record_automation_run(id, "ok", &summary);
        let op_hash = compute_operation_hash("automations.run", &def.name, "automation", &def.steps_json);
        let _ = self.db.insert_audit(
            "automation",
            "automations.run",
            &def.name,
            None,
            &op_hash,
            "low",
            "executed",
            &summary,
            Some(&def.steps_json),
            None,
        );

        Ok(AutomationRunResult {
            automation_id: def.id,
            name: def.name,
            ok: true,
            summary,
            step_outputs: outputs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_automation_create_and_run_optimizer_scan() {
        let dir = tempdir().unwrap();
        let db = Arc::new(Database::open(&dir.path().join("auto.sqlite")).unwrap());
        let guardian = Arc::new(GuardianEngine::new(db.clone(), dir.path()).unwrap());
        let system = Arc::new(SystemMonitor::new());
        let registry = Arc::new(ProviderRegistry::new(db.clone()));
        let svc = AutomationsService::new(db.clone(), guardian, system, registry);

        let def = svc
            .create_automation(
                "Chequeo rápido",
                "Analiza el estado del equipo",
                "manual",
                vec![AutomationStep {
                    action: "optimizer_scan".into(),
                    param: "".into(),
                }],
                true,
            )
            .unwrap();

        let res = svc.run_automation(&def.id).await.unwrap();
        assert!(res.ok);
        assert!(res.summary.contains("Diagnóstico:"));

        let reloaded = db.get_automation(&def.id).unwrap().unwrap();
        assert!(reloaded.last_run_at.is_some());
    }
}
