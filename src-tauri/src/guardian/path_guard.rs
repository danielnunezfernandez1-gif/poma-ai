use crate::db::AuthorizedFolder;
use crate::error::{PomaError, PomaResult};
use std::path::{Component, Path, PathBuf};

/// System-critical directories that Poma AI refuses to authorize or modify directly.
const BLOCKED_PREFIXES_UNIX: &[&str] = &[
    "/etc", "/bin", "/sbin", "/usr/bin", "/usr/sbin", "/boot", "/proc", "/sys", "/dev",
];

const BLOCKED_PREFIXES_WIN: &[&str] = &[
    "c:\\windows",
    "c:\\program files",
    "c:\\program files (x86)",
    "c:\\programdata\\microsoft",
    "c:\\$recycle.bin",
];

pub fn validate_folder_to_authorize(raw: &str) -> PomaResult<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(PomaError::Validation("La ruta no puede estar vacía".into()));
    }
    let path = Path::new(trimmed);
    if !path.exists() {
        return Err(PomaError::NotFound(format!("La carpeta no existe: {trimmed}")));
    }
    if !path.is_dir() {
        return Err(PomaError::Validation("La ruta indicada no es una carpeta".into()));
    }
    let canon = std::fs::canonicalize(path)?;
    ensure_not_system_critical(&canon)?;
    Ok(canon)
}

pub fn ensure_not_system_critical(path: &Path) -> PomaResult<()> {
    let s = path.to_string_lossy().to_lowercase();
    // Strip Windows extended-length prefix \\?\
    let normalized = s.strip_prefix("\\\\?\\").unwrap_or(&s);
    for prefix in BLOCKED_PREFIXES_WIN {
        if normalized == *prefix || normalized.starts_with(&format!("{prefix}\\")) {
            return Err(PomaError::PathDenied(format!(
                "Ruta crítica del sistema protegida por Poma Guardian: {}",
                path.display()
            )));
        }
    }
    for prefix in BLOCKED_PREFIXES_UNIX {
        if normalized == *prefix || normalized.starts_with(&format!("{prefix}/")) {
            return Err(PomaError::PathDenied(format!(
                "Ruta crítica del sistema protegida por Poma Guardian: {}",
                path.display()
            )));
        }
    }
    if normalized == "/" || normalized == "c:\\" || normalized == "c:" {
        return Err(PomaError::PathDenied(
            "Por seguridad no se puede autorizar la raíz completa del disco".into(),
        ));
    }
    Ok(())
}

/// Removes Windows verbatim extended-length prefixes (`\\?\` and `\\?\UNC\`)
/// so paths shown to the user/AI and persisted in SQLite are clean and consistent.
pub fn clean_path_str(raw: &str) -> String {
    let trimmed = raw
        .trim()
        .trim_matches(|c: char| matches!(c, '"' | '\'' | '`'));
    if let Some(rest) = trimmed.strip_prefix("\\\\?\\UNC\\") {
        return format!("\\\\{rest}");
    }
    if let Some(rest) = trimmed.strip_prefix("\\\\?\\unc\\") {
        return format!("\\\\{rest}");
    }
    if let Some(rest) = trimmed.strip_prefix("\\\\?\\") {
        return rest.to_string();
    }
    trimmed.to_string()
}

pub fn clean_display_path(path: &Path) -> String {
    clean_path_str(&path.to_string_lossy())
}

fn normalized_cmp_str(raw: &str) -> String {
    let cleaned = clean_path_str(raw);
    let unified = cleaned.replace('/', "\\").to_lowercase();
    if unified.len() > 3 && unified.ends_with('\\') {
        unified.trim_end_matches('\\').to_string()
    } else if unified.len() > 1 && unified.ends_with('/') {
        unified.trim_end_matches('/').to_string()
    } else {
        unified
    }
}

/// Checks whether `raw_path` (with or without `\\?\`, trailing slash, or as a subfolder/file)
/// is already covered by an authorized folder in `authorized` (respecting `require_write`).
pub fn is_path_within_authorized(
    raw_path: &str,
    authorized: &[AuthorizedFolder],
    require_write: bool,
) -> bool {
    let cleaned = clean_path_str(raw_path);
    if cleaned.is_empty() {
        return false;
    }
    if resolve_authorized_path(&cleaned, authorized, require_write).is_ok() {
        return true;
    }
    let target = normalized_cmp_str(&cleaned);
    for folder in authorized {
        if require_write && folder.read_only {
            continue;
        }
        let root = normalized_cmp_str(&folder.path);
        if root.is_empty() {
            continue;
        }
        if target == root
            || target.starts_with(&format!("{root}\\"))
            || target.starts_with(&format!("{root}/"))
        {
            return true;
        }
    }
    false
}

