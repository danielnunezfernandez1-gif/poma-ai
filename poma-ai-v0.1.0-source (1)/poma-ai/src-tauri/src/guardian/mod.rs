pub mod path_guard;
pub mod policy;

use crate::db::{BackupRecord, Database};
use crate::error::{PomaError, PomaResult};
use crate::guardian::policy::{compute_operation_hash, sha256_bytes, RiskLevel};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingAuthorization {
    pub id: String,
    pub tool: String,
    pub action: String,
    pub target_path: String,
    pub summary: String,
    pub consequences: Vec<String>,
    pub diff_preview: Option<String>,
    pub risk_level: RiskLevel,
    pub requires_enhanced_confirm: bool,
    pub operation_hash: String,
    pub params_json: String,
    pub created_at: String,
    pub expires_at: String,
    pub approved: bool,
}

struct StoredAuth {
    record: PendingAuthorization,
    expires_at_dt: DateTime<Utc>,
    consumed: bool,
}

pub struct GuardianEngine {
    db: Arc<Database>,
    backup_dir: PathBuf,
    pending: Mutex<HashMap<String, StoredAuth>>,
}

impl GuardianEngine {
    pub fn new(db: Arc<Database>, app_data_dir: &Path) -> PomaResult<Self> {
        let backup_dir = app_data_dir.join("backups");
        std::fs::create_dir_all(&backup_dir)?;
        Ok(Self {
            db,
            backup_dir,
            pending: Mutex::new(HashMap::new()),
        })
    }

    fn auth_ttl_secs(&self) -> i64 {
        self.db
            .get_setting("guardian_auth_ttl_secs")
            .ok()
            .flatten()
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(120)
            .clamp(30, 600)
    }

    fn prune_expired(map: &mut HashMap<String, StoredAuth>) {
        let now = Utc::now();
        map.retain(|_, item| !item.consumed && item.expires_at_dt > now);
    }

