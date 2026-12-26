use crate::error::{PomaError, PomaResult};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserExtensionInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub permissions: Vec<String>,
    pub size_bytes: u64,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserOptimizationReport {
    pub profile_path: String,
    pub cache_bytes: u64,
    pub code_cache_bytes: u64,
    pub gpu_cache_bytes: u64,
    pub service_worker_bytes: u64,
    pub total_reclaimable_bytes: u64,
    pub extensions_count: usize,
    pub heavy_extensions: Vec<BrowserExtensionInfo>,
    pub recommendations: Vec<String>,
}

fn dir_size_bytes(path: &Path) -> u64 {
    if !path.exists() {
        return 0;
    }
    WalkDir::new(path)
        .max_depth(8)
        .into_iter()
        .flatten()
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum()
}

/// Lists installed extensions inside a Chromium profile directory (`Extensions/<id>/<ver>/manifest.json`).
pub fn list_profile_extensions(profile_path: &Path) -> Vec<BrowserExtensionInfo> {
    let mut out = Vec::new();
    let ext_root = profile_path.join("Extensions");
    let Ok(rd) = std::fs::read_dir(&ext_root) else {
        return out;
    };

    for entry in rd.flatten() {
        let id = entry.file_name().to_string_lossy().into_owned();
        if id == "Temp" || !entry.path().is_dir() {
            continue;
        }
        let mut ver_dirs: Vec<PathBuf> = std::fs::read_dir(entry.path())
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        ver_dirs.sort();
        let Some(latest) = ver_dirs.pop() else {
            continue;
        };
        let manifest_path = latest.join("manifest.json");
        let Ok(raw) = std::fs::read_to_string(&manifest_path) else {
            continue;
        };
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        let name = json
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or(&id)
            .to_string();
        let version = json
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or("0.0")
            .to_string();
        let description = json
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let mut permissions: Vec<String> = json
            .get("permissions")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|i| i.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        if let Some(host_p) = json.get("host_permissions").and_then(|v| v.as_array()) {
            for h in host_p.iter().filter_map(|i| i.as_str()) {
                if !permissions.contains(&h.to_string()) {
                    permissions.push(h.to_string());
                }
            }
        }
        let size_bytes = dir_size_bytes(&entry.path());
        out.push(BrowserExtensionInfo {
            id,
            name: if name.starts_with("__MSG_") {
                format!("Extensión local ({})", entry.file_name().to_string_lossy())
            } else {
                name
            },
            version,
            description: if description.starts_with("__MSG_") {
                String::new()
            } else {
                description
            },
            permissions,
            size_bytes,
            path: entry.path().to_string_lossy().into_owned(),
        });
    }
    out.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    out
}

/// Generates a minimal, clean Manifest V3 extension scaffold inside an authorized directory.
pub fn scaffold_mv3_extension(
    target_dir: &Path,
    name: &str,
    description: &str,
    permissions: &[String],
    content_js: Option<&str>,
) -> PomaResult<Vec<String>> {
    if name.trim().is_empty() {
        return Err(PomaError::Validation("El nombre de la extensión no puede estar vacío.".into()));
    }
    std::fs::create_dir_all(target_dir)?;

    let manifest = serde_json::json!({
        "manifest_version": 3,
        "name": name.trim(),
        "version": "0.1.0",
        "description": description.trim(),
        "permissions": permissions,
        "action": {
            "default_title": name.trim(),
            "default_popup": "popup.html"
        },
        "background": {
            "service_worker": "background.js"
        }
    });

    let mut created = Vec::new();
    let write = |file: &str, body: &str, created: &mut Vec<String>| -> PomaResult<()> {
        let p = target_dir.join(file);
        std::fs::write(&p, body)?;
        created.push(p.to_string_lossy().into_owned());
        Ok(())
    };

    write("manifest.json", &serde_json::to_string_pretty(&manifest)?, &mut created)?;
    write(
        "background.js",
        "// Extensión generada por Poma AI (MV3)\nchrome.runtime.onInstalled.addListener(() => {\n  console.log('Extensión lista');\n});\n",
        &mut created,
    )?;
    write(
        "popup.html",
        &format!(
            "<!doctype html><html lang=\"es\"><head><meta charset=\"utf-8\"><style>body{{font-family:system-ui;min-width:220px;padding:12px;background:#0a0f0d;color:#e6f4ee}}</style></head><body><h3 style=\"margin:0 0 6px;color:#34d399\">{}</h3><p style=\"margin:0;font-size:12px\">{}</p></body></html>\n",
            name.trim().replace('<', "&lt;"),
            description.trim().replace('<', "&lt;")
        ),
        &mut created,
    )?;
    if let Some(js) = content_js.filter(|s| !s.trim().is_empty()) {
        write("content.js", js, &mut created)?;
    }

    Ok(created)
}

