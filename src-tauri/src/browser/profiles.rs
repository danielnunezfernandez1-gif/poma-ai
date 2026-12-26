use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredBrowserProfile {
    pub browser_kind: String, // "chrome" | "edge" | "brave" | "vivaldi" | "opera" | "firefox" | "managed"
    pub browser_name: String,
    pub exe_path: Option<String>,
    pub profile_id: String,
    pub profile_name: String,
    pub profile_path: String,
    pub is_managed: bool,
}

/// Discovers installed Chromium-based & Firefox browsers and lists their profile metadata ONLY.
/// Never reads cookies, passwords, Login Data, Web Data, or DPAPI keys.
pub fn discover_browser_profiles(app_data_dir: &Path) -> Vec<DiscoveredBrowserProfile> {
    let mut results = Vec::new();

    // Always expose Poma AI's isolated managed Chromium profile when any Chromium browser exists
    let managed_path = app_data_dir.join("browser-profiles").join("poma-managed");
    if let Some((kind, name, exe)) = find_first_chromium_exe() {
        results.push(DiscoveredBrowserProfile {
            browser_kind: kind.to_string(),
            browser_name: format!("{name} (Perfil aislado Poma AI)"),
            exe_path: Some(exe),
            profile_id: "poma-managed".into(),
            profile_name: "Perfil aislado Poma AI (CDP directo)".into(),
            profile_path: managed_path.to_string_lossy().into_owned(),
            is_managed: true,
        });
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
            let chromium_defs = [
                (
                    "chrome",
                    "Google Chrome",
                    format!("{local_app}\\Google\\Chrome\\User Data"),
                    find_windows_browser_exe("chrome"),
                ),
                (
                    "edge",
                    "Microsoft Edge",
                    format!("{local_app}\\Microsoft\\Edge\\User Data"),
                    find_windows_browser_exe("edge"),
                ),
                (
                    "brave",
                    "Brave",
                    format!("{local_app}\\BraveSoftware\\Brave-Browser\\User Data"),
                    find_windows_browser_exe("brave"),
                ),
                (
                    "vivaldi",
                    "Vivaldi",
                    format!("{local_app}\\Vivaldi\\User Data"),
                    find_windows_browser_exe("vivaldi"),
                ),
            ];
            for (kind, name, data_dir, exe) in chromium_defs {
                let p = Path::new(&data_dir);
                if p.exists() {
                    results.extend(parse_chromium_user_data(kind, name, exe.as_deref(), p));
                }
            }
        }
        if let Ok(app_data) = std::env::var("APPDATA") {
            let opera_dir = PathBuf::from(&app_data).join("Opera Software").join("Opera Stable");
            if opera_dir.exists() {
                results.push(DiscoveredBrowserProfile {
                    browser_kind: "opera".into(),
                    browser_name: "Opera".into(),
                    exe_path: find_windows_browser_exe("opera"),
                    profile_id: "Default".into(),
                    profile_name: "Perfil principal".into(),
                    profile_path: opera_dir.to_string_lossy().into_owned(),
                    is_managed: false,
                });
            }
            let ff_dir = PathBuf::from(&app_data).join("Mozilla").join("Firefox");
            if ff_dir.exists() {
                results.extend(parse_firefox_profiles(find_windows_browser_exe("firefox").as_deref(), &ff_dir));
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(home) = std::env::var("HOME") {
            let linux_chromium = [
                ("chrome", "Google Chrome", format!("{home}/.config/google-chrome"), find_linux_browser_exe("chrome")),
                ("brave", "Brave", format!("{home}/.config/BraveSoftware/Brave-Browser"), find_linux_browser_exe("brave")),
                ("edge", "Microsoft Edge", format!("{home}/.config/microsoft-edge"), find_linux_browser_exe("edge")),
                ("chrome", "Chromium", format!("{home}/.config/chromium"), find_linux_browser_exe("chromium")),
            ];
            for (kind, name, dir, exe) in linux_chromium {
                let p = Path::new(&dir);
                if p.exists() {
                    results.extend(parse_chromium_user_data(kind, name, exe.as_deref(), p));
                }
            }
            let ff = PathBuf::from(&home).join(".mozilla").join("firefox");
            if ff.exists() {
                results.extend(parse_firefox_profiles(find_linux_browser_exe("firefox").as_deref(), &ff));
            }
        }
    }

    results
}

pub fn parse_chromium_user_data(
    browser_kind: &str,
    browser_name: &str,
    exe_path: Option<&str>,
    user_data_dir: &Path,
) -> Vec<DiscoveredBrowserProfile> {
    let mut out = Vec::new();
    let local_state_path = user_data_dir.join("Local State");
    if let Ok(raw) = std::fs::read_to_string(&local_state_path) {
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(info_cache) = json
                .pointer("/profile/info_cache")
                .and_then(|v| v.as_object())
            {
                for (profile_dir_name, meta) in info_cache {
                    let display = meta
                        .get("name")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or(profile_dir_name.as_str())
                        .to_string();
                    let path = user_data_dir.join(profile_dir_name);
                    if path.exists() || profile_dir_name == "Default" {
                        out.push(DiscoveredBrowserProfile {
                            browser_kind: browser_kind.into(),
                            browser_name: browser_name.into(),
                            exe_path: exe_path.map(str::to_string),
                            profile_id: profile_dir_name.clone(),
                            profile_name: display,
                            profile_path: path.to_string_lossy().into_owned(),
                            is_managed: false,
                        });
                    }
                }
                out.sort_by(|a, b| a.profile_id.cmp(&b.profile_id));
                if !out.is_empty() {
                    return out;
                }
            }
        }
    }

    let default_dir = user_data_dir.join("Default");
    if default_dir.exists() {
        out.push(DiscoveredBrowserProfile {
            browser_kind: browser_kind.into(),
            browser_name: browser_name.into(),
            exe_path: exe_path.map(str::to_string),
            profile_id: "Default".into(),
            profile_name: "Perfil predeterminado".into(),
            profile_path: default_dir.to_string_lossy().into_owned(),
            is_managed: false,
        });
    }
    out
}

