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

/// Validates and canonicalizes a target path against the user's authorized folders.
/// Defends against `..` traversal and symlink escapes for both existing and new files.
pub fn resolve_authorized_path(
    raw_path: &str,
    authorized: &[AuthorizedFolder],
    require_write: bool,
) -> PomaResult<(PathBuf, AuthorizedFolder)> {
    if authorized.is_empty() {
        return Err(PomaError::PathDenied(
            "No hay carpetas autorizadas. Autoriza una carpeta en Poma Files primero.".into(),
        ));
    }
    let path = Path::new(raw_path.trim());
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
        raw_path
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
}
