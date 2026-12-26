use crate::db::Database;
use crate::error::{PomaError, PomaResult};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

pub const SETTING_UPDATER_ENDPOINT: &str = "updater_endpoint";

pub const DEFAULT_PUBLIC_UPDATES_ENDPOINT: &str =
    "https://github.com/danielnunezfernandez1-gif/poma-ai-updates/releases/latest/download/latest.json";

/// Optional compile-time Minisign public key injected by CI (`POMA_UPDATER_PUBKEY`).
/// Falls back to `plugins.updater.pubkey` in `tauri.conf.json`.
/// Never editable at runtime to prevent update-source hijacking.
const EMBEDDED_UPDATER_PUBKEY: &str = match option_env!("POMA_UPDATER_PUBKEY") {
    Some(v) => v,
    None => "",
};

/// Optional compile-time default endpoint override.
/// Falls back to `plugins.updater.endpoints[0]` in `tauri.conf.json`.
const EMBEDDED_UPDATER_ENDPOINT: &str = match option_env!("POMA_UPDATER_ENDPOINT") {
    Some(v) => v,
    None => "",
};

const EMBEDDED_CHANGELOG: &str = include_str!("../../../CHANGELOG.md");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangelogEntry {
    pub version: String,
    pub date: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionInfo {
    pub app_name: String,
    pub current_version: String,
    pub platform: String,
    pub arch: String,
    pub channel: String,
    pub endpoint: String,
    pub pubkey_configured: bool,
    pub changelog: Vec<ChangelogEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub status: String, // "up_to_date" | "update_available" | "not_configured" | "unreachable"
    pub next_version: Option<String>,
    pub release_date: Option<String>,
    pub release_notes: Option<String>,
    pub can_install_in_app: bool,
    pub endpoint: String,
    pub checked_at: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateProgressEvent {
    pub stage: String, // "downloading" | "installing" | "ready"
    pub downloaded: u64,
    pub total: Option<u64>,
    pub percent: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateInstallResult {
    pub installed_version: String,
    pub requires_restart: bool,
    pub message: String,
}

#[derive(Debug, Deserialize)]
struct LatestJsonManifest {
    version: String,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default)]
    pub_date: Option<String>,
}

fn quick_hash(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn is_valid_pubkey(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    let upper = trimmed.to_ascii_uppercase();
    if upper.starts_with("REPLACE_WITH")
        || upper.contains("PLACEHOLDER")
        || upper.contains("YOUR_PUBLIC_KEY")
        || upper.contains("TU_CLAVE")
    {
        return false;
    }
    // Tauri Minisign public keys are either raw multiline minisign format ("untrusted comment: ...")
    // or base64-encoded minisign public key (~100+ chars).
    trimmed.len() >= 40
}

fn config_updater_value(app: &AppHandle) -> Option<&serde_json::Value> {
    app.config().plugins.0.get("updater")
}

pub fn effective_pubkey(app: &AppHandle) -> Option<String> {
    let env_key = EMBEDDED_UPDATER_PUBKEY.trim();
    if is_valid_pubkey(env_key) {
        return Some(env_key.to_string());
    }
    if let Some(cfg_key) = config_updater_value(app)
        .and_then(|v| v.get("pubkey"))
        .and_then(|v| v.as_str())
    {
        if is_valid_pubkey(cfg_key) {
            return Some(cfg_key.trim().to_string());
        }
    }
    None
}

pub fn effective_endpoint(app: &AppHandle, db: &Database) -> String {
    if let Ok(Some(saved)) = db.get_setting(SETTING_UPDATER_ENDPOINT) {
        let trimmed = saved.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    let env_ep = EMBEDDED_UPDATER_ENDPOINT.trim();
    if !env_ep.is_empty() {
        return env_ep.to_string();
    }
    if let Some(cfg_ep) = config_updater_value(app)
        .and_then(|v| v.get("endpoints"))
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|v| v.as_str())
    {
        let trimmed = cfg_ep.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    DEFAULT_PUBLIC_UPDATES_ENDPOINT.to_string()
}

pub fn normalize_updater_endpoint(raw: &str) -> PomaResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }

    // Convenience shorthand: "owner/repo" -> GitHub Releases latest.json URL
    if !trimmed.contains("://") {
        let parts: Vec<&str> = trimmed.split('/').filter(|p| !p.is_empty()).collect();
        if parts.len() == 2
            && parts
                .iter()
                .all(|p| p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')))
        {
            return Ok(format!(
                "https://github.com/{}/{}/releases/latest/download/latest.json",
                parts[0], parts[1]
            ));
        }
        return Err(PomaError::Validation(
            "Introduce una URL HTTPS válida a latest.json o un repositorio en formato usuario/repositorio."
                .into(),
        ));
    }

    let parsed = reqwest::Url::parse(trimmed)
        .map_err(|_| PomaError::Validation("La URL del endpoint de actualizaciones no es válida.".into()))?;

    let is_local = matches!(parsed.host_str(), Some("localhost") | Some("127.0.0.1"));
    if parsed.scheme() != "https" && !(parsed.scheme() == "http" && is_local) {
        return Err(PomaError::Validation(
            "Por seguridad, el endpoint de actualizaciones debe usar HTTPS (o http://localhost en pruebas)."
                .into(),
        ));
    }

    Ok(parsed.to_string())
}

pub fn parse_changelog(raw: &str) -> Vec<ChangelogEntry> {
    let mut entries = Vec::new();
    let mut current_version: Option<String> = None;
    let mut current_date = String::new();
    let mut buffer: Vec<String> = Vec::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("## [") {
            if let Some(ver) = current_version.take() {
                entries.push(ChangelogEntry {
                    version: ver,
                    date: current_date.clone(),
                    notes: buffer.join("\n").trim().to_string(),
                });
                buffer.clear();
            }
            if let Some((ver, after)) = rest.split_once(']') {
                current_version = Some(ver.trim().to_string());
                current_date = after
                    .trim()
                    .trim_start_matches(['—', '-', '–'])
                    .trim()
                    .to_string();
            }
        } else if current_version.is_some() {
            buffer.push(line.to_string());
        }
    }

    if let Some(ver) = current_version {
        entries.push(ChangelogEntry {
            version: ver,
            date: current_date,
            notes: buffer.join("\n").trim().to_string(),
        });
    }

    entries
}

pub fn get_version_info(app: &AppHandle, db: &Database) -> VersionInfo {
    VersionInfo {
        app_name: "Poma AI".to_string(),
        current_version: env!("CARGO_PKG_VERSION").to_string(),
        platform: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        channel: "stable".to_string(),
        endpoint: effective_endpoint(app, db),
        pubkey_configured: effective_pubkey(app).is_some(),
        changelog: parse_changelog(EMBEDDED_CHANGELOG),
    }
}

pub fn save_updater_endpoint(
    app: &AppHandle,
    db: &Database,
    raw_endpoint: &str,
) -> PomaResult<VersionInfo> {
    let normalized = normalize_updater_endpoint(raw_endpoint)?;
    db.set_setting(SETTING_UPDATER_ENDPOINT, &normalized)?;
    let _ = db.insert_audit(
        "user",
        "updater",
        "configure_endpoint",
        None,
        &quick_hash(&normalized),
        "low",
        "approved",
        if normalized.is_empty() {
            "Endpoint de actualizaciones restablecido al valor por defecto"
        } else {
            "Endpoint de actualizaciones configurado"
        },
        Some(&normalized),
        None,
    );
    Ok(get_version_info(app, db))
}

fn parse_semver_tuple(v: &str) -> Option<(u64, u64, u64)> {
    let clean = v.trim().trim_start_matches('v').split(['-', '+']).next()?;
    let mut parts = clean.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver_tuple(current), parse_semver_tuple(candidate)) {
        (Some(c), Some(n)) => n > c,
        _ => candidate.trim().trim_start_matches('v') != current.trim().trim_start_matches('v'),
    }
}