pub fn parse_firefox_profiles(exe_path: Option<&str>, firefox_root: &Path) -> Vec<DiscoveredBrowserProfile> {
    let mut out = Vec::new();
    let ini_path = firefox_root.join("profiles.ini");
    let Ok(content) = std::fs::read_to_string(&ini_path) else {
        return out;
    };

    let mut cur_name: Option<String> = None;
    let mut cur_path: Option<String> = None;
    let mut cur_rel = true;

    let flush = |out: &mut Vec<DiscoveredBrowserProfile>,
                 name: &mut Option<String>,
                 path: &mut Option<String>,
                 rel: &mut bool| {
        if let Some(p_str) = path.take() {
            let full = if *rel {
                firefox_root.join(&p_str)
            } else {
                PathBuf::from(&p_str)
            };
            let id = p_str
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or(&p_str)
                .to_string();
            let display = name.take().unwrap_or_else(|| id.clone());
            out.push(DiscoveredBrowserProfile {
                browser_kind: "firefox".into(),
                browser_name: "Mozilla Firefox".into(),
                exe_path: exe_path.map(str::to_string),
                profile_id: id,
                profile_name: display,
                profile_path: full.to_string_lossy().into_owned(),
                is_managed: false,
            });
        } else {
            *name = None;
        }
        *rel = true;
    };

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            flush(&mut out, &mut cur_name, &mut cur_path, &mut cur_rel);
        } else if let Some(v) = line.strip_prefix("Name=") {
            cur_name = Some(v.trim().to_string());
        } else if let Some(v) = line.strip_prefix("Path=") {
            cur_path = Some(v.trim().to_string());
        } else if let Some(v) = line.strip_prefix("IsRelative=") {
            cur_rel = v.trim() != "0";
        }
    }
    flush(&mut out, &mut cur_name, &mut cur_path, &mut cur_rel);
    out
}

pub fn find_first_chromium_exe() -> Option<(&'static str, &'static str, String)> {
    for (kind, name) in [
        ("edge", "Microsoft Edge"),
        ("chrome", "Google Chrome"),
        ("brave", "Brave"),
        ("vivaldi", "Vivaldi"),
    ] {
        #[cfg(target_os = "windows")]
        if let Some(p) = find_windows_browser_exe(kind) {
            return Some((kind, name, p));
        }
        #[cfg(target_os = "linux")]
        if let Some(p) = find_linux_browser_exe(kind) {
            return Some((kind, name, p));
        }
    }
    None
}

