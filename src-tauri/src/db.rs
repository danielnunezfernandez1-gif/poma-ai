use crate::error::{PomaError, PomaResult};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub base_url: String,
    pub is_enabled: bool,
    pub is_default: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatProject {
    pub id: String,
    pub name: String,
    pub description: String,
    pub created_at: String,
    pub updated_at: String,
    pub conversation_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectFolder {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub created_at: String,
    pub updated_at: String,
    pub conversation_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationRecord {
    pub id: String,
    pub title: String,
    pub provider_id: String,
    pub model_id: String,
    pub system_prompt: String,
    pub project_id: Option<String>,
    pub folder_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub message_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageRecord {
    pub id: String,
    pub conversation_id: String,
    pub role: String,
    pub kind: String,
    pub content: String,
    pub model_id: Option<String>,
    pub eval_count: Option<i64>,
    pub duration_ms: Option<i64>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthorizedFolder {
    pub id: String,
    pub path: String,
    pub label: String,
    pub read_only: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FolderAccessRequestRecord {
    pub id: String,
    pub conversation_id: String,
    pub reason: String,
    pub requested_paths: Vec<String>,
    pub approved_paths: Vec<String>,
    pub denied_paths: Vec<String>,
    pub status: String, // "pending" | "resolved"
    pub created_at: String,
    pub resolved_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolPermission {
    pub tool_name: String,
    pub mode: String, // "ask" | "deny"
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogEntry {
    pub id: String,
    pub timestamp: String,
    pub actor: String,
    pub tool: String,
    pub action: String,
    pub target_path: Option<String>,
    pub operation_hash: String,
    pub risk_level: String,
    pub status: String,
    pub summary: String,
    pub detail_json: Option<String>,
    pub backup_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupRecord {
    pub id: String,
    pub audit_id: Option<String>,
    pub original_path: String,
    pub backup_path: String,
    pub sha256: String,
    pub size_bytes: i64,
    pub created_at: String,
    pub restored_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomationDefinition {
    pub id: String,
    pub name: String,
    pub description: String,
    pub trigger_spec: String,
    pub steps_json: String,
    pub enabled: bool,
    pub status: String,
    pub created_at: String,
    pub last_run_at: Option<String>,
    pub last_result: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatActivityEvent {
    pub id: String,
    pub conversation_id: String,
    pub message_id: Option<String>,
    pub turn_id: String,
    pub kind: String, // "tool" | "web_search" | "web_fetch" | "browser_action" | "extension" | "guardian" | "process"
    pub title: String,
    pub detail: String,
    pub target: Option<String>,
    pub status: String, // "running" | "executed" | "pending" | "denied" | "error"
    pub duration_ms: Option<i64>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VigilanceSample {
    pub id: i64,
    pub timestamp: String,
    pub cpu_pct: f32,
    pub cpu_temp: Option<f32>,
    pub ram_pct: f32,
    pub ram_temp: Option<f32>,
    pub gpu_pct: Option<f32>,
    pub gpu_vram_pct: Option<f32>,
    pub gpu_temp: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VigilanceSpike {
    pub id: String,
    pub timestamp: String,
    pub component: String,
    pub metric: String,
    pub peak_value: f32,
    pub baseline_value: f32,
    pub severity: String,
    pub top_processes_json: String,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthorizedBrowserProfile {
    pub id: String,
    pub browser_kind: String, // "chrome" | "edge" | "brave" | "vivaldi" | "opera" | "firefox" | "managed"
    pub browser_name: String,
    pub profile_id: String,
    pub profile_name: String,
    pub profile_path: String,
    pub is_managed: bool,
    pub can_read: bool,
    pub can_interact: bool,
    pub can_extensions: bool,
    pub can_optimize: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserAccessRequestRecord {
    pub id: String,
    pub conversation_id: String,
    pub browser_kind: String,
    pub profile_id: String,
    pub profile_name: String,
    pub profile_path: String,
    pub requested_scopes: Vec<String>,
    pub reason: String,
    pub status: String, // "pending" | "approved" | "denied"
    pub created_at: String,
    pub resolved_at: Option<String>,
}

pub struct Database {
    conn: Mutex<Connection>,
    pub path: PathBuf,
}

impl Database {
    pub fn open(db_path: &Path) -> PomaResult<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;
             PRAGMA temp_store = MEMORY;
             PRAGMA cache_size = -4000;",
        )?;
        let db = Self {
            conn: Mutex::new(conn),
            path: db_path.to_path_buf(),
        };
        db.migrate()?;
        db.seed_defaults()?;
        Ok(db)
    }

    fn with_conn<T>(&self, f: impl FnOnce(&Connection) -> PomaResult<T>) -> PomaResult<T> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| PomaError::Database("Database mutex poisoned".into()))?;
        f(&guard)
    }

    fn migrate(&self) -> PomaResult<()> {
        self.with_conn(|conn| {
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS settings (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS providers (
                    id TEXT PRIMARY KEY,
                    kind TEXT NOT NULL,
                    name TEXT NOT NULL,
                    base_url TEXT NOT NULL,
                    is_enabled INTEGER NOT NULL DEFAULT 1,
                    is_default INTEGER NOT NULL DEFAULT 0,
                    updated_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS conversations (
                    id TEXT PRIMARY KEY,
                    title TEXT NOT NULL,
                    provider_id TEXT NOT NULL,
                    model_id TEXT NOT NULL,
                    system_prompt TEXT NOT NULL DEFAULT '',
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_conversations_updated ON conversations(updated_at DESC);

                CREATE TABLE IF NOT EXISTS messages (
                    id TEXT PRIMARY KEY,
                    conversation_id TEXT NOT NULL,
                    role TEXT NOT NULL,
                    kind TEXT NOT NULL DEFAULT 'response',
                    content TEXT NOT NULL,
                    model_id TEXT,
                    eval_count INTEGER,
                    duration_ms INTEGER,
                    created_at TEXT NOT NULL,
                    FOREIGN KEY(conversation_id) REFERENCES conversations(id) ON DELETE CASCADE
                );
                CREATE INDEX IF NOT EXISTS idx_messages_conv ON messages(conversation_id, created_at ASC);

                CREATE TABLE IF NOT EXISTS authorized_folders (
                    id TEXT PRIMARY KEY,
                    path TEXT NOT NULL UNIQUE,
                    label TEXT NOT NULL,
                    read_only INTEGER NOT NULL DEFAULT 0,
                    created_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS tool_permissions (
                    tool_name TEXT PRIMARY KEY,
                    mode TEXT NOT NULL DEFAULT 'ask',
                    updated_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS audit_log (
                    id TEXT PRIMARY KEY,
                    timestamp TEXT NOT NULL,
                    actor TEXT NOT NULL,
                    tool TEXT NOT NULL,
                    action TEXT NOT NULL,
                    target_path TEXT,
                    operation_hash TEXT NOT NULL,
                    risk_level TEXT NOT NULL,
                    status TEXT NOT NULL,
                    summary TEXT NOT NULL,
                    detail_json TEXT,
                    backup_id TEXT
                );
                CREATE INDEX IF NOT EXISTS idx_audit_timestamp ON audit_log(timestamp DESC);

                CREATE TABLE IF NOT EXISTS backups (
                    id TEXT PRIMARY KEY,
                    audit_id TEXT,
                    original_path TEXT NOT NULL,
                    backup_path TEXT NOT NULL,
                    sha256 TEXT NOT NULL,
                    size_bytes INTEGER NOT NULL,
                    created_at TEXT NOT NULL,
                    restored_at TEXT
                );
                CREATE INDEX IF NOT EXISTS idx_backups_created ON backups(created_at DESC);

                CREATE TABLE IF NOT EXISTS automation_definitions (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    description TEXT NOT NULL,
                    trigger_spec TEXT NOT NULL,
                    steps_json TEXT NOT NULL DEFAULT '[]',
                    enabled INTEGER NOT NULL DEFAULT 0,
                    status TEXT NOT NULL DEFAULT 'ready',
                    created_at TEXT NOT NULL,
                    last_run_at TEXT,
                    last_result TEXT
                );

                CREATE TABLE IF NOT EXISTS chat_projects (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    description TEXT NOT NULL DEFAULT '',
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_projects_updated ON chat_projects(updated_at DESC);

                CREATE TABLE IF NOT EXISTS folder_access_requests (
                    id TEXT PRIMARY KEY,
                    conversation_id TEXT NOT NULL,
                    reason TEXT NOT NULL,
                    requested_paths_json TEXT NOT NULL,
                    approved_paths_json TEXT NOT NULL DEFAULT '[]',
                    denied_paths_json TEXT NOT NULL DEFAULT '[]',
                    status TEXT NOT NULL DEFAULT 'pending',
                    created_at TEXT NOT NULL,
                    resolved_at TEXT
                );
                CREATE INDEX IF NOT EXISTS idx_folder_req_status ON folder_access_requests(status, created_at DESC);

                CREATE TABLE IF NOT EXISTS project_folders (
                    id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL,
                    name TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL,
                    FOREIGN KEY(project_id) REFERENCES chat_projects(id) ON DELETE CASCADE
                );
                CREATE INDEX IF NOT EXISTS idx_project_folders_project ON project_folders(project_id, updated_at DESC);

                CREATE TABLE IF NOT EXISTS chat_activity_events (
                    id TEXT PRIMARY KEY,
                    conversation_id TEXT NOT NULL,
                    message_id TEXT,
                    turn_id TEXT NOT NULL,
                    kind TEXT NOT NULL,
                    title TEXT NOT NULL,
                    detail TEXT NOT NULL DEFAULT '',
                    target TEXT,
                    status TEXT NOT NULL DEFAULT 'executed',
                    duration_ms INTEGER,
                    created_at TEXT NOT NULL,
                    FOREIGN KEY(conversation_id) REFERENCES conversations(id) ON DELETE CASCADE
                );
                CREATE INDEX IF NOT EXISTS idx_chat_activity_conv ON chat_activity_events(conversation_id, created_at DESC);
                CREATE INDEX IF NOT EXISTS idx_chat_activity_created ON chat_activity_events(created_at DESC);

                CREATE TABLE IF NOT EXISTS vigilance_samples (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    timestamp TEXT NOT NULL,
                    cpu_pct REAL NOT NULL,
                    cpu_temp REAL,
                    ram_pct REAL NOT NULL,
                    ram_temp REAL,
                    gpu_pct REAL,
                    gpu_vram_pct REAL,
                    gpu_temp REAL
                );
                CREATE INDEX IF NOT EXISTS idx_vigilance_samples_ts ON vigilance_samples(timestamp DESC);

                CREATE TABLE IF NOT EXISTS vigilance_spikes (
                    id TEXT PRIMARY KEY,
                    timestamp TEXT NOT NULL,
                    component TEXT NOT NULL,
                    metric TEXT NOT NULL,
                    peak_value REAL NOT NULL,
                    baseline_value REAL NOT NULL,
                    severity TEXT NOT NULL,
                    top_processes_json TEXT NOT NULL DEFAULT '[]',
                    summary TEXT NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_vigilance_spikes_ts ON vigilance_spikes(timestamp DESC);

                CREATE TABLE IF NOT EXISTS authorized_browser_profiles (
                    id TEXT PRIMARY KEY,
                    browser_kind TEXT NOT NULL,
                    browser_name TEXT NOT NULL,
                    profile_id TEXT NOT NULL,
                    profile_name TEXT NOT NULL,
                    profile_path TEXT NOT NULL UNIQUE,
                    is_managed INTEGER NOT NULL DEFAULT 0,
                    can_read INTEGER NOT NULL DEFAULT 1,
                    can_interact INTEGER NOT NULL DEFAULT 0,
                    can_extensions INTEGER NOT NULL DEFAULT 0,
                    can_optimize INTEGER NOT NULL DEFAULT 0,
                    created_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS browser_access_requests (
                    id TEXT PRIMARY KEY,
                    conversation_id TEXT NOT NULL,
                    browser_kind TEXT NOT NULL,
                    profile_id TEXT NOT NULL,
                    profile_name TEXT NOT NULL,
                    profile_path TEXT NOT NULL,
                    requested_scopes_json TEXT NOT NULL DEFAULT '[]',
                    reason TEXT NOT NULL,
                    status TEXT NOT NULL DEFAULT 'pending',
                    created_at TEXT NOT NULL,
                    resolved_at TEXT
                );
                CREATE INDEX IF NOT EXISTS idx_browser_req_status ON browser_access_requests(status, created_at DESC);

                CREATE TABLE IF NOT EXISTS ollama_catalog_cache (
                    cache_key TEXT PRIMARY KEY,
                    payload_json TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );",
            )?;

            // Idempotent column upgrades for existing databases
            let _ = conn.execute("ALTER TABLE conversations ADD COLUMN project_id TEXT", []);
            let _ = conn.execute("ALTER TABLE conversations ADD COLUMN folder_id TEXT", []);
            let _ = conn.execute("ALTER TABLE automation_definitions ADD COLUMN last_run_at TEXT", []);
            let _ = conn.execute("ALTER TABLE automation_definitions ADD COLUMN last_result TEXT", []);

            // Clean legacy Windows verbatim prefix `\\?\` from authorized_folders.path
            let prefixed_rows: Vec<(String, String)> = {
                let mut stmt = conn.prepare(
                    "SELECT id, path FROM authorized_folders WHERE path LIKE '\\\\?\\%'",
                )?;
                let rows = stmt.query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })?;
                rows.collect::<Result<Vec<_>, _>>()?
            };
            for (row_id, raw_path) in prefixed_rows {
                let clean = if let Some(rest) = raw_path.strip_prefix("\\\\?\\UNC\\") {
                    format!("\\\\{rest}")
                } else if let Some(rest) = raw_path.strip_prefix("\\\\?\\unc\\") {
                    format!("\\\\{rest}")
                } else if let Some(rest) = raw_path.strip_prefix("\\\\?\\") {
                    rest.to_string()
                } else {
                    raw_path
                };
                let existing_id: Option<String> = conn
                    .query_row(
                        "SELECT id FROM authorized_folders WHERE path = ?1 AND id != ?2",
                        params![clean, row_id],
                        |row| row.get(0),
                    )
                    .optional()?;
                if existing_id.is_some() {
                    let _ = conn.execute(
                        "DELETE FROM authorized_folders WHERE id = ?1",
                        params![row_id],
                    );
                } else {
                    let _ = conn.execute(
                        "UPDATE authorized_folders SET path = ?1 WHERE id = ?2",
                        params![clean, row_id],
                    );
                }
            }
            Ok(())
        })
    }

    fn seed_defaults(&self) -> PomaResult<()> {
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT OR IGNORE INTO providers (id, kind, name, base_url, is_enabled, is_default, updated_at)
                 VALUES ('ollama-local', 'ollama', 'Ollama Local', 'http://localhost:11434', 1, 1, ?1)",
                params![now],
            )?;

            let default_settings = [
                ("monitoring_interval_ms", "3000"),
                ("monitoring_pause_inactive", "true"),
                ("last_selected_provider", "ollama-local"),
                ("last_selected_model", ""),
                ("guardian_auth_ttl_secs", "120"),
                ("theme_accent", "emerald"),
                ("background_monitoring_enabled", "false"),
                ("background_interval_ms", "15000"),
                ("minimize_to_tray", "false"),
                ("close_all_processes_on_exit", "false"),
                ("alert_notifications_enabled", "true"),
                ("vigilance_sound_mode", "default"),
                ("vigilance_sound_path", ""),
                ("lhm_exe_path", ""),
                ("alert_cpu_usage_pct", "90"),
                ("alert_cpu_temp_c", "85"),
                ("alert_ram_usage_pct", "90"),
                ("alert_gpu_usage_pct", "95"),
                ("alert_gpu_vram_pct", "90"),
                ("alert_gpu_temp_c", "85"),
            ];
            for (k, v) in default_settings {
                conn.execute(
                    "INSERT OR IGNORE INTO settings (key, value) VALUES (?1, ?2)",
                    params![k, v],
                )?;
            }

            let default_tools = [
                ("files.read", "ask"),
                ("files.write", "ask"),
                ("files.delete", "ask"),
                ("files.move", "ask"),
                ("optimizer.apply", "ask"),
                ("system.process", "ask"),
                ("automations.run", "ask"),
                ("web.search", "ask"),
                ("web.fetch", "ask"),
                ("browser.navigate", "ask"),
                ("browser.interact", "ask"),
                ("browser.extensions", "ask"),
                ("browser.optimize", "ask"),
            ];
            for (tool, mode) in default_tools {
                conn.execute(
                    "INSERT OR IGNORE INTO tool_permissions (tool_name, mode, updated_at) VALUES (?1, ?2, ?3)",
                    params![tool, mode, now],
                )?;
            }

            // One-time v0.3.0 migration: default all tool permissions to "ask"
            let migrated: Option<String> = conn
                .query_row(
                    "SELECT value FROM settings WHERE key = 'v030_tool_perms_ask_migrated'",
                    [],
                    |row| row.get(0),
                )
                .optional()?;
            if migrated.is_none() {
                conn.execute(
                    "UPDATE tool_permissions SET mode = 'ask', updated_at = ?1",
                    params![now],
                )?;
                conn.execute(
                    "INSERT INTO settings (key, value) VALUES ('v030_tool_perms_ask_migrated', 'true')
                     ON CONFLICT(key) DO UPDATE SET value = 'true'",
                    [],
                )?;
            }
            Ok(())
        })
    }

    // --- Settings ---
    pub fn get_setting(&self, key: &str) -> PomaResult<Option<String>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .map_err(Into::into)
        })
    }

    pub fn set_setting(&self, key: &str, value: &str) -> PomaResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )?;
            Ok(())
        })
    }

    pub fn get_all_settings(&self) -> PomaResult<HashMap<String, String>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
            let rows = stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?;
            let mut map = HashMap::new();
            for row in rows {
                let (k, v) = row?;
                map.insert(k, v);
            }
            Ok(map)
        })
    }

    // --- Providers ---
    pub fn list_providers(&self) -> PomaResult<Vec<ProviderConfig>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, kind, name, base_url, is_enabled, is_default, updated_at
                 FROM providers ORDER BY is_default DESC, name ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(ProviderConfig {
                    id: row.get(0)?,
                    kind: row.get(1)?,
                    name: row.get(2)?,
                    base_url: row.get(3)?,
                    is_enabled: row.get::<_, i64>(4)? != 0,
                    is_default: row.get::<_, i64>(5)? != 0,
                    updated_at: row.get(6)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    pub fn get_provider(&self, id: &str) -> PomaResult<Option<ProviderConfig>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT id, kind, name, base_url, is_enabled, is_default, updated_at
                 FROM providers WHERE id = ?1",
                params![id],
                |row| {
                    Ok(ProviderConfig {
                        id: row.get(0)?,
                        kind: row.get(1)?,
                        name: row.get(2)?,
                        base_url: row.get(3)?,
                        is_enabled: row.get::<_, i64>(4)? != 0,
                        is_default: row.get::<_, i64>(5)? != 0,
                        updated_at: row.get(6)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
        })
    }

    pub fn update_provider_url(&self, id: &str, base_url: &str) -> PomaResult<ProviderConfig> {
        let now = Utc::now().to_rfc3339();
        let cleaned = base_url.trim().trim_end_matches('/').to_string();
        if !cleaned.starts_with("http://") && !cleaned.starts_with("https://") {
            return Err(PomaError::Validation(
                "La URL del proveedor debe comenzar con http:// o https://".into(),
            ));
        }
        self.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE providers SET base_url = ?1, updated_at = ?2 WHERE id = ?3",
                params![cleaned, now, id],
            )?;
            if changed == 0 {
                return Err(PomaError::NotFound(format!("Provider {id}")));
            }
            Ok(())
        })?;
        self.get_provider(id)?
            .ok_or_else(|| PomaError::NotFound(format!("Provider {id}")))
    }

    // --- Chat Projects (conversation folders) ---
    pub fn create_project(&self, name: &str, description: &str) -> PomaResult<ChatProject> {
        let clean = name.trim();
        if clean.is_empty() {
            return Err(PomaError::Validation("El nombre del proyecto no puede estar vacío.".into()));
        }
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO chat_projects (id, name, description, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, clean, description.trim(), now, now],
            )?;
            Ok(())
        })?;
        Ok(ChatProject {
            id,
            name: clean.to_string(),
            description: description.trim().to_string(),
            created_at: now.clone(),
            updated_at: now,
            conversation_count: 0,
        })
    }

    pub fn list_projects(&self) -> PomaResult<Vec<ChatProject>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT p.id, p.name, p.description, p.created_at, p.updated_at, COUNT(c.id) AS conv_count
                 FROM chat_projects p
                 LEFT JOIN conversations c ON c.project_id = p.id
                 GROUP BY p.id
                 ORDER BY p.updated_at DESC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(ChatProject {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    created_at: row.get(3)?,
                    updated_at: row.get(4)?,
                    conversation_count: row.get(5)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    pub fn rename_project(&self, id: &str, name: &str) -> PomaResult<()> {
        let clean = name.trim();
        if clean.is_empty() {
            return Err(PomaError::Validation("El nombre del proyecto no puede estar vacío.".into()));
        }
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE chat_projects SET name = ?1, updated_at = ?2 WHERE id = ?3",
                params![clean, now, id],
            )?;
            if changed == 0 {
                return Err(PomaError::NotFound(format!("Project {id}")));
            }
            Ok(())
        })
    }

    pub fn delete_project(&self, id: &str) -> PomaResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE conversations SET project_id = NULL, folder_id = NULL WHERE project_id = ?1",
                params![id],
            )?;
            conn.execute("DELETE FROM project_folders WHERE project_id = ?1", params![id])?;
            conn.execute("DELETE FROM chat_projects WHERE id = ?1", params![id])?;
            Ok(())
        })
    }

    // --- Project Folders (nested conversation folders inside projects) ---
    pub fn create_project_folder(&self, project_id: &str, name: &str) -> PomaResult<ProjectFolder> {
        let clean = name.trim();
        if clean.is_empty() {
            return Err(PomaError::Validation("El nombre de la carpeta no puede estar vacío.".into()));
        }
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO project_folders (id, project_id, name, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, project_id, clean, now, now],
            )?;
            Ok(())
        })?;
        Ok(ProjectFolder {
            id,
            project_id: project_id.to_string(),
            name: clean.to_string(),
            created_at: now.clone(),
            updated_at: now,
            conversation_count: 0,
        })
    }

    pub fn list_project_folders(&self) -> PomaResult<Vec<ProjectFolder>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT f.id, f.project_id, f.name, f.created_at, f.updated_at, COUNT(c.id) AS conv_count
                 FROM project_folders f
                 LEFT JOIN conversations c ON c.folder_id = f.id
                 GROUP BY f.id
                 ORDER BY f.updated_at DESC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(ProjectFolder {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    name: row.get(2)?,
                    created_at: row.get(3)?,
                    updated_at: row.get(4)?,
                    conversation_count: row.get(5)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    pub fn rename_project_folder(&self, id: &str, name: &str) -> PomaResult<()> {
        let clean = name.trim();
        if clean.is_empty() {
            return Err(PomaError::Validation("El nombre de la carpeta no puede estar vacío.".into()));
        }
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE project_folders SET name = ?1, updated_at = ?2 WHERE id = ?3",
                params![clean, now, id],
            )?;
            if changed == 0 {
                return Err(PomaError::NotFound(format!("ProjectFolder {id}")));
            }
            Ok(())
        })
    }

    pub fn delete_project_folder(&self, id: &str) -> PomaResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE conversations SET folder_id = NULL WHERE folder_id = ?1",
                params![id],
            )?;
            conn.execute("DELETE FROM project_folders WHERE id = ?1", params![id])?;
            Ok(())
        })
    }

    // --- Conversations ---
    pub fn create_conversation(
        &self,
        title: &str,
        provider_id: &str,
        model_id: &str,
        system_prompt: &str,
    ) -> PomaResult<ConversationRecord> {
        self.create_conversation_in_folder(title, provider_id, model_id, system_prompt, None, None)
    }

    pub fn create_conversation_in_project(
        &self,
        title: &str,
        provider_id: &str,
        model_id: &str,
        system_prompt: &str,
        project_id: Option<&str>,
    ) -> PomaResult<ConversationRecord> {
        self.create_conversation_in_folder(title, provider_id, model_id, system_prompt, project_id, None)
    }

    pub fn create_conversation_in_folder(
        &self,
        title: &str,
        provider_id: &str,
        model_id: &str,
        system_prompt: &str,
        project_id: Option<&str>,
        folder_id: Option<&str>,
    ) -> PomaResult<ConversationRecord> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let clean_title = if title.trim().is_empty() {
            "Nueva conversación"
        } else {
            title.trim()
        };
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO conversations (id, title, provider_id, model_id, system_prompt, project_id, folder_id, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![id, clean_title, provider_id, model_id, system_prompt, project_id, folder_id, now, now],
            )?;
            Ok(())
        })?;
        Ok(ConversationRecord {
            id,
            title: clean_title.to_string(),
            provider_id: provider_id.to_string(),
            model_id: model_id.to_string(),
            system_prompt: system_prompt.to_string(),
            project_id: project_id.map(str::to_string),
            folder_id: folder_id.map(str::to_string),
            created_at: now.clone(),
            updated_at: now,
            message_count: 0,
        })
    }

    pub fn list_conversations(&self) -> PomaResult<Vec<ConversationRecord>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT c.id, c.title, c.provider_id, c.model_id, c.system_prompt, c.project_id,
                        c.folder_id, c.created_at, c.updated_at, COUNT(m.id) AS msg_count
                 FROM conversations c
                 LEFT JOIN messages m ON m.conversation_id = c.id
                 GROUP BY c.id
                 ORDER BY c.updated_at DESC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(ConversationRecord {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    provider_id: row.get(2)?,
                    model_id: row.get(3)?,
                    system_prompt: row.get(4)?,
                    project_id: row.get(5)?,
                    folder_id: row.get(6)?,
                    created_at: row.get(7)?,
                    updated_at: row.get(8)?,
                    message_count: row.get(9)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    pub fn get_conversation(&self, conversation_id: &str) -> PomaResult<Option<ConversationRecord>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT c.id, c.title, c.provider_id, c.model_id, c.system_prompt, c.project_id,
                        c.folder_id, c.created_at, c.updated_at, COUNT(m.id) AS msg_count
                 FROM conversations c
                 LEFT JOIN messages m ON m.conversation_id = c.id
                 WHERE c.id = ?1
                 GROUP BY c.id",
                params![conversation_id],
                |row| {
                    Ok(ConversationRecord {
                        id: row.get(0)?,
                        title: row.get(1)?,
                        provider_id: row.get(2)?,
                        model_id: row.get(3)?,
                        system_prompt: row.get(4)?,
                        project_id: row.get(5)?,
                        folder_id: row.get(6)?,
                        created_at: row.get(7)?,
                        updated_at: row.get(8)?,
                        message_count: row.get(9)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
        })
    }

    pub fn set_conversation_project(
        &self,
        conversation_id: &str,
        project_id: Option<&str>,
    ) -> PomaResult<()> {
        self.set_conversation_folder(conversation_id, project_id, None)
    }

    pub fn set_conversation_folder(
        &self,
        conversation_id: &str,
        project_id: Option<&str>,
        folder_id: Option<&str>,
    ) -> PomaResult<()> {
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE conversations SET project_id = ?1, folder_id = ?2, updated_at = ?3 WHERE id = ?4",
                params![project_id, folder_id, now, conversation_id],
            )?;
            Ok(())
        })
    }

    pub fn update_conversation_model(
        &self,
        conversation_id: &str,
        provider_id: &str,
        model_id: &str,
    ) -> PomaResult<()> {
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE conversations SET provider_id = ?1, model_id = ?2, updated_at = ?3 WHERE id = ?4",
                params![provider_id, model_id, now, conversation_id],
            )?;
            Ok(())
        })
    }

    pub fn update_conversation_title(&self, conversation_id: &str, title: &str) -> PomaResult<()> {
        let clean = title.trim();
        if clean.is_empty() {
            return Err(PomaError::Validation("El nombre del chat no puede estar vacío.".into()));
        }
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE conversations SET title = ?1, updated_at = ?2 WHERE id = ?3",
                params![clean, now, conversation_id],
            )?;
            Ok(())
        })
    }

    pub fn delete_conversation(&self, conversation_id: &str) -> PomaResult<()> {
        self.with_conn(|conn| {
            conn.execute("DELETE FROM conversations WHERE id = ?1", params![conversation_id])?;
            Ok(())
        })
    }

    // --- Messages ---
    pub fn add_message(
        &self,
        conversation_id: &str,
        role: &str,
        kind: &str,
        content: &str,
        model_id: Option<&str>,
        eval_count: Option<i64>,
        duration_ms: Option<i64>,
    ) -> PomaResult<MessageRecord> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO messages (id, conversation_id, role, kind, content, model_id, eval_count, duration_ms, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![id, conversation_id, role, kind, content, model_id, eval_count, duration_ms, now],
            )?;
            conn.execute(
                "UPDATE conversations SET updated_at = ?1 WHERE id = ?2",
                params![now, conversation_id],
            )?;
            Ok(())
        })?;
        Ok(MessageRecord {
            id,
            conversation_id: conversation_id.to_string(),
            role: role.to_string(),
            kind: kind.to_string(),
            content: content.to_string(),
            model_id: model_id.map(str::to_string),
            eval_count,
            duration_ms,
            created_at: now,
        })
    }

    pub fn get_messages(&self, conversation_id: &str) -> PomaResult<Vec<MessageRecord>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, conversation_id, role, kind, content, model_id, eval_count, duration_ms, created_at
                 FROM messages WHERE conversation_id = ?1 ORDER BY created_at ASC, rowid ASC",
            )?;
            let rows = stmt.query_map(params![conversation_id], |row| {
                Ok(MessageRecord {
                    id: row.get(0)?,
                    conversation_id: row.get(1)?,
                    role: row.get(2)?,
                    kind: row.get(3)?,
                    content: row.get(4)?,
                    model_id: row.get(5)?,
                    eval_count: row.get(6)?,
                    duration_ms: row.get(7)?,
                    created_at: row.get(8)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    pub fn delete_last_assistant_message(&self, conversation_id: &str) -> PomaResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "DELETE FROM messages WHERE id = (
                    SELECT id FROM messages
                    WHERE conversation_id = ?1 AND role = 'assistant'
                    ORDER BY created_at DESC, rowid DESC LIMIT 1
                 )",
                params![conversation_id],
            )?;
            Ok(())
        })
    }

    // --- Authorized Folders ---
    pub fn list_authorized_folders(&self) -> PomaResult<Vec<AuthorizedFolder>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, path, label, read_only, created_at FROM authorized_folders ORDER BY created_at ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(AuthorizedFolder {
                    id: row.get(0)?,
                    path: row.get(1)?,
                    label: row.get(2)?,
                    read_only: row.get::<_, i64>(3)? != 0,
                    created_at: row.get(4)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    pub fn add_authorized_folder(
        &self,
        canonical_path: &str,
        label: &str,
        read_only: bool,
    ) -> PomaResult<AuthorizedFolder> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let lbl = if label.trim().is_empty() {
            Path::new(canonical_path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("Carpeta")
                .to_string()
        } else {
            label.trim().to_string()
        };
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO authorized_folders (id, path, label, read_only, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(path) DO UPDATE SET
                    read_only = excluded.read_only,
                    label = CASE WHEN excluded.label != '' THEN excluded.label ELSE authorized_folders.label END",
                params![id, canonical_path, lbl, if read_only { 1 } else { 0 }, now],
            )?;
            let row = conn.query_row(
                "SELECT id, path, label, read_only, created_at FROM authorized_folders WHERE path = ?1",
                params![canonical_path],
                |row| {
                    Ok(AuthorizedFolder {
                        id: row.get(0)?,
                        path: row.get(1)?,
                        label: row.get(2)?,
                        read_only: row.get::<_, i64>(3)? != 0,
                        created_at: row.get(4)?,
                    })
                },
            )?;
            Ok(row)
        })
    }

    pub fn remove_authorized_folder(&self, id: &str) -> PomaResult<()> {
        self.with_conn(|conn| {
            conn.execute("DELETE FROM authorized_folders WHERE id = ?1", params![id])?;
            Ok(())
        })
    }

    // --- Tool Permissions ---
    pub fn list_tool_permissions(&self) -> PomaResult<Vec<ToolPermission>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT tool_name, mode, updated_at FROM tool_permissions ORDER BY tool_name ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(ToolPermission {
                    tool_name: row.get(0)?,
                    mode: row.get(1)?,
                    updated_at: row.get(2)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    pub fn set_tool_permission(&self, tool_name: &str, mode: &str) -> PomaResult<()> {
        if mode != "ask" && mode != "allow" && mode != "deny" {
            return Err(PomaError::Validation(
                "El modo de permiso solo admite 'ask', 'allow' o 'deny'".into(),
            ));
        }
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO tool_permissions (tool_name, mode, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(tool_name) DO UPDATE SET mode = excluded.mode, updated_at = excluded.updated_at",
                params![tool_name, mode, now],
            )?;
            Ok(())
        })
    }

    pub fn get_tool_permission(&self, tool_name: &str) -> PomaResult<String> {
        self.with_conn(|conn| {
            let mode = conn
                .query_row(
                    "SELECT mode FROM tool_permissions WHERE tool_name = ?1",
                    params![tool_name],
                    |row| row.get::<_, String>(0),
                )
                .optional()?;
            Ok(mode.unwrap_or_else(|| "ask".to_string()))
        })
    }

    // --- Audit Log ---
    #[allow(clippy::too_many_arguments)]
    pub fn insert_audit(
        &self,
        actor: &str,
        tool: &str,
        action: &str,
        target_path: Option<&str>,
        operation_hash: &str,
        risk_level: &str,
        status: &str,
        summary: &str,
        detail_json: Option<&str>,
        backup_id: Option<&str>,
    ) -> PomaResult<AuditLogEntry> {
        let id = Uuid::new_v4().to_string();
        let timestamp = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO audit_log
                 (id, timestamp, actor, tool, action, target_path, operation_hash, risk_level, status, summary, detail_json, backup_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    id, timestamp, actor, tool, action, target_path,
                    operation_hash, risk_level, status, summary, detail_json, backup_id
                ],
            )?;
            Ok(())
        })?;
        Ok(AuditLogEntry {
            id,
            timestamp,
            actor: actor.to_string(),
            tool: tool.to_string(),
            action: action.to_string(),
            target_path: target_path.map(str::to_string),
            operation_hash: operation_hash.to_string(),
            risk_level: risk_level.to_string(),
            status: status.to_string(),
            summary: summary.to_string(),
            detail_json: detail_json.map(str::to_string),
            backup_id: backup_id.map(str::to_string),
        })
    }

    pub fn list_audit_logs(&self, limit: i64) -> PomaResult<Vec<AuditLogEntry>> {
        let clamped = limit.clamp(1, 500);
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, timestamp, actor, tool, action, target_path, operation_hash,
                        risk_level, status, summary, detail_json, backup_id
                 FROM audit_log ORDER BY timestamp DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![clamped], |row| {
                Ok(AuditLogEntry {
                    id: row.get(0)?,
                    timestamp: row.get(1)?,
                    actor: row.get(2)?,
                    tool: row.get(3)?,
                    action: row.get(4)?,
                    target_path: row.get(5)?,
                    operation_hash: row.get(6)?,
                    risk_level: row.get(7)?,
                    status: row.get(8)?,
                    summary: row.get(9)?,
                    detail_json: row.get(10)?,
                    backup_id: row.get(11)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    pub fn list_telemetry_logs(&self, limit: i64) -> PomaResult<Vec<AuditLogEntry>> {
        let clamped = limit.clamp(1, 300);
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, timestamp, actor, tool, action, target_path, operation_hash,
                        risk_level, status, summary, detail_json, backup_id
                 FROM audit_log
                 WHERE tool = 'chat.telemetry'
                 ORDER BY timestamp DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![clamped], |row| {
                Ok(AuditLogEntry {
                    id: row.get(0)?,
                    timestamp: row.get(1)?,
                    actor: row.get(2)?,
                    tool: row.get(3)?,
                    action: row.get(4)?,
                    target_path: row.get(5)?,
                    operation_hash: row.get(6)?,
                    risk_level: row.get(7)?,
                    status: row.get(8)?,
                    summary: row.get(9)?,
                    detail_json: row.get(10)?,
                    backup_id: row.get(11)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    // --- Backups ---
    pub fn insert_backup(
        &self,
        audit_id: Option<&str>,
        original_path: &str,
        backup_path: &str,
        sha256: &str,
        size_bytes: i64,
    ) -> PomaResult<BackupRecord> {
        let id = Uuid::new_v4().to_string();
        let created_at = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO backups (id, audit_id, original_path, backup_path, sha256, size_bytes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![id, audit_id, original_path, backup_path, sha256, size_bytes, created_at],
            )?;
            Ok(())
        })?;
        Ok(BackupRecord {
            id,
            audit_id: audit_id.map(str::to_string),
            original_path: original_path.to_string(),
            backup_path: backup_path.to_string(),
            sha256: sha256.to_string(),
            size_bytes,
            created_at,
            restored_at: None,
        })
    }

    pub fn list_backups(&self, limit: i64) -> PomaResult<Vec<BackupRecord>> {
        let clamped = limit.clamp(1, 200);
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, audit_id, original_path, backup_path, sha256, size_bytes, created_at, restored_at
                 FROM backups ORDER BY created_at DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![clamped], |row| {
                Ok(BackupRecord {
                    id: row.get(0)?,
                    audit_id: row.get(1)?,
                    original_path: row.get(2)?,
                    backup_path: row.get(3)?,
                    sha256: row.get(4)?,
                    size_bytes: row.get(5)?,
                    created_at: row.get(6)?,
                    restored_at: row.get(7)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    pub fn get_backup(&self, id: &str) -> PomaResult<Option<BackupRecord>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT id, audit_id, original_path, backup_path, sha256, size_bytes, created_at, restored_at
                 FROM backups WHERE id = ?1",
                params![id],
                |row| {
                    Ok(BackupRecord {
                        id: row.get(0)?,
                        audit_id: row.get(1)?,
                        original_path: row.get(2)?,
                        backup_path: row.get(3)?,
                        sha256: row.get(4)?,
                        size_bytes: row.get(5)?,
                        created_at: row.get(6)?,
                        restored_at: row.get(7)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
        })
    }

    pub fn mark_backup_restored(&self, id: &str) -> PomaResult<()> {
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE backups SET restored_at = ?1 WHERE id = ?2",
                params![now, id],
            )?;
            Ok(())
        })
    }

    // --- Folder Access Requests (AI -> Poma Guardian) ---
    pub fn create_folder_access_request(
        &self,
        conversation_id: &str,
        reason: &str,
        requested_paths: &[String],
    ) -> PomaResult<FolderAccessRequestRecord> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let req_json = serde_json::to_string(requested_paths)?;
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO folder_access_requests
                 (id, conversation_id, reason, requested_paths_json, approved_paths_json, denied_paths_json, status, created_at)
                 VALUES (?1, ?2, ?3, ?4, '[]', '[]', 'pending', ?5)",
                params![id, conversation_id, reason.trim(), req_json, now],
            )?;
            Ok(())
        })?;
        Ok(FolderAccessRequestRecord {
            id,
            conversation_id: conversation_id.to_string(),
            reason: reason.trim().to_string(),
            requested_paths: requested_paths.to_vec(),
            approved_paths: vec![],
            denied_paths: vec![],
            status: "pending".to_string(),
            created_at: now,
            resolved_at: None,
        })
    }

    pub fn list_folder_access_requests(&self, only_pending: bool) -> PomaResult<Vec<FolderAccessRequestRecord>> {
        self.with_conn(|conn| {
            let sql = if only_pending {
                "SELECT id, conversation_id, reason, requested_paths_json, approved_paths_json, denied_paths_json, status, created_at, resolved_at
                 FROM folder_access_requests WHERE status = 'pending' ORDER BY created_at DESC"
            } else {
                "SELECT id, conversation_id, reason, requested_paths_json, approved_paths_json, denied_paths_json, status, created_at, resolved_at
                 FROM folder_access_requests ORDER BY created_at DESC LIMIT 50"
            };
            let mut stmt = conn.prepare(sql)?;
            let rows = stmt.query_map([], |row| {
                let req_s: String = row.get(3)?;
                let app_s: String = row.get(4)?;
                let den_s: String = row.get(5)?;
                Ok(FolderAccessRequestRecord {
                    id: row.get(0)?,
                    conversation_id: row.get(1)?,
                    reason: row.get(2)?,
                    requested_paths: serde_json::from_str(&req_s).unwrap_or_default(),
                    approved_paths: serde_json::from_str(&app_s).unwrap_or_default(),
                    denied_paths: serde_json::from_str(&den_s).unwrap_or_default(),
                    status: row.get(6)?,
                    created_at: row.get(7)?,
                    resolved_at: row.get(8)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    pub fn get_folder_access_request(&self, id: &str) -> PomaResult<Option<FolderAccessRequestRecord>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT id, conversation_id, reason, requested_paths_json, approved_paths_json, denied_paths_json, status, created_at, resolved_at
                 FROM folder_access_requests WHERE id = ?1",
                params![id],
                |row| {
                    let req_s: String = row.get(3)?;
                    let app_s: String = row.get(4)?;
                    let den_s: String = row.get(5)?;
                    Ok(FolderAccessRequestRecord {
                        id: row.get(0)?,
                        conversation_id: row.get(1)?,
                        reason: row.get(2)?,
                        requested_paths: serde_json::from_str(&req_s).unwrap_or_default(),
                        approved_paths: serde_json::from_str(&app_s).unwrap_or_default(),
                        denied_paths: serde_json::from_str(&den_s).unwrap_or_default(),
                        status: row.get(6)?,
                        created_at: row.get(7)?,
                        resolved_at: row.get(8)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
        })
    }

    pub fn resolve_folder_access_request(
        &self,
        id: &str,
        approved_paths: &[String],
        denied_paths: &[String],
    ) -> PomaResult<FolderAccessRequestRecord> {
        let now = Utc::now().to_rfc3339();
        let app_json = serde_json::to_string(approved_paths)?;
        let den_json = serde_json::to_string(denied_paths)?;
        self.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE folder_access_requests
                 SET approved_paths_json = ?1, denied_paths_json = ?2, status = 'resolved', resolved_at = ?3
                 WHERE id = ?4",
                params![app_json, den_json, now, id],
            )?;
            if changed == 0 {
                return Err(PomaError::NotFound(format!("FolderAccessRequest {id}")));
            }
            Ok(())
        })?;
        self.get_folder_access_request(id)?
            .ok_or_else(|| PomaError::NotFound(format!("FolderAccessRequest {id}")))
    }

    // --- Automations (v0.2.0 full engine) ---
    pub fn list_automations(&self) -> PomaResult<Vec<AutomationDefinition>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, name, description, trigger_spec, steps_json, enabled, status, created_at, last_run_at, last_result
                 FROM automation_definitions ORDER BY created_at DESC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(AutomationDefinition {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    trigger_spec: row.get(3)?,
                    steps_json: row.get(4)?,
                    enabled: row.get::<_, i64>(5)? != 0,
                    status: row.get(6)?,
                    created_at: row.get(7)?,
                    last_run_at: row.get(8)?,
                    last_result: row.get(9)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    pub fn get_automation(&self, id: &str) -> PomaResult<Option<AutomationDefinition>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT id, name, description, trigger_spec, steps_json, enabled, status, created_at, last_run_at, last_result
                 FROM automation_definitions WHERE id = ?1",
                params![id],
                |row| {
                    Ok(AutomationDefinition {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        description: row.get(2)?,
                        trigger_spec: row.get(3)?,
                        steps_json: row.get(4)?,
                        enabled: row.get::<_, i64>(5)? != 0,
                        status: row.get(6)?,
                        created_at: row.get(7)?,
                        last_run_at: row.get(8)?,
                        last_result: row.get(9)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
        })
    }

    pub fn create_automation(
        &self,
        name: &str,
        description: &str,
        trigger_spec: &str,
        steps_json: &str,
        enabled: bool,
    ) -> PomaResult<AutomationDefinition> {
        let clean = name.trim();
        if clean.is_empty() {
            return Err(PomaError::Validation("El nombre de la automatización no puede estar vacío.".into()));
        }
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let status = if enabled { "active" } else { "paused" };
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO automation_definitions (id, name, description, trigger_spec, steps_json, enabled, status, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![id, clean, description.trim(), trigger_spec.trim(), steps_json, if enabled { 1 } else { 0 }, status, now],
            )?;
            Ok(())
        })?;
        Ok(AutomationDefinition {
            id,
            name: clean.to_string(),
            description: description.trim().to_string(),
            trigger_spec: trigger_spec.trim().to_string(),
            steps_json: steps_json.to_string(),
            enabled,
            status: status.to_string(),
            created_at: now,
            last_run_at: None,
            last_result: None,
        })
    }

    pub fn set_automation_enabled(&self, id: &str, enabled: bool) -> PomaResult<AutomationDefinition> {
        let status = if enabled { "active" } else { "paused" };
        self.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE automation_definitions SET enabled = ?1, status = ?2 WHERE id = ?3",
                params![if enabled { 1 } else { 0 }, status, id],
            )?;
            if changed == 0 {
                return Err(PomaError::NotFound(format!("Automation {id}")));
            }
            Ok(())
        })?;
        self.get_automation(id)?
            .ok_or_else(|| PomaError::NotFound(format!("Automation {id}")))
    }

    pub fn record_automation_run(&self, id: &str, status: &str, result_summary: &str) -> PomaResult<()> {
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE automation_definitions SET last_run_at = ?1, last_result = ?2, status = ?3 WHERE id = ?4",
                params![now, result_summary, status, id],
            )?;
            Ok(())
        })
    }

    pub fn delete_automation(&self, id: &str) -> PomaResult<()> {
        self.with_conn(|conn| {
            conn.execute("DELETE FROM automation_definitions WHERE id = ?1", params![id])?;
            Ok(())
        })
    }

    // --- Chat Activity Events (v0.5.0) ---
    #[allow(clippy::too_many_arguments)]
    pub fn insert_chat_activity(
        &self,
        conversation_id: &str,
        message_id: Option<&str>,
        turn_id: &str,
        kind: &str,
        title: &str,
        detail: &str,
        target: Option<&str>,
        status: &str,
        duration_ms: Option<i64>,
    ) -> PomaResult<ChatActivityEvent> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO chat_activity_events
                 (id, conversation_id, message_id, turn_id, kind, title, detail, target, status, duration_ms, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![id, conversation_id, message_id, turn_id, kind, title, detail, target, status, duration_ms, now],
            )?;
            Ok(())
        })?;
        Ok(ChatActivityEvent {
            id,
            conversation_id: conversation_id.to_string(),
            message_id: message_id.map(str::to_string),
            turn_id: turn_id.to_string(),
            kind: kind.to_string(),
            title: title.to_string(),
            detail: detail.to_string(),
            target: target.map(str::to_string),
            status: status.to_string(),
            duration_ms,
            created_at: now,
        })
    }

    pub fn list_chat_activity(&self, conversation_id: &str, limit: i64) -> PomaResult<Vec<ChatActivityEvent>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, conversation_id, message_id, turn_id, kind, title, detail, target, status, duration_ms, created_at
                 FROM chat_activity_events
                 WHERE conversation_id = ?1
                 ORDER BY created_at DESC
                 LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![conversation_id, limit.clamp(1, 500)], |row| {
                Ok(ChatActivityEvent {
                    id: row.get(0)?,
                    conversation_id: row.get(1)?,
                    message_id: row.get(2)?,
                    turn_id: row.get(3)?,
                    kind: row.get(4)?,
                    title: row.get(5)?,
                    detail: row.get(6)?,
                    target: row.get(7)?,
                    status: row.get(8)?,
                    duration_ms: row.get(9)?,
                    created_at: row.get(10)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    pub fn list_recent_chat_activity(&self, limit: i64) -> PomaResult<Vec<ChatActivityEvent>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, conversation_id, message_id, turn_id, kind, title, detail, target, status, duration_ms, created_at
                 FROM chat_activity_events
                 ORDER BY created_at DESC
                 LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![limit.clamp(1, 500)], |row| {
                Ok(ChatActivityEvent {
                    id: row.get(0)?,
                    conversation_id: row.get(1)?,
                    message_id: row.get(2)?,
                    turn_id: row.get(3)?,
                    kind: row.get(4)?,
                    title: row.get(5)?,
                    detail: row.get(6)?,
                    target: row.get(7)?,
                    status: row.get(8)?,
                    duration_ms: row.get(9)?,
                    created_at: row.get(10)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    // --- Poma Vigilance Samples & Spikes (v0.5.0) ---
    #[allow(clippy::too_many_arguments)]
    pub fn insert_vigilance_sample(
        &self,
        timestamp: &str,
        cpu_pct: f32,
        cpu_temp: Option<f32>,
        ram_pct: f32,
        ram_temp: Option<f32>,
        gpu_pct: Option<f32>,
        gpu_vram_pct: Option<f32>,
        gpu_temp: Option<f32>,
    ) -> PomaResult<()> {
        let cutoff = (Utc::now() - chrono::Duration::days(7)).to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO vigilance_samples
                 (timestamp, cpu_pct, cpu_temp, ram_pct, ram_temp, gpu_pct, gpu_vram_pct, gpu_temp)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![timestamp, cpu_pct, cpu_temp, ram_pct, ram_temp, gpu_pct, gpu_vram_pct, gpu_temp],
            )?;
            // Retention: 7 days or max 5000 samples
            conn.execute("DELETE FROM vigilance_samples WHERE timestamp < ?1", params![cutoff])?;
            conn.execute(
                "DELETE FROM vigilance_samples WHERE id NOT IN (
                    SELECT id FROM vigilance_samples ORDER BY id DESC LIMIT 5000
                )",
                [],
            )?;
            Ok(())
        })
    }

    pub fn list_vigilance_samples(&self, limit: i64) -> PomaResult<Vec<VigilanceSample>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, timestamp, cpu_pct, cpu_temp, ram_pct, ram_temp, gpu_pct, gpu_vram_pct, gpu_temp
                 FROM vigilance_samples
                 ORDER BY id DESC
                 LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![limit.clamp(1, 5000)], |row| {
                Ok(VigilanceSample {
                    id: row.get(0)?,
                    timestamp: row.get(1)?,
                    cpu_pct: row.get(2)?,
                    cpu_temp: row.get(3)?,
                    ram_pct: row.get(4)?,
                    ram_temp: row.get(5)?,
                    gpu_pct: row.get(6)?,
                    gpu_vram_pct: row.get(7)?,
                    gpu_temp: row.get(8)?,
                })
            })?;
            let mut items: Vec<VigilanceSample> = rows.collect::<Result<Vec<_>, _>>()?;
            items.reverse();
            Ok(items)
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_vigilance_spike(
        &self,
        timestamp: &str,
        component: &str,
        metric: &str,
        peak_value: f32,
        baseline_value: f32,
        severity: &str,
        top_processes_json: &str,
        summary: &str,
    ) -> PomaResult<VigilanceSpike> {
        let id = Uuid::new_v4().to_string();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO vigilance_spikes
                 (id, timestamp, component, metric, peak_value, baseline_value, severity, top_processes_json, summary)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![id, timestamp, component, metric, peak_value, baseline_value, severity, top_processes_json, summary],
            )?;
            conn.execute(
                "DELETE FROM vigilance_spikes WHERE id NOT IN (
                    SELECT id FROM vigilance_spikes ORDER BY timestamp DESC LIMIT 500
                )",
                [],
            )?;
            Ok(())
        })?;
        Ok(VigilanceSpike {
            id,
            timestamp: timestamp.to_string(),
            component: component.to_string(),
            metric: metric.to_string(),
            peak_value,
            baseline_value,
            severity: severity.to_string(),
            top_processes_json: top_processes_json.to_string(),
            summary: summary.to_string(),
        })
    }

    pub fn list_vigilance_spikes(&self, limit: i64) -> PomaResult<Vec<VigilanceSpike>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, timestamp, component, metric, peak_value, baseline_value, severity, top_processes_json, summary
                 FROM vigilance_spikes
                 ORDER BY timestamp DESC
                 LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![limit.clamp(1, 500)], |row| {
                Ok(VigilanceSpike {
                    id: row.get(0)?,
                    timestamp: row.get(1)?,
                    component: row.get(2)?,
                    metric: row.get(3)?,
                    peak_value: row.get(4)?,
                    baseline_value: row.get(5)?,
                    severity: row.get(6)?,
                    top_processes_json: row.get(7)?,
                    summary: row.get(8)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    pub fn clear_vigilance_history(&self) -> PomaResult<()> {
        self.with_conn(|conn| {
            conn.execute_batch("DELETE FROM vigilance_samples; DELETE FROM vigilance_spikes;")?;
            Ok(())
        })
    }

    // --- Authorized Browser Profiles & Access Requests (v0.5.0) ---
    #[allow(clippy::too_many_arguments)]
    pub fn upsert_authorized_browser_profile(
        &self,
        browser_kind: &str,
        browser_name: &str,
        profile_id: &str,
        profile_name: &str,
        profile_path: &str,
        is_managed: bool,
        can_read: bool,
        can_interact: bool,
        can_extensions: bool,
        can_optimize: bool,
    ) -> PomaResult<AuthorizedBrowserProfile> {
        let now = Utc::now().to_rfc3339();
        let existing_id: Option<String> = self.with_conn(|conn| {
            conn.query_row(
                "SELECT id FROM authorized_browser_profiles WHERE profile_path = ?1",
                params![profile_path],
                |row| row.get(0),
            )
            .optional()
            .map_err(Into::into)
        })?;
        let id = existing_id.unwrap_or_else(|| Uuid::new_v4().to_string());
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO authorized_browser_profiles
                 (id, browser_kind, browser_name, profile_id, profile_name, profile_path, is_managed, can_read, can_interact, can_extensions, can_optimize, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT(profile_path) DO UPDATE SET
                   browser_kind = excluded.browser_kind,
                   browser_name = excluded.browser_name,
                   profile_id = excluded.profile_id,
                   profile_name = excluded.profile_name,
                   is_managed = excluded.is_managed,
                   can_read = excluded.can_read,
                   can_interact = excluded.can_interact,
                   can_extensions = excluded.can_extensions,
                   can_optimize = excluded.can_optimize",
                params![
                    id,
                    browser_kind,
                    browser_name,
                    profile_id,
                    profile_name,
                    profile_path,
                    if is_managed { 1 } else { 0 },
                    if can_read { 1 } else { 0 },
                    if can_interact { 1 } else { 0 },
                    if can_extensions { 1 } else { 0 },
                    if can_optimize { 1 } else { 0 },
                    now
                ],
            )?;
            Ok(())
        })?;
        Ok(AuthorizedBrowserProfile {
            id,
            browser_kind: browser_kind.to_string(),
            browser_name: browser_name.to_string(),
            profile_id: profile_id.to_string(),
            profile_name: profile_name.to_string(),
            profile_path: profile_path.to_string(),
            is_managed,
            can_read,
            can_interact,
            can_extensions,
            can_optimize,
            created_at: now,
        })
    }

    pub fn list_authorized_browser_profiles(&self) -> PomaResult<Vec<AuthorizedBrowserProfile>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, browser_kind, browser_name, profile_id, profile_name, profile_path, is_managed, can_read, can_interact, can_extensions, can_optimize, created_at
                 FROM authorized_browser_profiles ORDER BY is_managed DESC, browser_name ASC, profile_name ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(AuthorizedBrowserProfile {
                    id: row.get(0)?,
                    browser_kind: row.get(1)?,
                    browser_name: row.get(2)?,
                    profile_id: row.get(3)?,
                    profile_name: row.get(4)?,
                    profile_path: row.get(5)?,
                    is_managed: row.get::<_, i64>(6)? != 0,
                    can_read: row.get::<_, i64>(7)? != 0,
                    can_interact: row.get::<_, i64>(8)? != 0,
                    can_extensions: row.get::<_, i64>(9)? != 0,
                    can_optimize: row.get::<_, i64>(10)? != 0,
                    created_at: row.get(11)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    pub fn remove_authorized_browser_profile(&self, id: &str) -> PomaResult<()> {
        self.with_conn(|conn| {
            conn.execute("DELETE FROM authorized_browser_profiles WHERE id = ?1", params![id])?;
            Ok(())
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_browser_access_request(
        &self,
        conversation_id: &str,
        browser_kind: &str,
        profile_id: &str,
        profile_name: &str,
        profile_path: &str,
        requested_scopes: &[String],
        reason: &str,
    ) -> PomaResult<BrowserAccessRequestRecord> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let scopes_json = serde_json::to_string(requested_scopes)?;
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO browser_access_requests
                 (id, conversation_id, browser_kind, profile_id, profile_name, profile_path, requested_scopes_json, reason, status, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'pending', ?9)",
                params![id, conversation_id, browser_kind, profile_id, profile_name, profile_path, scopes_json, reason, now],
            )?;
            Ok(())
        })?;
        Ok(BrowserAccessRequestRecord {
            id,
            conversation_id: conversation_id.to_string(),
            browser_kind: browser_kind.to_string(),
            profile_id: profile_id.to_string(),
            profile_name: profile_name.to_string(),
            profile_path: profile_path.to_string(),
            requested_scopes: requested_scopes.to_vec(),
            reason: reason.to_string(),
            status: "pending".to_string(),
            created_at: now,
            resolved_at: None,
        })
    }

    pub fn list_browser_access_requests(&self, only_pending: bool) -> PomaResult<Vec<BrowserAccessRequestRecord>> {
        self.with_conn(|conn| {
            let sql = if only_pending {
                "SELECT id, conversation_id, browser_kind, profile_id, profile_name, profile_path, requested_scopes_json, reason, status, created_at, resolved_at
                 FROM browser_access_requests WHERE status = 'pending' ORDER BY created_at DESC"
            } else {
                "SELECT id, conversation_id, browser_kind, profile_id, profile_name, profile_path, requested_scopes_json, reason, status, created_at, resolved_at
                 FROM browser_access_requests ORDER BY created_at DESC LIMIT 50"
            };
            let mut stmt = conn.prepare(sql)?;
            let rows = stmt.query_map([], |row| {
                let s: String = row.get(6)?;
                Ok(BrowserAccessRequestRecord {
                    id: row.get(0)?,
                    conversation_id: row.get(1)?,
                    browser_kind: row.get(2)?,
                    profile_id: row.get(3)?,
                    profile_name: row.get(4)?,
                    profile_path: row.get(5)?,
                    requested_scopes: serde_json::from_str(&s).unwrap_or_default(),
                    reason: row.get(7)?,
                    status: row.get(8)?,
                    created_at: row.get(9)?,
                    resolved_at: row.get(10)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }

    pub fn resolve_browser_access_request(&self, id: &str, approved: bool) -> PomaResult<Option<BrowserAccessRequestRecord>> {
        let now = Utc::now().to_rfc3339();
        let status = if approved { "approved" } else { "denied" };
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE browser_access_requests SET status = ?1, resolved_at = ?2 WHERE id = ?3",
                params![status, now, id],
            )?;
            Ok(())
        })?;
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT id, conversation_id, browser_kind, profile_id, profile_name, profile_path, requested_scopes_json, reason, status, created_at, resolved_at
                 FROM browser_access_requests WHERE id = ?1",
                params![id],
                |row| {
                    let s: String = row.get(6)?;
                    Ok(BrowserAccessRequestRecord {
                        id: row.get(0)?,
                        conversation_id: row.get(1)?,
                        browser_kind: row.get(2)?,
                        profile_id: row.get(3)?,
                        profile_name: row.get(4)?,
                        profile_path: row.get(5)?,
                        requested_scopes: serde_json::from_str(&s).unwrap_or_default(),
                        reason: row.get(7)?,
                        status: row.get(8)?,
                        created_at: row.get(9)?,
                        resolved_at: row.get(10)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
        })
    }

    // --- Ollama Online Catalog Cache ---
    pub fn get_ollama_catalog_cache(&self, key: &str, max_age_secs: i64) -> PomaResult<Option<String>> {
        self.with_conn(|conn| {
            let row: Option<(String, String)> = conn
                .query_row(
                    "SELECT payload_json, updated_at FROM ollama_catalog_cache WHERE cache_key = ?1",
                    params![key],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let Some((payload, updated_at)) = row else {
                return Ok(None);
            };
            if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(&updated_at) {
                let age = Utc::now().signed_duration_since(dt.with_timezone(&Utc)).num_seconds();
                if age <= max_age_secs {
                    return Ok(Some(payload));
                }
            }
            Ok(None)
        })
    }

    pub fn set_ollama_catalog_cache(&self, key: &str, payload_json: &str) -> PomaResult<()> {
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO ollama_catalog_cache (cache_key, payload_json, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(cache_key) DO UPDATE SET payload_json = excluded.payload_json, updated_at = excluded.updated_at",
                params![key, payload_json, now],
            )?;
            Ok(())
        })
    }

    // --- Export & Wipe ---
    pub fn export_all_json(&self) -> PomaResult<String> {
        let conversations = self.list_conversations()?;
        let mut messages_map = HashMap::new();
        for c in &conversations {
            messages_map.insert(c.id.clone(), self.get_messages(&c.id)?);
        }
        let payload = serde_json::json!({
            "exported_at": Utc::now().to_rfc3339(),
            "app": "Poma AI",
            "version": env!("CARGO_PKG_VERSION"),
            "settings": self.get_all_settings()?,
            "providers": self.list_providers()?,
            "projects": self.list_projects()?,
            "authorized_folders": self.list_authorized_folders()?,
            "folder_access_requests": self.list_folder_access_requests(false)?,
            "authorized_browser_profiles": self.list_authorized_browser_profiles()?,
            "browser_access_requests": self.list_browser_access_requests(false)?,
            "automations": self.list_automations()?,
            "tool_permissions": self.list_tool_permissions()?,
            "conversations": conversations,
            "messages_by_conversation": messages_map,
            "chat_activity_events": self.list_recent_chat_activity(500)?,
            "vigilance_spikes": self.list_vigilance_spikes(200)?,
            "audit_log": self.list_audit_logs(500)?,
            "backups": self.list_backups(200)?,
        });
        Ok(serde_json::to_string_pretty(&payload)?)
    }

    pub fn wipe_all_data(&self) -> PomaResult<()> {
        self.with_conn(|conn| {
            conn.execute_batch(
                "DELETE FROM chat_activity_events;
                 DELETE FROM messages;
                 DELETE FROM conversations;
                 DELETE FROM audit_log;
                 DELETE FROM backups;
                 DELETE FROM authorized_folders;
                 DELETE FROM folder_access_requests;
                 DELETE FROM authorized_browser_profiles;
                 DELETE FROM browser_access_requests;
                 DELETE FROM vigilance_samples;
                 DELETE FROM vigilance_spikes;
                 DELETE FROM ollama_catalog_cache;
                 DELETE FROM automation_definitions;
                 DELETE FROM settings;
                 DELETE FROM tool_permissions;",
            )?;
            Ok(())
        })?;
        self.seed_defaults()?;
        Ok(())
    }

    pub fn db_size_bytes(&self) -> u64 {
        std::fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0)
    }

    pub fn counts(&self) -> PomaResult<serde_json::Value> {
        self.with_conn(|conn| {
            let convs: i64 = conn.query_row("SELECT COUNT(*) FROM conversations", [], |r| r.get(0))?;
            let msgs: i64 = conn.query_row("SELECT COUNT(*) FROM messages", [], |r| r.get(0))?;
            let audits: i64 = conn.query_row("SELECT COUNT(*) FROM audit_log", [], |r| r.get(0))?;
            let folders: i64 = conn.query_row("SELECT COUNT(*) FROM authorized_folders", [], |r| r.get(0))?;
            let backups: i64 = conn.query_row("SELECT COUNT(*) FROM backups", [], |r| r.get(0))?;
            Ok(serde_json::json!({
                "conversations": convs,
                "messages": msgs,
                "audit_entries": audits,
                "authorized_folders": folders,
                "backups": backups,
                "db_size_bytes": self.db_size_bytes(),
            }))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_db_lifecycle_and_conversations() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("test.sqlite")).unwrap();

        assert_eq!(db.list_providers().unwrap().len(), 1);
        assert_eq!(db.get_setting("monitoring_interval_ms").unwrap().as_deref(), Some("3000"));

        let conv = db
            .create_conversation("Prueba", "ollama-local", "llama3.2", "")
            .unwrap();
        db.add_message(&conv.id, "user", "response", "Hola", None, None, None)
            .unwrap();
        db.add_message(&conv.id, "assistant", "response", "Hola mundo", Some("llama3.2"), Some(12), Some(340))
            .unwrap();

        let msgs = db.get_messages(&conv.id).unwrap();
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[1].content, "Hola mundo");

        db.update_conversation_model(&conv.id, "ollama-local", "qwen2.5-coder:7b")
            .unwrap();
        let list = db.list_conversations().unwrap();
        assert_eq!(list[0].model_id, "qwen2.5-coder:7b");
        assert_eq!(list[0].message_count, 2);

        let export = db.export_all_json().unwrap();
        assert!(export.contains("Hola mundo"));

        db.wipe_all_data().unwrap();
        assert_eq!(db.list_conversations().unwrap().len(), 0);
        // Defaults re-seeded
        assert!(db.get_setting("monitoring_interval_ms").unwrap().is_some());
    }
}