pub fn analyze_browser_optimization(profile_path: &Path) -> BrowserOptimizationReport {
    let cache_bytes = dir_size_bytes(&profile_path.join("Cache"));
    let code_cache_bytes = dir_size_bytes(&profile_path.join("Code Cache"));
    let gpu_cache_bytes = dir_size_bytes(&profile_path.join("GPUCache"));
    let service_worker_bytes =
        dir_size_bytes(&profile_path.join("Service Worker").join("CacheStorage"));
    let total_reclaimable_bytes =
        cache_bytes + code_cache_bytes + gpu_cache_bytes + service_worker_bytes;

    let extensions = list_profile_extensions(profile_path);
    let heavy_extensions: Vec<BrowserExtensionInfo> = extensions
        .iter()
        .filter(|e| e.size_bytes > 5 * 1024 * 1024)
        .cloned()
        .collect();

    let mut recommendations = Vec::new();
    if total_reclaimable_bytes > 100 * 1024 * 1024 {
        recommendations.push(format!(
            "Se pueden liberar {:.1} MB limpiando cachés seguras (sin borrar sesiones, contraseñas ni marcadores).",
            total_reclaimable_bytes as f64 / 1_048_576.0
        ));
    }
    if !heavy_extensions.is_empty() {
        recommendations.push(format!(
            "Hay {} extensión(es) que superan 5 MB. Revisa si realmente necesitas todas activas.",
            heavy_extensions.len()
        ));
    }
    if extensions.len() > 10 {
        recommendations.push(
            "Tienes más de 10 extensiones instaladas; desactivar las que no uses reduce RAM y tiempo de arranque.".into(),
        );
    }
    recommendations.push(
        "Activa 'Ahorro de memoria' / 'Pestañas en suspensión' en los ajustes del navegador para bajar consumo en segundo plano.".into(),
    );

    BrowserOptimizationReport {
        profile_path: profile_path.to_string_lossy().into_owned(),
        cache_bytes,
        code_cache_bytes,
        gpu_cache_bytes,
        service_worker_bytes,
        total_reclaimable_bytes,
        extensions_count: extensions.len(),
        heavy_extensions,
        recommendations,
    }
}

/// Cleans ONLY safe Chromium cache subdirectories (never Cookies, History, Login Data, Bookmarks).
pub fn clean_browser_safe_caches(profile_path: &Path) -> PomaResult<u64> {
    let mut freed = 0u64;
    let safe_dirs = [
        profile_path.join("Cache"),
        profile_path.join("Code Cache"),
        profile_path.join("GPUCache"),
        profile_path.join("Service Worker").join("CacheStorage"),
    ];
    for dir in safe_dirs {
        if !dir.exists() {
            continue;
        }
        let before = dir_size_bytes(&dir);
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    let _ = std::fs::remove_dir_all(&p);
                } else {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
        let after = dir_size_bytes(&dir);
        freed += before.saturating_sub(after);
    }
    Ok(freed)
}

pub fn store_search_url(browser_kind: &str, query: &str) -> String {
    let encoded: String = url::form_urlencoded::byte_serialize(query.trim().as_bytes()).collect();
    match browser_kind {
        "edge" => format!("https://microsoftedge.microsoft.com/addons/search/{encoded}"),
        "firefox" => format!("https://addons.mozilla.org/es/firefox/search/?q={encoded}"),
        _ => format!("https://chromewebstore.google.com/search/{encoded}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_scaffold_mv3_and_cache_analysis() {
        let dir = tempdir().unwrap();
        let ext_dir = dir.path().join("my-ext");
        let files = scaffold_mv3_extension(
            &ext_dir,
            "Mi Extensión",
            "Ayuda rápida",
            &["activeTab".into()],
            Some("console.log('ok');"),
        )
        .unwrap();
        assert!(files.len() == 4);
        assert!(ext_dir.join("manifest.json").exists());

        let profile = tempdir().unwrap();
        let cache = profile.path().join("Cache");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("blob.bin"), vec![1u8; 4096]).unwrap();
        let report = analyze_browser_optimization(profile.path());
        assert!(report.cache_bytes >= 4096);
        let freed = clean_browser_safe_caches(profile.path()).unwrap();
        assert!(freed >= 4096);
    }
}