pub fn find_browser_exe(kind: &str) -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        return find_windows_browser_exe(kind);
    }
    #[cfg(target_os = "linux")]
    {
        return find_linux_browser_exe(kind);
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = kind;
        None
    }
}

#[cfg(target_os = "windows")]
fn find_windows_browser_exe(kind: &str) -> Option<String> {
    let pf = std::env::var("ProgramFiles").unwrap_or_default();
    let pf86 = std::env::var("ProgramFiles(x86)").unwrap_or_default();
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();

    let candidates: Vec<String> = match kind {
        "chrome" => vec![
            format!("{pf}\\Google\\Chrome\\Application\\chrome.exe"),
            format!("{pf86}\\Google\\Chrome\\Application\\chrome.exe"),
            format!("{local}\\Google\\Chrome\\Application\\chrome.exe"),
        ],
        "edge" => vec![
            format!("{pf86}\\Microsoft\\Edge\\Application\\msedge.exe"),
            format!("{pf}\\Microsoft\\Edge\\Application\\msedge.exe"),
        ],
        "brave" => vec![
            format!("{pf}\\BraveSoftware\\Brave-Browser\\Application\\brave.exe"),
            format!("{local}\\BraveSoftware\\Brave-Browser\\Application\\brave.exe"),
        ],
        "vivaldi" => vec![
            format!("{local}\\Vivaldi\\Application\\vivaldi.exe"),
            format!("{pf}\\Vivaldi\\Application\\vivaldi.exe"),
        ],
        "opera" => vec![
            format!("{local}\\Programs\\Opera\\opera.exe"),
            format!("{local}\\Programs\\Opera GX\\opera.exe"),
        ],
        "firefox" => vec![
            format!("{pf}\\Mozilla Firefox\\firefox.exe"),
            format!("{pf86}\\Mozilla Firefox\\firefox.exe"),
        ],
        _ => Vec::new(),
    };
    candidates.into_iter().find(|p| Path::new(p).exists())
}

#[cfg(target_os = "linux")]
fn find_linux_browser_exe(kind: &str) -> Option<String> {
    let bins: &[&str] = match kind {
        "chrome" => &["google-chrome", "google-chrome-stable", "chromium", "chromium-browser"],
        "chromium" => &["chromium", "chromium-browser"],
        "edge" => &["microsoft-edge", "microsoft-edge-stable"],
        "brave" => &["brave-browser"],
        "vivaldi" => &["vivaldi"],
        "firefox" => &["firefox"],
        _ => &[],
    };
    for bin in bins {
        if let Ok(path_var) = std::env::var("PATH") {
            for dir in path_var.split(':') {
                let candidate = Path::new(dir).join(bin);
                if candidate.is_file() {
                    return Some(candidate.to_string_lossy().into_owned());
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_parse_chromium_local_state_and_firefox_ini() {
        let dir = tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("Default")).unwrap();
        std::fs::create_dir_all(dir.path().join("Profile 1")).unwrap();
        std::fs::write(
            dir.path().join("Local State"),
            r#"{"profile":{"info_cache":{"Default":{"name":"Personal"},"Profile 1":{"name":"Trabajo"}}}}"#,
        )
        .unwrap();

        let profiles = parse_chromium_user_data("chrome", "Google Chrome", Some("chrome.exe"), dir.path());
        assert_eq!(profiles.len(), 2);
        assert_eq!(profiles[0].profile_name, "Personal");
        assert_eq!(profiles[1].profile_name, "Trabajo");

        let ff = tempdir().unwrap();
        std::fs::write(
            ff.path().join("profiles.ini"),
            "[Profile0]\nName=default-release\nIsRelative=1\nPath=Profiles/abcd.default-release\n",
        )
        .unwrap();
        let ff_profiles = parse_firefox_profiles(Some("firefox.exe"), ff.path());
        assert_eq!(ff_profiles.len(), 1);
        assert_eq!(ff_profiles[0].profile_name, "default-release");
    }
}