pub async fn check_for_updates(app: &AppHandle, db: &Database) -> PomaResult<UpdateCheckResult> {
    let current_version = env!("CARGO_PKG_VERSION").to_string();
    let endpoint = effective_endpoint(app, db);
    let checked_at = Utc::now().to_rfc3339();

    if endpoint.is_empty() {
        return Ok(UpdateCheckResult {
            current_version,
            status: "not_configured".to_string(),
            next_version: None,
            release_date: None,
            release_notes: None,
            can_install_in_app: false,
            endpoint,
            checked_at,
            message: "Todavía no hay una URL de actualizaciones configurada. Configúrala abajo para comprobar nuevas versiones."
                .to_string(),
        });
    }

    if let Some(pubkey) = effective_pubkey(app) {
        let parsed_url = tauri::Url::parse(&endpoint)
            .map_err(|e| PomaError::Validation(format!("Endpoint inválido: {e}")))?;
        let updater = app
            .updater_builder()
            .endpoints(vec![parsed_url])
            .map_err(|e| PomaError::Network(format!("No se pudo configurar el updater: {e}")))?
            .pubkey(pubkey)
            .build()
            .map_err(|e| PomaError::Network(format!("Error al inicializar el updater: {e}")))?;

        match updater.check().await {
            Ok(Some(update)) => {
                let next_ver = update.version.clone();
                let date = update.date.map(|d| d.to_string());
                let notes = update.body.clone();
                let _ = db.insert_audit(
                    "user",
                    "updater",
                    "check",
                    None,
                    &quick_hash(&format!("{endpoint}:{next_ver}")),
                    "low",
                    "executed",
                    &format!("Nueva versión detectada: v{next_ver}"),
                    Some(&endpoint),
                    None,
                );
                return Ok(UpdateCheckResult {
                    current_version,
                    status: "update_available".to_string(),
                    next_version: Some(next_ver.clone()),
                    release_date: date,
                    release_notes: notes,
                    can_install_in_app: true,
                    endpoint,
                    checked_at,
                    message: format!(
                        "Hay una nueva versión verificada disponible (v{next_ver}). Puedes actualizar directamente desde Poma AI."
                    ),
                });
            }
            Ok(None) => {
                return Ok(UpdateCheckResult {
                    current_version: current_version.clone(),
                    status: "up_to_date".to_string(),
                    next_version: None,
                    release_date: None,
                    release_notes: None,
                    can_install_in_app: true,
                    endpoint,
                    checked_at,
                    message: format!("Ya tienes instalada la última versión disponible (v{current_version})."),
                });
            }
            Err(e) => {
                return Ok(UpdateCheckResult {
                    current_version,
                    status: "unreachable".to_string(),
                    next_version: None,
                    release_date: None,
                    release_notes: None,
                    can_install_in_app: false,
                    endpoint,
                    checked_at,
                    message: format!(
                        "No se pudo consultar el servidor de actualizaciones ({e}). Verifica tu conexión o si ya existe una release publicada en el repositorio público."
                    ),
                });
            }
        }
    }

    // Unsigned build fallback: read-only manifest check so the user can see if a newer
    // version exists on GitHub Releases, while refusing unsigned in-app installation.
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .user_agent(format!("PomaAI/{current_version}"))
        .build()
        .map_err(|e| PomaError::Network(e.to_string()))?;

    let resp = match client.get(&endpoint).send().await {
        Ok(r) => r,
        Err(e) => {
            return Ok(UpdateCheckResult {
                current_version,
                status: "unreachable".to_string(),
                next_version: None,
                release_date: None,
                release_notes: None,
                can_install_in_app: false,
                endpoint,
                checked_at,
                message: format!("No se pudo conectar con el servidor de actualizaciones: {e}"),
            });
        }
    };

    if !resp.status().is_success() {
        return Ok(UpdateCheckResult {
            current_version,
            status: "unreachable".to_string(),
            next_version: None,
            release_date: None,
            release_notes: None,
            can_install_in_app: false,
            endpoint,
            checked_at,
            message: format!(
                "El endpoint respondió HTTP {}. Asegúrate de haber publicado al menos una release con latest.json en el repositorio público de actualizaciones.",
                resp.status().as_u16()
            ),
        });
    }

    let manifest: LatestJsonManifest = match resp.json().await {
        Ok(m) => m,
        Err(e) => {
            return Ok(UpdateCheckResult {
                current_version,
                status: "unreachable".to_string(),
                next_version: None,
                release_date: None,
                release_notes: None,
                can_install_in_app: false,
                endpoint,
                checked_at,
                message: format!("El archivo latest.json no tiene un formato válido: {e}"),
            });
        }
    };

    if is_newer_version(&current_version, &manifest.version) {
        let next_ver = manifest.version.trim_start_matches('v').to_string();
        Ok(UpdateCheckResult {
            current_version,
            status: "update_available".to_string(),
            next_version: Some(next_ver.clone()),
            release_date: manifest.pub_date,
            release_notes: manifest.notes,
            can_install_in_app: false,
            endpoint,
            checked_at,
            message: format!(
                "Se detectó la versión v{next_ver}. Esta compilación no tiene clave pública Minisign válida en tauri.conf.json ni POMA_UPDATER_PUBKEY, por lo que Poma Guardian bloquea la instalación sin firma."
            ),
        })
    } else {
        Ok(UpdateCheckResult {
            current_version: current_version.clone(),
            status: "up_to_date".to_string(),
            next_version: None,
            release_date: manifest.pub_date,
            release_notes: manifest.notes,
            can_install_in_app: false,
            endpoint,
            checked_at,
            message: format!("Ya estás en la última versión publicada (v{current_version})."),
        })
    }
}

