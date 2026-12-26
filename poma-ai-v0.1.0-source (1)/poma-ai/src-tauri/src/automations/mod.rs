use crate::db::{AutomationDefinition, Database};
use crate::error::{PomaError, PomaResult};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Architectural interface for v0.2.0 automations.
/// Execution is intentionally NOT implemented in v0.1.0 so Poma AI never
/// simulates capabilities or executes unverified background actions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomationCapabilityInfo {
    pub version_target: String,
    pub execution_enabled: bool,
    pub supported_triggers: Vec<String>,
    pub security_requirement: String,
    pub definitions: Vec<AutomationDefinition>,
}

pub trait AutomationRunner: Send + Sync {
    fn validate(&self, def: &AutomationDefinition) -> PomaResult<()>;
    fn execute_dry_run(&self, def: &AutomationDefinition) -> PomaResult<String>;
}

pub struct AutomationsService {
    db: Arc<Database>,
}

impl AutomationsService {
    pub fn new(db: Arc<Database>) -> Self {
        Self { db }
    }

    pub fn get_overview(&self) -> PomaResult<AutomationCapabilityInfo> {
        Ok(AutomationCapabilityInfo {
            version_target: "v0.2.0".into(),
            execution_enabled: false,
            supported_triggers: vec![
                "manual (planificado)".into(),
                "horario local (planificado)".into(),
                "evento de archivo autorizado (planificado)".into(),
                "umbral de CPU/RAM/disco (planificado)".into(),
            ],
            security_requirement: "Cada paso automatizado pasará por Poma Guardian con permisos explícitos, vista previa y registro de auditoría.".into(),
            definitions: self.db.list_automations()?,
        })
    }

    pub fn trigger_stub(&self, _id: &str) -> PomaResult<()> {
        Err(PomaError::NotImplemented(
            "La ejecución de automatizaciones está diseñada como arquitectura en v0.1.0 y se habilitará en v0.2.0.".into(),
        ))
    }
}
