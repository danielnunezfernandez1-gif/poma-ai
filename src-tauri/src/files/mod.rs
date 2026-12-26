use crate::db::{AuthorizedFolder, Database};
use crate::error::{PomaError, PomaResult};
use crate::guardian::path_guard::{clean_display_path, resolve_authorized_path, validate_folder_to_authorize};
use crate::guardian::policy::{detect_injection_signals, RiskLevel};
use crate::guardian::{GuardianEngine, PendingAuthorization};
use serde::{Deserialize, Serialize};
use similar::TextDiff;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use walkdir::WalkDir;

const MAX_READ_BYTES: u64 = 512 * 1024; // 512 KB cap to keep RAM light

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub modified_epoch: Option<u64>,
    pub extension: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileReadResult {
    pub path: String,
    pub content: String,
    pub size_bytes: u64,
    pub truncated: bool,
    pub untrusted_warning: bool,
    pub injection_signals: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectAnalysis {
    pub root_path: String,
    pub total_files: usize,
    pub total_dirs: usize,
    pub total_size_bytes: u64,
    pub languages: HashMap<String, usize>,
    pub manifests: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchFileItem {
    pub source_path: String,
    pub destination_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchFileResult {
    pub operation: String,
    pub processed: Vec<BatchFileItem>,
    pub created_destination_dir: Option<String>,
    pub backup_ids: Vec<String>,
    pub validation_ms: u64,
    pub execution_ms: u64,
}

pub struct FilesService {
    db: Arc<Database>,
    guardian: Arc<GuardianEngine>,
}

impl FilesService {
    pub fn new(db: Arc<Database>, guardian: Arc<GuardianEngine>) -> Self {
        Self { db, guardian }
    }

    pub fn list_authorized_folders(&self) -> PomaResult<Vec<AuthorizedFolder>> {
        self.db.list_authorized_folders()
    }

    pub fn authorize_folder(
        &self,
        path: &str,
        label: &str,
        read_only: bool,
    ) -> PomaResult<AuthorizedFolder> {
        let canon = validate_folder_to_authorize(path)?;
        let canon_str = clean_display_path(&canon);
        let rec = self.db.add_authorized_folder(&canon_str, label, read_only)?;
        self.guardian.record_execution(
            "files.policy",
            "authorize_folder",
            Some(&canon_str),
            "",
            RiskLevel::Medium,
            "executed",
            &format!(
                "Carpeta autorizada ({}): {}",
                if read_only { "solo lectura" } else { "lectura y escritura" },
                canon_str
            ),
            None,
        );
        Ok(rec)
    }

    pub fn remove_authorized_folder(&self, id: &str) -> PomaResult<()> {
        self.db.remove_authorized_folder(id)?;
        self.guardian.revoke_folder_scopes(id);
        self.guardian.record_execution(
            "files.policy",
            "revoke_folder",
            None,
            "",
            RiskLevel::Low,
            "executed",
            "Carpeta eliminada de la lista de autorizadas",
            None,
        );
        Ok(())
    }

    pub fn list_directory(&self, dir_path: &str) -> PomaResult<Vec<FileEntry>> {
        self.guardian.ensure_tool_allowed("files.read")?;
        let authorized = self.db.list_authorized_folders()?;
        let (canon, _) = resolve_authorized_path(dir_path, &authorized, false)?;
        if !canon.is_dir() {
            return Err(PomaError::Validation("La ruta no es un directorio".into()));
        }

        let mut entries = Vec::new();
        for entry in std::fs::read_dir(&canon)? {
            let entry = entry?;
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };
            let p = entry.path();
            let modified_epoch = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs());
            entries.push(FileEntry {
                name: entry.file_name().to_string_lossy().into_owned(),
                path: p.to_string_lossy().into_owned(),
                is_dir: meta.is_dir(),
                size_bytes: meta.len(),
                modified_epoch,
                extension: p.extension().and_then(|e| e.to_str()).map(|s| s.to_lowercase()),
            });
        }
        entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(entries)
    }

    pub fn search_files(&self, root_path: &str, query: &str, limit: usize) -> PomaResult<Vec<FileEntry>> {
        self.guardian.ensure_tool_allowed("files.read")?;
        let authorized = self.db.list_authorized_folders()?;
        let (canon, _) = resolve_authorized_path(root_path, &authorized, false)?;
        let q = query.trim().to_lowercase();
        let max_results = limit.clamp(1, 200);
        let mut results = Vec::new();

        for entry in WalkDir::new(&canon)
            .max_depth(6)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| {
                let name = e.file_name().to_string_lossy();
                name != "node_modules" && name != ".git" && name != "target"
            })
            .filter_map(Result::ok)
        {
            if entry.depth() == 0 {
                continue;
            }
            let name = entry.file_name().to_string_lossy();
            if q.is_empty() || name.to_lowercase().contains(&q) {
                let meta = entry.metadata().ok();
                let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
                results.push(FileEntry {
                    name: name.into_owned(),
                    path: entry.path().to_string_lossy().into_owned(),
                    is_dir,
                    size_bytes: meta.as_ref().map(|m| m.len()).unwrap_or(0),
                    modified_epoch: meta
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs()),
                    extension: entry
                        .path()
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|s| s.to_lowercase()),
                });
                if results.len() >= max_results {
                    break;
                }
            }
        }
        Ok(results)
    }

    pub fn read_file(&self, file_path: &str) -> PomaResult<FileReadResult> {
        self.guardian.ensure_tool_allowed("files.read")?;
        let authorized = self.db.list_authorized_folders()?;
        let (canon, _) = resolve_authorized_path(file_path, &authorized, false)?;
        if !canon.is_file() {
            return Err(PomaError::Validation("La ruta no es un archivo regular".into()));
        }

        let meta = std::fs::metadata(&canon)?;
        let size_bytes = meta.len();
        let bytes = std::fs::read(&canon)?;
        let truncated = bytes.len() as u64 > MAX_READ_BYTES;
        let slice = if truncated {
            &bytes[..MAX_READ_BYTES as usize]
        } else {
            &bytes[..]
        };
        let content = String::from_utf8_lossy(slice).into_owned();
        let signals: Vec<String> = detect_injection_signals(&content)
            .into_iter()
            .map(str::to_string)
            .collect();

        Ok(FileReadResult {
            path: canon.to_string_lossy().into_owned(),
            content,
            size_bytes,
            truncated,
            untrusted_warning: !signals.is_empty(),
            injection_signals: signals,
        })
    }

    pub fn analyze_project(&self, root_path: &str) -> PomaResult<ProjectAnalysis> {
        self.guardian.ensure_tool_allowed("files.read")?;
        let authorized = self.db.list_authorized_folders()?;
        let (canon, _) = resolve_authorized_path(root_path, &authorized, false)?;

        let mut total_files = 0usize;
        let mut total_dirs = 0usize;
        let mut total_size_bytes = 0u64;
        let mut languages: HashMap<String, usize> = HashMap::new();
        let mut manifests = Vec::new();
        let known_manifests = [
            "Cargo.toml",
            "package.json",
            "pyproject.toml",
            "requirements.txt",
            "go.mod",
            "pom.xml",
            "CMakeLists.txt",
            "tauri.conf.json",
        ];

        for entry in WalkDir::new(&canon)
            .max_depth(6)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| {
                let n = e.file_name().to_string_lossy();
                n != "node_modules" && n != ".git" && n != "target" && n != "dist"
            })
            .filter_map(Result::ok)
        {
            if entry.depth() == 0 {
                continue;
            }
            if entry.file_type().is_dir() {
                total_dirs += 1;
            } else if entry.file_type().is_file() {
                total_files += 1;
                if let Ok(m) = entry.metadata() {
                    total_size_bytes += m.len();
                }
                let fname = entry.file_name().to_string_lossy().into_owned();
                if known_manifests.contains(&fname.as_str()) {
                    manifests.push(entry.path().to_string_lossy().into_owned());
                }
                if let Some(ext) = entry.path().extension().and_then(|e| e.to_str()) {
                    let lang = match ext.to_lowercase().as_str() {
                        "rs" => "Rust",
                        "ts" | "tsx" => "TypeScript",
                        "js" | "jsx" => "JavaScript",
                        "py" => "Python",
                        "json" => "JSON",
                        "md" => "Markdown",
                        "css" | "scss" => "CSS",
                        "html" => "HTML",
                        "toml" | "yaml" | "yml" => "Config",
                        "sql" => "SQL",
                        "ps1" | "bat" | "sh" => "Shell/Script",
                        _ => "Otros",
                    };
                    *languages.entry(lang.to_string()).or_insert(0) += 1;
                }
            }
        }

        Ok(ProjectAnalysis {
            root_path: canon.to_string_lossy().into_owned(),
            total_files,
            total_dirs,
            total_size_bytes,
            languages,
            manifests,
        })
    }

    pub fn request_write_file(
        &self,
        file_path: &str,
        new_content: &str,
    ) -> PomaResult<PendingAuthorization> {
        let authorized = self.db.list_authorized_folders()?;
        let (canon, folder) = resolve_authorized_path(file_path, &authorized, true)?;
        let exists = canon.exists();
        let (action, old_content, consequences, risk) = if exists {
            let old = std::fs::read_to_string(&canon).unwrap_or_default();
            (
                "edit",
                old,
                vec![
                    "Se creará una copia de seguridad automática verificada con SHA-256 antes de editar.".into(),
                    "El contenido del archivo será reemplazado por la nueva versión.".into(),
                ],
                RiskLevel::Medium,
            )
        } else {
            (
                "create",
                String::new(),
                vec![
                    "Se creará un nuevo archivo dentro de la carpeta autorizada.".into(),
                ],
                RiskLevel::Low,
            )
        };

        let diff = TextDiff::from_lines(old_content.as_str(), new_content)
            .unified_diff()
            .header("actual", "propuesto")
            .to_string();

        let canon_str = clean_display_path(&canon);
        let params_json = serde_json::json!({ "content": new_content }).to_string();
        let summary = if exists {
            format!("Modificar archivo {}", canon.file_name().unwrap_or_default().to_string_lossy())
        } else {
            format!("Crear archivo {}", canon.file_name().unwrap_or_default().to_string_lossy())
        };

        self.guardian.request_authorization_with_scope(
            "files.write",
            action,
            &canon_str,
            &summary,
            consequences,
            Some(diff),
            risk,
            params_json,
            vec![folder.id],
            true,
        )
    }

    pub fn execute_write_file(
        &self,
        auth_id: &str,
        file_path: &str,
        new_content: &str,
    ) -> PomaResult<Option<String>> {
        let authorized = self.db.list_authorized_folders()?;
        let (canon, _) = resolve_authorized_path(file_path, &authorized, true)?;
        let exists = canon.exists();
        let action = if exists { "edit" } else { "create" };
        let canon_str = clean_display_path(&canon);
        let params_json = serde_json::json!({ "content": new_content }).to_string();

        let op_hash = self
            .guardian
            .consume_authorization(auth_id, "files.write", action, &canon_str, &params_json)?;

        let backup_id = if exists {
            Some(self.guardian.create_backup(&canon, None)?.id)
        } else {
            None
        };

        if let Some(parent) = canon.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&canon, new_content.as_bytes())?;

        self.guardian.record_execution(
            "files.write",
            action,
            Some(&canon_str),
            &op_hash,
            if exists { RiskLevel::Medium } else { RiskLevel::Low },
            "executed",
            &format!("Archivo {} correctamente: {canon_str}", if exists { "modificado" } else { "creado" }),
            backup_id.as_deref(),
        );
        Ok(backup_id)
    }

    pub fn request_delete_file(&self, file_path: &str) -> PomaResult<PendingAuthorization> {
        let authorized = self.db.list_authorized_folders()?;
        let (canon, _) = resolve_authorized_path(file_path, &authorized, true)?;
        if !canon.exists() || !canon.is_file() {
            return Err(PomaError::NotFound("El archivo no existe o no es un archivo regular".into()));
        }
        let canon_str = clean_display_path(&canon);
        let params_json = serde_json::json!({ "delete": true }).to_string();

        // Destructive deletes NEVER permit reusable session grants (`allow_session_remember = false`).
        self.guardian.request_authorization_with_scope(
            "files.delete",
            "delete",
            &canon_str,
            &format!("Eliminar archivo {}", Path::new(&canon_str).file_name().unwrap_or_default().to_string_lossy()),
            vec![
                "Operación destructiva: se requiere confirmación reforzada.".into(),
                "Se guardará una copia de seguridad automática en Poma Guardian antes de eliminar.".into(),
            ],
            None,
            RiskLevel::High,
            params_json,
            Vec::new(),
            false,
        )
    }

    pub fn execute_delete_file(&self, auth_id: &str, file_path: &str) -> PomaResult<String> {
        let authorized = self.db.list_authorized_folders()?;
        let (canon, _) = resolve_authorized_path(file_path, &authorized, true)?;
        let canon_str = clean_display_path(&canon);
        let params_json = serde_json::json!({ "delete": true }).to_string();

        let op_hash = self
            .guardian
            .consume_authorization(auth_id, "files.delete", "delete", &canon_str, &params_json)?;

        let backup = self.guardian.create_backup(&canon, None)?;
        std::fs::remove_file(&canon)?;

        self.guardian.record_execution(
            "files.delete",
            "delete",
            Some(&canon_str),
            &op_hash,
            RiskLevel::High,
            "executed",
            &format!("Archivo eliminado (copia recuperable {}): {canon_str}", backup.id),
            Some(&backup.id),
        );
        Ok(backup.id)
    }

    pub fn request_create_directory(&self, dir_path: &str) -> PomaResult<PendingAuthorization> {
        let authorized = self.db.list_authorized_folders()?;
        let (canon, folder) = resolve_authorized_path(dir_path, &authorized, true)?;
        let canon_str = clean_display_path(&canon);
        let params_json = serde_json::json!({ "mkdir": true, "path": canon_str }).to_string();
        let name = canon
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();

        self.guardian.request_authorization_with_scope(
            "files.write",
            "mkdir",
            &canon_str,
            &format!("Crear carpeta {name}"),
            vec!["Se creará la carpeta (y subcarpetas intermedias si faltan) dentro de la ruta autorizada.".into()],
            None,
            RiskLevel::Low,
            params_json,
            vec![folder.id],
            true,
        )
    }

    pub fn execute_create_directory(&self, auth_id: &str, dir_path: &str) -> PomaResult<()> {
        let authorized = self.db.list_authorized_folders()?;
        let (canon, _) = resolve_authorized_path(dir_path, &authorized, true)?;
        let canon_str = clean_display_path(&canon);
        let params_json = serde_json::json!({ "mkdir": true, "path": canon_str }).to_string();

        let op_hash = self
            .guardian
            .consume_authorization(auth_id, "files.write", "mkdir", &canon_str, &params_json)?;

        std::fs::create_dir_all(&canon)?;
        self.guardian.record_execution(
            "files.write",
            "mkdir",
            Some(&canon_str),
            &op_hash,
            RiskLevel::Low,
            "executed",
            &format!("Carpeta creada correctamente: {canon_str}"),
            None,
        );
        Ok(())
    }

    pub fn request_move_file(
        &self,
        src_path: &str,
        dst_path: &str,
    ) -> PomaResult<PendingAuthorization> {
        let authorized = self.db.list_authorized_folders()?;
        let (src_canon, src_folder) = resolve_authorized_path(src_path, &authorized, true)?;
        let (dst_canon, dst_folder) = resolve_authorized_path(dst_path, &authorized, true)?;
        if !src_canon.exists() {
            return Err(PomaError::NotFound(format!(
                "El origen no existe: {}",
                clean_display_path(&src_canon)
            )));
        }
        let src_str = clean_display_path(&src_canon);
        let dst_str = clean_display_path(&dst_canon);
        let params_json = serde_json::json!({ "src": src_str, "dst": dst_str }).to_string();
        let mut consequences = vec![
            format!("Origen: {src_str}"),
            format!("Destino: {dst_str}"),
        ];
        if dst_canon.exists() && dst_canon.is_file() {
            consequences.push("El destino ya existe; se creará una copia de seguridad SHA-256 antes de sobrescribirlo.".into());
        }
        let mut folder_ids = vec![src_folder.id];
        if !folder_ids.contains(&dst_folder.id) {
            folder_ids.push(dst_folder.id);
        }

        self.guardian.request_authorization_with_scope(
            "files.move",
            "move",
            &dst_str,
            &format!(
                "Mover/renombrar {} → {}",
                src_canon.file_name().unwrap_or_default().to_string_lossy(),
                dst_canon.file_name().unwrap_or_default().to_string_lossy()
            ),
            consequences,
            None,
            RiskLevel::Medium,
            params_json,
            folder_ids,
            true,
        )
    }

    pub fn execute_move_file(
        &self,
        auth_id: &str,
        src_path: &str,
        dst_path: &str,
    ) -> PomaResult<Option<String>> {
        let authorized = self.db.list_authorized_folders()?;
        let (src_canon, _) = resolve_authorized_path(src_path, &authorized, true)?;
        let (dst_canon, _) = resolve_authorized_path(dst_path, &authorized, true)?;
        let src_str = clean_display_path(&src_canon);
        let dst_str = clean_display_path(&dst_canon);
        let params_json = serde_json::json!({ "src": src_str, "dst": dst_str }).to_string();

        let op_hash = self
            .guardian
            .consume_authorization(auth_id, "files.move", "move", &dst_str, &params_json)?;

        let backup_id = if dst_canon.exists() && dst_canon.is_file() {
            Some(self.guardian.create_backup(&dst_canon, None)?.id)
        } else {
            None
        };

        if let Some(parent) = dst_canon.parent() {
            std::fs::create_dir_all(parent)?;
        }

        if let Err(_rename_err) = std::fs::rename(&src_canon, &dst_canon) {
            if src_canon.is_file() {
                std::fs::copy(&src_canon, &dst_canon)?;
                std::fs::remove_file(&src_canon)?;
            } else {
                return Err(PomaError::Io(
                    "No se pudo mover el directorio (posible cruce de unidad).".into(),
                ));
            }
        }

        self.guardian.record_execution(
            "files.move",
            "move",
            Some(&dst_str),
            &op_hash,
            RiskLevel::Medium,
            "executed",
            &format!("Movido/renombrado: {src_str} → {dst_str}"),
            backup_id.as_deref(),
        );
        Ok(backup_id)
    }

    /// Validates an entire batch atomically against ONE snapshot of authorized folders.
    /// Rejects the whole batch before touching disk if any single source or destination fails security checks.
    fn validate_batch_pairs(
        &self,
        sources: &[String],
        destination_dir: &str,
        create_destination_dir: bool,
    ) -> PomaResult<(Vec<(std::path::PathBuf, std::path::PathBuf)>, std::path::PathBuf, Vec<String>, u64)> {
        let t0 = std::time::Instant::now();
        if sources.is_empty() {
            return Err(PomaError::Validation("Debes indicar al menos un archivo.".into()));
        }
        let authorized = self.db.list_authorized_folders()?;
        let (dst_dir_canon, dst_dir_folder) =
            resolve_authorized_path(destination_dir, &authorized, true)?;

        if dst_dir_canon.exists() && !dst_dir_canon.is_dir() {
            return Err(PomaError::Validation(format!(
                "La ruta destino no es una carpeta: {}",
                clean_display_path(&dst_dir_canon)
            )));
        }
        if !dst_dir_canon.exists() && !create_destination_dir {
            return Err(PomaError::NotFound(format!(
                "La carpeta destino no existe: {}. Indica create_destination_dir=true para crearla.",
                clean_display_path(&dst_dir_canon)
            )));
        }

        let mut folder_ids = vec![dst_dir_folder.id];
        let mut pairs = Vec::with_capacity(sources.len());
        let mut seen_dst = std::collections::HashSet::new();

        for raw_src in sources {
            let (src_canon, src_folder) = resolve_authorized_path(raw_src, &authorized, true)?;
            if !src_canon.exists() {
                return Err(PomaError::NotFound(format!(
                    "El archivo de origen no existe: {}",
                    clean_display_path(&src_canon)
                )));
            }
            let file_name = src_canon
                .file_name()
                .ok_or_else(|| PomaError::Validation("Nombre de archivo inválido en el lote.".into()))?;
            let dst_candidate = dst_dir_canon.join(file_name);
            let dst_candidate_str = clean_display_path(&dst_candidate);
            let (dst_canon, dst_folder) =
                resolve_authorized_path(&dst_candidate_str, &authorized, true)?;

            if !seen_dst.insert(clean_display_path(&dst_canon).to_lowercase()) {
                return Err(PomaError::Validation(format!(
                    "Colisión de destino en el lote: {}",
                    clean_display_path(&dst_canon)
                )));
            }
            if !folder_ids.contains(&src_folder.id) {
                folder_ids.push(src_folder.id);
            }
            if !folder_ids.contains(&dst_folder.id) {
                folder_ids.push(dst_folder.id);
            }
            pairs.push((src_canon, dst_canon));
        }

        Ok((pairs, dst_dir_canon, folder_ids, t0.elapsed().as_millis() as u64))
    }

    pub fn request_batch_move(
        &self,
        sources: &[String],
        destination_dir: &str,
        create_destination_dir: bool,
    ) -> PomaResult<PendingAuthorization> {
        let (pairs, dst_dir_canon, folder_ids, _val_ms) =
            self.validate_batch_pairs(sources, destination_dir, create_destination_dir)?;
        let dst_dir_str = clean_display_path(&dst_dir_canon);
        let items: Vec<serde_json::Value> = pairs
            .iter()
            .map(|(s, d)| serde_json::json!({ "src": clean_display_path(s), "dst": clean_display_path(d) }))
            .collect();
        let params_json = serde_json::json!({
            "batch": "move",
            "create_destination_dir": create_destination_dir,
            "destination_dir": dst_dir_str,
            "items": items,
        })
        .to_string();

        let mut consequences = vec![format!(
            "Se moverán {} archivo(s) hacia '{}'.",
            pairs.len(),
            dst_dir_str
        )];
        if create_destination_dir && !dst_dir_canon.exists() {
            consequences.push(format!("Se creará primero la carpeta destino '{}'.", dst_dir_str));
        }
        let overwrites = pairs.iter().filter(|(_, d)| d.exists() && d.is_file()).count();
        if overwrites > 0 {
            consequences.push(format!(
                "{overwrites} archivo(s) ya existen en destino; se creará copia SHA-256 antes de sobrescribir."
            ));
        }

        let preview = pairs
            .iter()
            .map(|(s, d)| format!("{} → {}", clean_display_path(s), clean_display_path(d)))
            .collect::<Vec<_>>()
            .join("\n");

        self.guardian.request_authorization_with_scope(
            "files.move",
            "batch_move",
            &dst_dir_str,
            &format!("Mover {} archivo(s) a {}", pairs.len(), dst_dir_canon.file_name().unwrap_or_default().to_string_lossy()),
            consequences,
            Some(preview),
            RiskLevel::Medium,
            params_json,
            folder_ids,
            true,
        )
    }

    pub fn execute_batch_move(
        &self,
        auth_id: &str,
        sources: &[String],
        destination_dir: &str,
        create_destination_dir: bool,
    ) -> PomaResult<BatchFileResult> {
        let (pairs, dst_dir_canon, _folder_ids, validation_ms) =
            self.validate_batch_pairs(sources, destination_dir, create_destination_dir)?;
        let dst_dir_str = clean_display_path(&dst_dir_canon);
        let items: Vec<serde_json::Value> = pairs
            .iter()
            .map(|(s, d)| serde_json::json!({ "src": clean_display_path(s), "dst": clean_display_path(d) }))
            .collect();
        let params_json = serde_json::json!({
            "batch": "move",
            "create_destination_dir": create_destination_dir,
            "destination_dir": dst_dir_str,
            "items": items,
        })
        .to_string();

        let op_hash = self
            .guardian
            .consume_authorization(auth_id, "files.move", "batch_move", &dst_dir_str, &params_json)?;

        let t_exec = std::time::Instant::now();
        let mut created_dir: Option<String> = None;
        if create_destination_dir && !dst_dir_canon.exists() {
            std::fs::create_dir_all(&dst_dir_canon)?;
            created_dir = Some(dst_dir_str.clone());
        }

        let mut backup_ids = Vec::new();
        let mut processed = Vec::with_capacity(pairs.len());
        for (src_canon, dst_canon) in &pairs {
            if src_canon == dst_canon {
                processed.push(BatchFileItem {
                    source_path: clean_display_path(src_canon),
                    destination_path: clean_display_path(dst_canon),
                });
                continue;
            }
            if dst_canon.exists() && dst_canon.is_file() {
                backup_ids.push(self.guardian.create_backup(dst_canon, None)?.id);
            }
            if let Err(_rename_err) = std::fs::rename(src_canon, dst_canon) {
                if src_canon.is_file() {
                    std::fs::copy(src_canon, dst_canon)?;
                    std::fs::remove_file(src_canon)?;
                } else {
                    return Err(PomaError::Io(
                        "No se pudo mover el directorio (posible cruce de unidad).".into(),
                    ));
                }
            }
            processed.push(BatchFileItem {
                source_path: clean_display_path(src_canon),
                destination_path: clean_display_path(dst_canon),
            });
        }
        let execution_ms = t_exec.elapsed().as_millis() as u64;

        let detail = serde_json::json!({
            "count": processed.len(),
            "created_destination_dir": created_dir,
            "validation_ms": validation_ms,
            "execution_ms": execution_ms,
            "items": processed,
        })
        .to_string();

        let _ = self.db.insert_audit(
            "user",
            "files.move",
            "batch_move",
            Some(&dst_dir_str),
            &op_hash,
            RiskLevel::Medium.as_str(),
            "executed",
            &format!(
                "Lote movido: {} archivo(s) → {dst_dir_str} ({execution_ms} ms)",
                processed.len()
            ),
            Some(&detail),
            backup_ids.first().map(String::as_str),
        );

        Ok(BatchFileResult {
            operation: "batch_move".into(),
            processed,
            created_destination_dir: created_dir,
            backup_ids,
            validation_ms,
            execution_ms,
        })
    }

    pub fn request_batch_copy(
        &self,
        sources: &[String],
        destination_dir: &str,
        create_destination_dir: bool,
    ) -> PomaResult<PendingAuthorization> {
        let (pairs, dst_dir_canon, folder_ids, _val_ms) =
            self.validate_batch_pairs(sources, destination_dir, create_destination_dir)?;
        let dst_dir_str = clean_display_path(&dst_dir_canon);
        let items: Vec<serde_json::Value> = pairs
            .iter()
            .map(|(s, d)| serde_json::json!({ "src": clean_display_path(s), "dst": clean_display_path(d) }))
            .collect();
        let params_json = serde_json::json!({
            "batch": "copy",
            "create_destination_dir": create_destination_dir,
            "destination_dir": dst_dir_str,
            "items": items,
        })
        .to_string();

        let mut consequences = vec![format!(
            "Se copiarán {} archivo(s) hacia '{}' (los originales se conservan).",
            pairs.len(),
            dst_dir_str
        )];
        if create_destination_dir && !dst_dir_canon.exists() {
            consequences.push(format!("Se creará primero la carpeta destino '{}'.", dst_dir_str));
        }
        let overwrites = pairs.iter().filter(|(_, d)| d.exists() && d.is_file()).count();
        if overwrites > 0 {
            consequences.push(format!(
                "{overwrites} archivo(s) ya existen en destino; se creará copia SHA-256 antes de sobrescribir."
            ));
        }

        let preview = pairs
            .iter()
            .map(|(s, d)| format!("{} ⇢ {}", clean_display_path(s), clean_display_path(d)))
            .collect::<Vec<_>>()
            .join("\n");

        self.guardian.request_authorization_with_scope(
            "files.write",
            "batch_copy",
            &dst_dir_str,
            &format!("Copiar {} archivo(s) a {}", pairs.len(), dst_dir_canon.file_name().unwrap_or_default().to_string_lossy()),
            consequences,
            Some(preview),
            RiskLevel::Low,
            params_json,
            folder_ids,
            true,
        )
    }

    pub fn execute_batch_copy(
        &self,
        auth_id: &str,
        sources: &[String],
        destination_dir: &str,
        create_destination_dir: bool,
    ) -> PomaResult<BatchFileResult> {
        let (pairs, dst_dir_canon, _folder_ids, validation_ms) =
            self.validate_batch_pairs(sources, destination_dir, create_destination_dir)?;
        let dst_dir_str = clean_display_path(&dst_dir_canon);
        let items: Vec<serde_json::Value> = pairs
            .iter()
            .map(|(s, d)| serde_json::json!({ "src": clean_display_path(s), "dst": clean_display_path(d) }))
            .collect();
        let params_json = serde_json::json!({
            "batch": "copy",
            "create_destination_dir": create_destination_dir,
            "destination_dir": dst_dir_str,
            "items": items,
        })
        .to_string();

        let op_hash = self
            .guardian
            .consume_authorization(auth_id, "files.write", "batch_copy", &dst_dir_str, &params_json)?;

        let t_exec = std::time::Instant::now();
        let mut created_dir: Option<String> = None;
        if create_destination_dir && !dst_dir_canon.exists() {
            std::fs::create_dir_all(&dst_dir_canon)?;
            created_dir = Some(dst_dir_str.clone());
        }

        let mut backup_ids = Vec::new();
        let mut processed = Vec::with_capacity(pairs.len());
        for (src_canon, dst_canon) in &pairs {
            if !src_canon.is_file() {
                return Err(PomaError::Validation(format!(
                    "La copia agrupada solo admite archivos regulares: {}",
                    clean_display_path(src_canon)
                )));
            }
            if dst_canon.exists() && dst_canon.is_file() {
                backup_ids.push(self.guardian.create_backup(dst_canon, None)?.id);
            }
            std::fs::copy(src_canon, dst_canon)?;
            processed.push(BatchFileItem {
                source_path: clean_display_path(src_canon),
                destination_path: clean_display_path(dst_canon),
            });
        }
        let execution_ms = t_exec.elapsed().as_millis() as u64;

        let detail = serde_json::json!({
            "count": processed.len(),
            "created_destination_dir": created_dir,
            "validation_ms": validation_ms,
            "execution_ms": execution_ms,
            "items": processed,
        })
        .to_string();

        let _ = self.db.insert_audit(
            "user",
            "files.write",
            "batch_copy",
            Some(&dst_dir_str),
            &op_hash,
            RiskLevel::Low.as_str(),
            "executed",
            &format!(
                "Lote copiado: {} archivo(s) → {dst_dir_str} ({execution_ms} ms)",
                processed.len()
            ),
            Some(&detail),
            backup_ids.first().map(String::as_str),
        );

        Ok(BatchFileResult {
            operation: "batch_copy".into(),
            processed,
            created_destination_dir: created_dir,
            backup_ids,
            validation_ms,
            execution_ms,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_authorized_write_edit_and_backup_restore() {
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(Database::open(&dir.path().join("f.sqlite")).unwrap());
        let guardian = Arc::new(GuardianEngine::new(db.clone(), dir.path()).unwrap());
        let files = FilesService::new(db, guardian.clone());

        let work = dir.path().join("work");
        std::fs::create_dir_all(&work).unwrap();
        files
            .authorize_folder(work.to_str().unwrap(), "Test Work", false)
            .unwrap();

        let target = work.join("hello.txt");
        let req = files
            .request_write_file(target.to_str().unwrap(), "v1")
            .unwrap();
        guardian
            .approve_authorization(&req.id, &req.operation_hash)
            .unwrap();
        files
            .execute_write_file(&req.id, target.to_str().unwrap(), "v1")
            .unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "v1");

        // Edit creates backup
        let req2 = files
            .request_write_file(target.to_str().unwrap(), "v2")
            .unwrap();
        assert!(req2.diff_preview.as_deref().unwrap_or("").contains("-v1"));
        guardian
            .approve_authorization(&req2.id, &req2.operation_hash)
            .unwrap();
        let bak_id = files
            .execute_write_file(&req2.id, target.to_str().unwrap(), "v2")
            .unwrap()
            .unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "v2");

        // Restore recovers v1
        guardian.restore_backup(&bak_id).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "v1");

        // Delete requires approval + saves backup
        let del = files.request_delete_file(target.to_str().unwrap()).unwrap();
        assert!(del.requires_enhanced_confirm);
        guardian.approve_authorization(&del.id, &del.operation_hash).unwrap();
        let del_bak = files.execute_delete_file(&del.id, target.to_str().unwrap()).unwrap();
        assert!(!target.exists());
        guardian.restore_backup(&del_bak).unwrap();
        assert!(target.exists());
    }

    #[test]
    fn test_authorized_mkdir_and_move() {
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(Database::open(&dir.path().join("fm.sqlite")).unwrap());
        let guardian = Arc::new(GuardianEngine::new(db.clone(), dir.path()).unwrap());
        let files = FilesService::new(db, guardian.clone());

        let work = dir.path().join("work");
        std::fs::create_dir_all(&work).unwrap();
        files
            .authorize_folder(work.to_str().unwrap(), "Work", false)
            .unwrap();

        let sub = work.join("sub").join("nested");
        let mk_req = files.request_create_directory(sub.to_str().unwrap()).unwrap();
        guardian
            .approve_authorization(&mk_req.id, &mk_req.operation_hash)
            .unwrap();
        files
            .execute_create_directory(&mk_req.id, sub.to_str().unwrap())
            .unwrap();
        assert!(sub.is_dir());

        let src = work.join("a.txt");
        let dst = sub.join("b.txt");
        std::fs::write(&src, "contenido").unwrap();
        let mv_req = files
            .request_move_file(src.to_str().unwrap(), dst.to_str().unwrap())
            .unwrap();
        guardian
            .approve_authorization(&mv_req.id, &mv_req.operation_hash)
            .unwrap();
        files
            .execute_move_file(&mv_req.id, src.to_str().unwrap(), dst.to_str().unwrap())
            .unwrap();
        assert!(!src.exists());
        assert_eq!(std::fs::read_to_string(&dst).unwrap(), "contenido");
    }
}
