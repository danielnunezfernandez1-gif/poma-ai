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
    #[serde(default)]
    pub folder_ids: Vec<String>,
    #[serde(default)]
    pub allow_session_remember: bool,
    #[serde(default)]
    pub screenshot_base64: Option<String>,
    #[serde(default)]
    pub preview_meta: Option<serde_json::Value>,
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
    /// Temporary scoped grants: `(tool_name, authorized_folder_id)` -> expiration.
    /// Destructive tools (`files.delete`) are strictly rejected from this cache.
    scoped_grants: Mutex<HashMap<(String, String), DateTime<Utc>>>,
}

impl GuardianEngine {
    pub fn new(db: Arc<Database>, app_data_dir: &Path) -> PomaResult<Self> {
        let backup_dir = app_data_dir.join("backups");
        std::fs::create_dir_all(&backup_dir)?;
        Ok(Self {
            db,
            backup_dir,
            pending: Mutex::new(HashMap::new()),
            scoped_grants: Mutex::new(HashMap::new()),
        })
    }

    pub fn grant_folder_scope(&self, tool: &str, folder_id: &str, ttl_secs: i64) -> PomaResult<()> {
        if tool == "files.delete" {
            return Err(PomaError::GuardianDenied(
                "Las operaciones destructivas (files.delete) nunca admiten autorización temporal reutilizable.".into(),
            ));
        }
        let ttl = ttl_secs.clamp(60, 3600);
        let expires = Utc::now() + Duration::seconds(ttl);
        let mut grants = self
            .scoped_grants
            .lock()
            .map_err(|_| PomaError::GuardianDenied("Guardian scope lock poisoned".into()))?;
        let now = Utc::now();
        grants.retain(|_, exp| *exp > now);
        grants.insert((tool.to_string(), folder_id.to_string()), expires);
        let _ = self.db.insert_audit(
            "user",
            tool,
            "grant_folder_scope",
            Some(folder_id),
            "",
            "medium",
            "approved",
            &format!("Autorización temporal concedida para carpeta '{folder_id}' ({ttl}s)"),
            None,
            None,
        );
        Ok(())
    }

    pub fn has_folder_scope(&self, tool: &str, folder_ids: &[String]) -> bool {
        if tool == "files.delete" || folder_ids.is_empty() {
            return false;
        }
        let Ok(mut grants) = self.scoped_grants.lock() else {
            return false;
        };
        let now = Utc::now();
        grants.retain(|_, exp| *exp > now);
        folder_ids
            .iter()
            .all(|fid| grants.get(&(tool.to_string(), fid.clone())).map(|exp| *exp > now).unwrap_or(false))
    }

    pub fn revoke_folder_scopes(&self, folder_id: &str) {
        if let Ok(mut grants) = self.scoped_grants.lock() {
            grants.retain(|(_, fid), _| fid != folder_id);
        }
    }

    pub fn revoke_tool_scopes(&self, tool: &str) {
        if let Ok(mut grants) = self.scoped_grants.lock() {
            grants.retain(|(t, _), _| t != tool);
        }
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
        self.request_authorization_with_scope(
            tool,
            action,
            target_path,
            summary,
            consequences,
            diff_preview,
            risk_level,
            params_json,
            Vec::new(),
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn request_authorization_with_scope(
        &self,
        tool: &str,
        action: &str,
        target_path: &str,
        summary: &str,
        consequences: Vec<String>,
        diff_preview: Option<String>,
        risk_level: RiskLevel,
        params_json: String,
        folder_ids: Vec<String>,
        allow_session_remember: bool,
    ) -> PomaResult<PendingAuthorization> {
        self.ensure_tool_allowed(tool)?;

        let id = Uuid::new_v4().to_string();
        let now = Utc::now();
        let ttl = self.auth_ttl_secs();
        let expires_dt = now + Duration::seconds(ttl);
        let operation_hash = compute_operation_hash(tool, action, target_path, &params_json);
        let safe_remember = allow_session_remember
            && tool != "files.delete"
            && tool != "browser.interact"
            && tool != "browser.extensions"
            && !risk_level.requires_enhanced_confirmation()
            && !folder_ids.is_empty();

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
            folder_ids,
            allow_session_remember: safe_remember,
            screenshot_base64: None,
            preview_meta: None,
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

    pub fn attach_preview(
        &self,
        auth_id: &str,
        screenshot_base64: Option<String>,
        preview_meta: Option<serde_json::Value>,
    ) -> PomaResult<PendingAuthorization> {
        let mut map = self
            .pending
            .lock()
            .map_err(|_| PomaError::GuardianDenied("Guardian state poisoned".into()))?;
        let item = map
            .get_mut(auth_id)
            .ok_or_else(|| PomaError::AuthorizationInvalid("Solicitud expirada o inexistente".into()))?;
        item.record.screenshot_base64 = screenshot_base64;
        item.record.preview_meta = preview_meta;
        Ok(item.record.clone())
    }

    pub fn approve_authorization(&self, auth_id: &str, expected_hash: &str) -> PomaResult<PendingAuthorization> {
        self.approve_authorization_with_scope(auth_id, expected_hash, false)
    }

    pub fn approve_authorization_with_scope(
        &self,
        auth_id: &str,
        expected_hash: &str,
        remember_for_folder: bool,
    ) -> PomaResult<PendingAuthorization> {
        let approved_record = {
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
            item.record.clone()
        };

        let _ = self.db.insert_audit(
            "user",
            &approved_record.tool,
            &format!("approve:{}", approved_record.action),
            Some(&approved_record.target_path),
            &approved_record.operation_hash,
            approved_record.risk_level.as_str(),
            "approved",
            &format!("Usuario aprobó: {}", approved_record.summary),
            None,
            None,
        );

        if remember_for_folder
            && approved_record.allow_session_remember
            && approved_record.tool != "files.delete"
            && !approved_record.folder_ids.is_empty()
        {
            for fid in &approved_record.folder_ids {
                let _ = self.grant_folder_scope(&approved_record.tool, fid, 900);
            }
        }

        Ok(approved_record)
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