    pub fn ensure_tool_allowed(&self, tool: &str) -> PomaResult<()> {
        let mode = self.db.get_tool_permission(tool)?;
        if mode == "deny" {
            let _ = self.db.insert_audit(
                "user",
                tool,
                "blocked",
                None,
                "",
                "medium",
                "denied",
                &format!("Herramienta '{tool}' bloqueada por política de Poma Guardian"),
                None,
                None,
            );
            return Err(PomaError::GuardianDenied(format!(
                "La herramienta '{tool}' está deshabilitada en la política de permisos."
            )));
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn request_authorization(
        &self,
        tool: &str,
        action: &str,
        target_path: &str,
        summary: &str,
        consequences: Vec<String>,
        diff_preview: Option<String>,
        risk_level: RiskLevel,
        params_json: String,
    ) -> PomaResult<PendingAuthorization> {
        self.ensure_tool_allowed(tool)?;

        let id = Uuid::new_v4().to_string();
        let now = Utc::now();
        let ttl = self.auth_ttl_secs();
        let expires_dt = now + Duration::seconds(ttl);
        let operation_hash = compute_operation_hash(tool, action, target_path, &params_json);

        let record = PendingAuthorization {
            id: id.clone(),
            tool: tool.to_string(),
            action: action.to_string(),
            target_path: target_path.to_string(),
            summary: summary.to_string(),
            consequences,
            diff_preview,
            risk_level,
            requires_enhanced_confirm: risk_level.requires_enhanced_confirmation(),
            operation_hash: operation_hash.clone(),
            params_json,
            created_at: now.to_rfc3339(),
            expires_at: expires_dt.to_rfc3339(),
            approved: false,
        };

        let mut map = self
            .pending
            .lock()
            .map_err(|_| PomaError::GuardianDenied("Guardian state poisoned".into()))?;
        Self::prune_expired(&mut map);
        map.insert(
            id,
            StoredAuth {
                record: record.clone(),
                expires_at_dt: expires_dt,
                consumed: false,
            },
        );

        let _ = self.db.insert_audit(
            "system",
            tool,
            &format!("request:{action}"),
            Some(target_path),
            &operation_hash,
            risk_level.as_str(),
            "pending",
            summary,
            None,
            None,
        );

        Ok(record)
    }

    pub fn approve_authorization(&self, auth_id: &str, expected_hash: &str) -> PomaResult<PendingAuthorization> {
        let mut map = self
            .pending
            .lock()
            .map_err(|_| PomaError::GuardianDenied("Guardian state poisoned".into()))?;
        Self::prune_expired(&mut map);

        let item = map
            .get_mut(auth_id)
            .ok_or_else(|| PomaError::AuthorizationInvalid("Solicitud expirada o inexistente".into()))?;

        if item.record.operation_hash != expected_hash {
            return Err(PomaError::AuthorizationInvalid(
                "El hash de la operación no coincide. Los parámetros cambiaron; solicita nueva autorización.".into(),
            ));
        }

        item.record.approved = true;
        let _ = self.db.insert_audit(
            "user",
            &item.record.tool,
            &format!("approve:{}", item.record.action),
            Some(&item.record.target_path),
            &item.record.operation_hash,
            item.record.risk_level.as_str(),
            "approved",
            &format!("Usuario aprobó: {}", item.record.summary),
            None,
            None,
        );
        Ok(item.record.clone())
    }

    pub fn deny_authorization(&self, auth_id: &str) -> PomaResult<()> {
        let mut map = self
            .pending
            .lock()
            .map_err(|_| PomaError::GuardianDenied("Guardian state poisoned".into()))?;
        if let Some(removed) = map.remove(auth_id) {
            let _ = self.db.insert_audit(
                "user",
                &removed.record.tool,
                &format!("deny:{}", removed.record.action),
                Some(&removed.record.target_path),
                &removed.record.operation_hash,
                removed.record.risk_level.as_str(),
                "denied",
                &format!("Usuario denegó: {}", removed.record.summary),
                None,
                None,
            );
        }
        Ok(())
    }

    /// Single-use consumption verifying approval, expiration, tool, action, path, and exact hash.
    pub fn consume_authorization(
        &self,
        auth_id: &str,
        tool: &str,
        action: &str,
        target_path: &str,
        params_json: &str,
    ) -> PomaResult<String> {
        let expected_hash = compute_operation_hash(tool, action, target_path, params_json);
        let mut map = self
            .pending
            .lock()
            .map_err(|_| PomaError::GuardianDenied("Guardian state poisoned".into()))?;
        Self::prune_expired(&mut map);

        let item = map
            .get_mut(auth_id)
            .ok_or_else(|| PomaError::AuthorizationInvalid("Autorización expirada, usada o inexistente".into()))?;

        if !item.record.approved {
            return Err(PomaError::GuardianDenied(
                "La operación aún no ha sido aprobada explícitamente por el usuario.".into(),
            ));
        }
        if item.record.operation_hash != expected_hash {
            item.consumed = true;
            return Err(PomaError::AuthorizationInvalid(
                "Los parámetros, ruta o contenido han cambiado respecto a lo autorizado. Solicita nueva confirmación.".into(),
            ));
        }
        item.consumed = true;
        Ok(expected_hash)
    }

    pub fn list_pending(&self) -> PomaResult<Vec<PendingAuthorization>> {
        let mut map = self
            .pending
            .lock()
            .map_err(|_| PomaError::GuardianDenied("Guardian state poisoned".into()))?;
        Self::prune_expired(&mut map);
        Ok(map.values().map(|v| v.record.clone()).collect())
    }

    /// Create an integrity-verified backup before mutating or deleting a file.
    pub fn create_backup(&self, original_path: &Path, audit_id: Option<&str>) -> PomaResult<BackupRecord> {
        let data = std::fs::read(original_path)?;
        let digest = sha256_bytes(&data);
        let backup_file_name = format!("{}_{}.bak", Uuid::new_v4(), &digest[..12]);
        let backup_path = self.backup_dir.join(backup_file_name);
        std::fs::write(&backup_path, &data)?;

        self.db.insert_backup(
            audit_id,
            &original_path.to_string_lossy(),
            &backup_path.to_string_lossy(),
            &digest,
            data.len() as i64,
        )
    }

    pub fn restore_backup(&self, backup_id: &str) -> PomaResult<BackupRecord> {
        let rec = self
            .db
            .get_backup(backup_id)?
            .ok_or_else(|| PomaError::NotFound(format!("Backup {backup_id}")))?;
        let data = std::fs::read(&rec.backup_path)?;
        let current_hash = sha256_bytes(&data);
        if current_hash != rec.sha256 {
            return Err(PomaError::GuardianDenied(
                "La integridad SHA-256 de la copia de seguridad no coincide. Restauración cancelada.".into(),
            ));
        }

        let target = Path::new(&rec.original_path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(target, &data)?;
        self.db.mark_backup_restored(backup_id)?;
        let _ = self.db.insert_audit(
            "user",
            "guardian.backup",
            "restore",
            Some(&rec.original_path),
            &current_hash,
            "medium",
            "executed",
            &format!("Copia restaurada en {}", rec.original_path),
            None,
            Some(backup_id),
        );
        self.db
            .get_backup(backup_id)?
            .ok_or_else(|| PomaError::NotFound(format!("Backup {backup_id}")))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_execution(
        &self,
        tool: &str,
        action: &str,
        target_path: Option<&str>,
        operation_hash: &str,
        risk_level: RiskLevel,
        status: &str,
        summary: &str,
        backup_id: Option<&str>,
    ) {
        let _ = self.db.insert_audit(
            "user",
            tool,
            action,
            target_path,
            operation_hash,
            risk_level.as_str(),
            status,
            summary,
            None,
            backup_id,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_authorization_single_use_and_hash_binding() {
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(Database::open(&dir.path().join("g.sqlite")).unwrap());
        let g = GuardianEngine::new(db, dir.path()).unwrap();

        let req = g
            .request_authorization(
                "files.write",
                "edit",
                "/tmp/demo.txt",
                "Editar demo.txt",
                vec!["Se sobrescribirá el contenido".into()],
                None,
                RiskLevel::Medium,
                "{\"content\":\"hola\"}".into(),
            )
            .unwrap();

        // Cannot consume before approval
        assert!(g
            .consume_authorization(&req.id, "files.write", "edit", "/tmp/demo.txt", "{\"content\":\"hola\"}")
            .is_err());

        // Wrong hash fails approval
        assert!(g.approve_authorization(&req.id, "badhash").is_err());

        // Valid approval
        g.approve_authorization(&req.id, &req.operation_hash).unwrap();

        // Tampered content rejected on consume
        assert!(g
            .consume_authorization(&req.id, "files.write", "edit", "/tmp/demo.txt", "{\"content\":\"evil\"}")
            .is_err());
    }

    #[test]
    fn test_backup_and_restore_integrity() {
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(Database::open(&dir.path().join("b.sqlite")).unwrap());
        let g = GuardianEngine::new(db, dir.path()).unwrap();

        let target = dir.path().join("doc.txt");
        std::fs::write(&target, b"original content").unwrap();
        let bak = g.create_backup(&target, None).unwrap();

        std::fs::write(&target, b"modified").unwrap();
        g.restore_backup(&bak.id).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"original content");
    }
}
