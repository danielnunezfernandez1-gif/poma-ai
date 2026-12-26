use crate::browser::profiles::find_browser_exe;
use crate::error::{PomaError, PomaResult};
use futures_util::{SinkExt, StreamExt};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CdpPageSnapshot {
    pub url: String,
    pub title: String,
    pub text: String,
    pub screenshot_base64: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CdpActionSpec {
    pub action: String, // "navigate" | "click" | "fill" | "submit" | "press_enter"
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub selector: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
}

struct ManagedSession {
    port: u16,
    child: Child,
    browser_kind: String,
    profile_path: String,
}

pub struct CdpManager {
    session: Mutex<Option<ManagedSession>>,
}

impl Default for CdpManager {
    fn default() -> Self {
        Self::new()
    }
}

impl CdpManager {
    pub fn new() -> Self {
        Self {
            session: Mutex::new(None),
        }
    }

    pub fn close_all(&self) {
        if let Ok(mut guard) = self.session.lock() {
            if let Some(mut sess) = guard.take() {
                let _ = sess.child.kill();
                let _ = sess.child.wait();
            }
        }
    }

    pub fn ensure_session(
        &self,
        browser_kind: &str,
        profile_path: &Path,
        extra_extension_dir: Option<&Path>,
    ) -> PomaResult<u16> {
        if let Ok(mut guard) = self.session.lock() {
            if let Some(ref mut sess) = *guard {
                if sess.child.try_wait().ok().flatten().is_none()
                    && sess.browser_kind == browser_kind
                    && sess.profile_path == profile_path.to_string_lossy()
                {
                    return Ok(sess.port);
                }
                let _ = sess.child.kill();
                *guard = None;
            }
        }

        let exe = find_browser_exe(browser_kind)
            .or_else(|| find_browser_exe("edge"))
            .or_else(|| find_browser_exe("chrome"))
            .or_else(|| find_browser_exe("brave"))
            .ok_or_else(|| {
                PomaError::NotFound(
                    "No se encontró un navegador Chromium (Chrome, Edge o Brave) para abrir el perfil gestionado.".into(),
                )
            })?;

        std::fs::create_dir_all(profile_path)?;
        let port = pick_free_port()?;

        let mut cmd = Command::new(&exe);
        cmd.arg(format!("--remote-debugging-port={port}"))
            .arg(format!("--user-data-dir={}", profile_path.display()))
            .arg("--no-first-run")
            .arg("--no-default-browser-check")
            .arg("--disable-background-networking")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        if let Some(ext) = extra_extension_dir {
            if ext.exists() {
                cmd.arg(format!("--load-extension={}", ext.display()));
            }
        }
        cmd.arg("about:blank");

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }

        let child = cmd
            .spawn()
            .map_err(|e| PomaError::Io(format!("No se pudo lanzar el navegador gestionado: {e}")))?;

        if let Ok(mut guard) = self.session.lock() {
            *guard = Some(ManagedSession {
                port,
                child,
                browser_kind: browser_kind.to_string(),
                profile_path: profile_path.to_string_lossy().into_owned(),
            });
        }
        Ok(port)
    }

    async fn find_page_ws_url(port: u16) -> PomaResult<String> {
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(3))
            .build()?;

        let mut last_err = String::new();
        for _ in 0..20 {
            match client.get(format!("http://127.0.0.1:{port}/json/list")).send().await {
                Ok(resp) if resp.status().is_success() => {
                    if let Ok(arr) = resp.json::<serde_json::Value>().await {
                        if let Some(list) = arr.as_array() {
                            if let Some(ws) = list
                                .iter()
                                .find(|item| item.get("type").and_then(|v| v.as_str()) == Some("page"))
                                .and_then(|item| item.get("webSocketDebuggerUrl").and_then(|v| v.as_str()))
                            {
                                return Ok(ws.to_string());
                            }
                        }
                    }
                }
                Ok(r) => last_err = format!("HTTP {}", r.status()),
                Err(e) => last_err = e.to_string(),
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        Err(PomaError::Network(format!(
            "El navegador gestionado no abrió el puerto CDP {port}: {last_err}"
        )))
    }

    async fn send_cdp_command(
        ws_url: &str,
        id: u64,
        method: &str,
        params: serde_json::Value,
    ) -> PomaResult<serde_json::Value> {
        let (mut ws, _) = tokio_tungstenite::connect_async(ws_url)
            .await
            .map_err(|e| PomaError::Network(format!("Error WebSocket CDP: {e}")))?;

        let payload = serde_json::json!({
            "id": id,
            "method": method,
            "params": params,
        });
        ws.send(Message::Text(payload.to_string()))
            .await
            .map_err(|e| PomaError::Network(format!("Error enviando comando CDP: {e}")))?;

        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        while tokio::time::Instant::now() < deadline {
            match tokio::time::timeout(Duration::from_secs(5), ws.next()).await {
                Ok(Some(Ok(Message::Text(txt)))) => {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&txt) {
                        if val.get("id").and_then(|v| v.as_u64()) == Some(id) {
                            let _ = ws.close(None).await;
                            if let Some(err) = val.get("error") {
                                return Err(PomaError::Io(format!("Error CDP: {err}")));
                            }
                            return Ok(val.get("result").cloned().unwrap_or_default());
                        }
                    }
                }
                Ok(Some(Err(e))) => return Err(PomaError::Network(format!("Error lectura CDP: {e}"))),
                Ok(None) => break,
                Err(_) => break,
                _ => {}
            }
        }
        Err(PomaError::Network(format!("Timeout esperando respuesta CDP para {method}")))
    }

    pub async fn navigate(&self, port: u16, url: &str) -> PomaResult<CdpPageSnapshot> {
        let ws = Self::find_page_ws_url(port).await?;
        let _ = Self::send_cdp_command(
            &ws,
            1,
            "Page.navigate",
            serde_json::json!({ "url": url }),
        )
        .await?;
        tokio::time::sleep(Duration::from_millis(1200)).await;
        self.read_page_with_screenshot(port, true).await
    }

    pub async fn read_page_with_screenshot(
        &self,
        port: u16,
        include_screenshot: bool,
    ) -> PomaResult<CdpPageSnapshot> {
        let ws = Self::find_page_ws_url(port).await?;
        let eval_res = Self::send_cdp_command(
            &ws,
            2,
            "Runtime.evaluate",
            serde_json::json!({
                "expression": "JSON.stringify({ url: location.href, title: document.title || '', text: (document.body ? document.body.innerText : '').slice(0, 6000) })",
                "returnByValue": true
            }),
        )
        .await?;

        let raw_str = eval_res
            .pointer("/result/value")
            .and_then(|v| v.as_str())
            .unwrap_or("{}");
        let parsed: serde_json::Value = serde_json::from_str(raw_str).unwrap_or_default();

        let screenshot_base64 = if include_screenshot {
            Self::send_cdp_command(
                &ws,
                3,
                "Page.captureScreenshot",
                serde_json::json!({ "format": "png", "quality": 65 }),
            )
            .await
            .ok()
            .and_then(|r| r.get("data").and_then(|v| v.as_str()).map(str::to_string))
        } else {
            None
        };

        Ok(CdpPageSnapshot {
            url: parsed.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            title: parsed.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            text: parsed.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            screenshot_base64,
        })
    }

    pub async fn perform_action(&self, port: u16, spec: &CdpActionSpec) -> PomaResult<String> {
        let ws = Self::find_page_ws_url(port).await?;
        let selector_json = serde_json::to_string(spec.selector.as_deref().unwrap_or(""))?;
        let text_json = serde_json::to_string(spec.text.as_deref().unwrap_or(""))?;

        let expr = match spec.action.as_str() {
            "navigate" => {
                let u = spec.url.as_deref().unwrap_or("about:blank");
                let _ = Self::send_cdp_command(
                    &ws,
                    10,
                    "Page.navigate",
                    serde_json::json!({ "url": u }),
                )
                .await?;
                return Ok(format!("Navegado a {u}"));
            }
            "click" => format!(
                "(() => {{ const el = document.querySelector({selector_json}); if (!el) return 'NOT_FOUND'; el.click(); return 'CLICKED'; }})()"
            ),
            "fill" => format!(
                "(() => {{ const el = document.querySelector({selector_json}); if (!el) return 'NOT_FOUND'; el.focus(); el.value = {text_json}; el.dispatchEvent(new Event('input', {{ bubbles: true }})); el.dispatchEvent(new Event('change', {{ bubbles: true }})); return 'FILLED'; }})()"
            ),
            "submit" => format!(
                "(() => {{ const el = document.querySelector({selector_json}) || document.querySelector('form'); if (!el) return 'NOT_FOUND'; if (el.submit) el.submit(); else el.click(); return 'SUBMITTED'; }})()"
            ),
            "press_enter" => format!(
                "(() => {{ const el = ({selector_json} ? document.querySelector({selector_json}) : document.activeElement); if (!el) return 'NOT_FOUND'; el.dispatchEvent(new KeyboardEvent('keydown', {{ key: 'Enter', bubbles: true }})); el.dispatchEvent(new KeyboardEvent('keyup', {{ key: 'Enter', bubbles: true }})); return 'ENTER_SENT'; }})()"
            ),
            other => return Err(PomaError::Validation(format!("Acción de navegador no soportada: {other}"))),
        };

        let res = Self::send_cdp_command(
            &ws,
            11,
            "Runtime.evaluate",
            serde_json::json!({ "expression": expr, "returnByValue": true }),
        )
        .await?;
        let status = res
            .pointer("/result/value")
            .and_then(|v| v.as_str())
            .unwrap_or("UNKNOWN");
        if status == "NOT_FOUND" {
            return Err(PomaError::NotFound(format!(
                "No se encontró el selector '{}' en la página actual.",
                spec.selector.as_deref().unwrap_or("")
            )));
        }
        Ok(format!("Acción '{}' ejecutada ({status}).", spec.action))
    }
}

fn pick_free_port() -> PomaResult<u16> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    Ok(listener.local_addr()?.port())
}