pub async fn install_update(app: &AppHandle, db: &Database) -> PomaResult<UpdateInstallResult> {
    let endpoint = effective_endpoint(app, db);
    if endpoint.is_empty() {
        return Err(PomaError::Validation(
            "Configura primero un endpoint de actualizaciones antes de instalar.".into(),
        ));
    }

    let pubkey = effective_pubkey(app).ok_or_else(|| {
        PomaError::GuardianDenied(
            "Instalación in-app bloqueada: esta compilación no incluye una clave pública Minisign válida en tauri.conf.json (plugins.updater.pubkey) ni en POMA_UPDATER_PUBKEY."
                .into(),
        )
    })?;

    let parsed_url = tauri::Url::parse(&endpoint)
        .map_err(|e| PomaError::Validation(format!("Endpoint inválido: {e}")))?;

    let updater = app
        .updater_builder()
        .endpoints(vec![parsed_url])
        .map_err(|e| PomaError::Network(format!("No se pudo configurar el updater: {e}")))?
        .pubkey(pubkey)
        .build()
        .map_err(|e| PomaError::Network(format!("Error al inicializar el updater: {e}")))?;

    let update = updater
        .check()
        .await
        .map_err(|e| PomaError::Network(format!("Error al consultar actualización: {e}")))?
        .ok_or_else(|| PomaError::Validation("No hay ninguna actualización pendiente de instalar.".into()))?;

    let target_version = update.version.clone();
    let downloaded = Arc::new(AtomicU64::new(0));
    let downloaded_cb = downloaded.clone();
    let app_cb = app.clone();
    let app_finish = app.clone();

    update
        .download_and_install(
            move |chunk_length, content_length| {
                let total_down = downloaded_cb.fetch_add(chunk_length as u64, Ordering::Relaxed)
                    + chunk_length as u64;
                let percent = content_length.and_then(|tot| {
                    if tot > 0 {
                        Some(((total_down.saturating_mul(100)) / tot).min(100) as u8)
                    } else {
                        None
                    }
                });
                let _ = app_cb.emit(
                    "poma://update-progress",
                    UpdateProgressEvent {
                        stage: "downloading".to_string(),
                        downloaded: total_down,
                        total: content_length,
                        percent,
                    },
                );
            },
            move || {
                let _ = app_finish.emit(
                    "poma://update-progress",
                    UpdateProgressEvent {
                        stage: "installing".to_string(),
                        downloaded: 0,
                        total: None,
                        percent: Some(100),
                    },
                );
            },
        )
        .await
        .map_err(|e| PomaError::Network(format!("Error al descargar o verificar la actualización: {e}")))?;

    let _ = app.emit(
        "poma://update-progress",
        UpdateProgressEvent {
            stage: "ready".to_string(),
            downloaded: downloaded.load(Ordering::Relaxed),
            total: None,
            percent: Some(100),
        },
    );

    let _ = db.insert_audit(
        "user",
        "updater",
        "install_update",
        None,
        &quick_hash(&format!("{endpoint}:{target_version}")),
        "medium",
        "executed",
        &format!("Actualización verificada e instalada: v{target_version}"),
        Some(&endpoint),
        None,
    );

    Ok(UpdateInstallResult {
        installed_version: target_version.clone(),
        requires_restart: true,
        message: format!(
            "Actualización v{target_version} instalada correctamente. Reinicia Poma AI para aplicar los cambios."
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_updater_endpoint() {
        assert_eq!(
            normalize_updater_endpoint("danielnunezfernandez1-gif/poma-ai-updates").unwrap(),
            DEFAULT_PUBLIC_UPDATES_ENDPOINT
        );
        assert_eq!(
            normalize_updater_endpoint("https://example.com/latest.json").unwrap(),
            "https://example.com/latest.json"
        );
        assert!(normalize_updater_endpoint("http://evil.example.com/latest.json").is_err());
        assert!(normalize_updater_endpoint("http://localhost:8080/latest.json").is_ok());
        assert_eq!(normalize_updater_endpoint("").unwrap(), "");
    }

    #[test]
    fn test_is_valid_pubkey() {
        assert!(!is_valid_pubkey(""));
        assert!(!is_valid_pubkey("REPLACE_WITH_TAURI_PUBLIC_KEY"));
        assert!(!is_valid_pubkey("short"));
        // Example base64-encoded minisign pubkey length/format
        let sample = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDAxMjM0NTY3ODlBQkNERUYKUldURVNUUFVCS0VZMTIzNDU2Nzg5MEFCQ0RFRkdISUpLTE1OT1BRUlNUVVZXWFlaCg==";
        assert!(is_valid_pubkey(sample));
    }

    #[test]
    fn test_is_newer_version() {
        assert!(is_newer_version("0.1.0", "0.1.1"));
        assert!(is_newer_version("0.1.0", "v0.2.0"));
        assert!(is_newer_version("0.1.9", "0.2.0"));
        assert!(!is_newer_version("0.1.0", "0.1.0"));
        assert!(!is_newer_version("0.2.0", "0.1.9"));
    }

    #[test]
    fn test_parse_latest_json_manifest() {
        let json = r#"{
            "version": "0.2.0",
            "notes": "Soporte de automatizaciones",
            "pub_date": "2026-12-26T12:00:00Z",
            "platforms": {
                "windows-x86_64": {
                    "signature": "dW50cnVzdGVk...",
                    "url": "https://github.com/danielnunezfernandez1-gif/poma-ai-updates/releases/download/v0.2.0/Poma_AI_0.2.0_x64-setup.exe"
                }
            }
        }"#;
        let parsed: LatestJsonManifest = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.version, "0.2.0");
        assert_eq!(parsed.notes.as_deref(), Some("Soporte de automatizaciones"));
    }

    #[test]
    fn test_tauri_conf_updater_points_to_public_updates_repo() {
        let raw = include_str!("../../tauri.conf.json");
        let conf: serde_json::Value = serde_json::from_str(raw).expect("valid tauri.conf.json");
        assert_eq!(conf["version"], "0.3.3");
        assert_eq!(conf["bundle"]["createUpdaterArtifacts"], true);
        assert_eq!(conf["plugins"]["updater"]["windows"]["installMode"], "passive");
        let endpoints = conf["plugins"]["updater"]["endpoints"]
            .as_array()
            .expect("updater endpoints array");
        assert_eq!(endpoints.len(), 1);
        assert_eq!(endpoints[0], DEFAULT_PUBLIC_UPDATES_ENDPOINT);
    }

    #[test]
    fn test_parse_embedded_changelog() {
        let entries = parse_changelog(EMBEDDED_CHANGELOG);
        assert!(entries.len() >= 6, "expected at least 6 version entries, got {}", entries.len());
        assert_eq!(entries[0].version, "0.3.3");
        assert!(!entries[0].notes.is_empty());
        assert!(entries.iter().any(|e| e.version == "0.1.0" && !e.notes.is_empty()));
    }
}