/// Cleans and resolves a target path produced by an AI model.
/// If the model emits a relative path, joins it with the matching folder label or the sole eligible folder.
pub fn resolve_ai_target_path(
    raw_path: &str,
    authorized: &[AuthorizedFolder],
    require_write: bool,
) -> String {
    let cleaned = clean_path_str(raw_path);
    if cleaned.is_empty() {
        return cleaned;
    }
    let p = Path::new(&cleaned);
    let looks_win_abs = cleaned.len() >= 3
        && cleaned.as_bytes()[0].is_ascii_alphabetic()
        && cleaned.as_bytes()[1] == b':'
        && (cleaned.as_bytes()[2] == b'\\' || cleaned.as_bytes()[2] == b'/');
    if p.is_absolute() || looks_win_abs || cleaned.starts_with("\\\\") {
        return cleaned;
    }

    let eligible: Vec<&AuthorizedFolder> = if require_write {
        authorized.iter().filter(|f| !f.read_only).collect()
    } else {
        authorized.iter().collect()
    };

    let rel_norm = cleaned.replace('\\', "/");
    let rel_trimmed = rel_norm.trim_start_matches("./").trim_start_matches('/');
    let rel_lower = rel_trimmed.to_lowercase();

    for folder in &eligible {
        let lbl_lower = folder.label.trim().to_lowercase();
        if !lbl_lower.is_empty() {
            let prefix = format!("{lbl_lower}/");
            if rel_lower == lbl_lower {
                return clean_path_str(&folder.path);
            }
            if rel_lower.starts_with(&prefix) {
                let sub = &rel_trimmed[prefix.len()..];
                let base = clean_path_str(&folder.path);
                let sep = if base.contains('\\') { "\\" } else { "/" };
                let sub_native = if sep == "\\" {
                    sub.replace('/', "\\")
                } else {
                    sub.to_string()
                };
                return format!("{}{sep}{sub_native}", base.trim_end_matches(['\\', '/']));
            }
        }
    }

    if eligible.len() == 1 {
        let base = clean_path_str(&eligible[0].path);
        let sep = if base.contains('\\') { "\\" } else { "/" };
        let sub_native = if sep == "\\" {
            rel_trimmed.replace('/', "\\")
        } else {
            rel_trimmed.to_string()
        };
        return format!("{}{sep}{sub_native}", base.trim_end_matches(['\\', '/']));
    }

    cleaned
}

/// Validates and canonicalizes a target path against the user's authorized folders.
/// Defends against `..` traversal and symlink escapes for both existing and new files.
pub fn resolve_authorized_path(
    raw_path: &str,
    authorized: &[AuthorizedFolder],
    require_write: bool,
) -> PomaResult<(PathBuf, AuthorizedFolder)> {
    if authorized.is_empty() {
        return Err(PomaError::PathDenied(
            "No hay carpetas autorizadas. Autoriza una carpeta en Poma Guardian primero.".into(),
        ));
    }
    let cleaned_raw = clean_path_str(raw_path);
    let path = Path::new(&cleaned_raw);
    if !path.is_absolute() {
        return Err(PomaError::PathDenied(
            "Las operaciones de archivo requieren rutas absolutas verificadas.".into(),
        ));
    }
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(PomaError::PathDenied(
            "Se rechazó la ruta por contener segmentos '..' no permitidos.".into(),
        ));
    }

    let resolved = if path.exists() {
        std::fs::canonicalize(path)?
    } else {
        // Canonicalize the nearest existing ancestor so symlink parents cannot escape
        let mut ancestor = path.to_path_buf();
        let mut tail = Vec::new();
        while !ancestor.exists() {
            let name = ancestor
                .file_name()
                .ok_or_else(|| PomaError::PathDenied("No se pudo resolver la ruta padre.".into()))?
                .to_os_string();
            tail.push(name);
            if !ancestor.pop() {
                return Err(PomaError::PathDenied("Ruta padre inválida.".into()));
            }
        }
        let mut canon = std::fs::canonicalize(&ancestor)?;
        for part in tail.into_iter().rev() {
            canon.push(part);
        }
        canon
    };

    ensure_not_system_critical(&resolved)?;

    for folder in authorized {
        let root = match std::fs::canonicalize(&folder.path) {
            Ok(p) => p,
            Err(_) => continue,
        };
        if resolved.starts_with(&root) {
            if require_write && folder.read_only {
                return Err(PomaError::PathDenied(format!(
                    "La carpeta '{}' está autorizada solo en modo lectura.",
                    folder.label
                )));
            }
            return Ok((resolved, folder.clone()));
        }
    }

    Err(PomaError::PathDenied(format!(
        "La ruta '{}' está fuera de las carpetas autorizadas.",
        cleaned_raw
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_traversal_and_outside_path_blocked() {
        let dir = tempfile::tempdir().unwrap();
        let canon = std::fs::canonicalize(dir.path()).unwrap();
        let allowed = vec![AuthorizedFolder {
            id: "1".into(),
            path: canon.to_string_lossy().to_string(),
            label: "Workspace".into(),
            read_only: false,
            created_at: "".into(),
        }];

        let valid = canon.join("notes.txt");
        assert!(resolve_authorized_path(valid.to_str().unwrap(), &allowed, true).is_ok());

        let traversal = format!("{}/../secret.txt", canon.display());
        assert!(resolve_authorized_path(&traversal, &allowed, false).is_err());

        assert!(resolve_authorized_path("/etc/passwd", &allowed, false).is_err());
    }

    #[test]
    fn test_readonly_folder_blocks_write() {
        let dir = tempfile::tempdir().unwrap();
        let canon = std::fs::canonicalize(dir.path()).unwrap();
        let allowed = vec![AuthorizedFolder {
            id: "1".into(),
            path: canon.to_string_lossy().to_string(),
            label: "ReadOnly".into(),
            read_only: true,
            created_at: "".into(),
        }];
        let file = canon.join("a.txt");
        assert!(resolve_authorized_path(file.to_str().unwrap(), &allowed, false).is_ok());
        assert!(resolve_authorized_path(file.to_str().unwrap(), &allowed, true).is_err());
    }

    #[test]
    fn test_clean_path_and_windows_prefix_matching() {
        assert_eq!(clean_path_str(r"\\?\C:\Users\Daniel\Docs"), r"C:\Users\Daniel\Docs");
        assert_eq!(clean_path_str(r"\\?\UNC\server\share\dir"), r"\\server\share\dir");
        assert_eq!(clean_path_str(r#"`C:\Temp\hola.txt`"#), r"C:\Temp\hola.txt");

        let allowed = vec![AuthorizedFolder {
            id: "1".into(),
            path: r"\\?\C:\Users\Daniel\Proyecto".into(),
            label: "Proyecto".into(),
            read_only: false,
            created_at: "".into(),
        }];
        assert!(is_path_within_authorized(r"C:\Users\Daniel\Proyecto", &allowed, true));
        assert!(is_path_within_authorized(r"C:\Users\Daniel\Proyecto\sub\a.txt", &allowed, true));
        assert!(is_path_within_authorized(r"c:\users\daniel\proyecto\", &allowed, true));
        assert!(!is_path_within_authorized(r"C:\Users\Daniel\ProyectoOtro", &allowed, true));

        let ro_allowed = vec![AuthorizedFolder {
            id: "2".into(),
            path: r"C:\Users\Daniel\SoloLectura".into(),
            label: "SoloLectura".into(),
            read_only: true,
            created_at: "".into(),
        }];
        assert!(is_path_within_authorized(r"C:\Users\Daniel\SoloLectura\doc.md", &ro_allowed, false));
        assert!(!is_path_within_authorized(r"C:\Users\Daniel\SoloLectura\doc.md", &ro_allowed, true));
    }

    #[test]
    fn test_resolve_ai_target_path_relative_and_label() {
        let allowed = vec![AuthorizedFolder {
            id: "1".into(),
            path: r"C:\Users\Daniel\Trabajo".into(),
            label: "Trabajo".into(),
            read_only: false,
            created_at: "".into(),
        }];
        assert_eq!(
            resolve_ai_target_path("notas/hola.txt", &allowed, true),
            r"C:\Users\Daniel\Trabajo\notas\hola.txt"
        );
        assert_eq!(
            resolve_ai_target_path("trabajo/resumen.md", &allowed, true),
            r"C:\Users\Daniel\Trabajo\resumen.md"
        );
        assert_eq!(
            resolve_ai_target_path(r"\\?\C:\Otra\ruta.txt", &allowed, true),
            r"C:\Otra\ruta.txt"
        );
    }
}
