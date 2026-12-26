use crate::error::{PomaError, PomaResult};
use crate::guardian::policy::detect_injection_signals;
use reqwest::Client;
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use std::time::Duration;
use url::Url;

const MAX_FETCH_BYTES: usize = 512 * 1024;
const MAX_EXTRACTED_CHARS: usize = 10_000;
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) PomaAI/0.5.0 Safari/537.36";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSearchResult {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebFetchResult {
    pub url: String,
    pub title: String,
    pub content: String,
    pub truncated: bool,
    pub untrusted_warning: bool,
    pub injection_signals: Vec<String>,
}

fn is_forbidden_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || (v4.octets()[0] == 100 && (64..=127).contains(&v4.octets()[1]))
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || ((v6.segments()[0] & 0xfe00) == 0xfc00) // unique local fc00::/7
                || ((v6.segments()[0] & 0xffc0) == 0xfe80) // link-local fe80::/10
        }
    }
}

/// Validates that a URL is strictly public HTTP/HTTPS and blocks SSRF targets
/// (localhost, loopback, private RFC1918, link-local metadata endpoints).
pub fn validate_public_http_url(raw: &str) -> PomaResult<Url> {
    let trimmed = raw.trim();
    let parsed = Url::parse(trimmed)
        .map_err(|e| PomaError::Validation(format!("URL inválida '{trimmed}': {e}")))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(PomaError::GuardianDenied(format!(
            "Esquema no permitido '{}'. Solo se admite http:// o https://.",
            parsed.scheme()
        )));
    }
    let Some(host) = parsed.host_str() else {
        return Err(PomaError::Validation("La URL no contiene un host válido.".into()));
    };
    let host_lower = host.trim_matches(['[', ']']).to_ascii_lowercase();
    if host_lower == "localhost"
        || host_lower.ends_with(".localhost")
        || host_lower.ends_with(".local")
        || host_lower.ends_with(".internal")
    {
        return Err(PomaError::GuardianDenied(
            "Acceso web bloqueado a direcciones locales o internas (protección SSRF).".into(),
        ));
    }
    if let Ok(ip) = host_lower.parse::<IpAddr>() {
        if is_forbidden_ip(ip) {
            return Err(PomaError::GuardianDenied(
                "Acceso web bloqueado a una IP privada o de loopback (protección SSRF).".into(),
            ));
        }
    }
    Ok(parsed)
}

async fn validate_dns_not_private(url: &Url) -> PomaResult<()> {
    let Some(host) = url.host_str() else {
        return Ok(());
    };
    let clean = host.trim_matches(['[', ']']);
    if clean.parse::<IpAddr>().is_ok() {
        return Ok(());
    }
    let port = url.port_or_known_default().unwrap_or(80);
    if let Ok(addrs) = tokio::net::lookup_host((clean, port)).await {
        for addr in addrs {
            if is_forbidden_ip(addr.ip()) {
                return Err(PomaError::GuardianDenied(
                    "El dominio resuelve a una IP privada o local (protección SSRF).".into(),
                ));
            }
        }
    }
    Ok(())
}

pub fn extract_clean_text_from_html(html: &str) -> (String, String, bool) {
    let doc = Html::parse_document(html);
    let title = Selector::parse("title")
        .ok()
        .and_then(|sel| doc.select(&sel).next())
        .map(|el| el.text().collect::<String>().trim().to_string())
        .unwrap_or_default();

    let mut out = String::new();
    if let Ok(sel) = Selector::parse("h1, h2, h3, p, li, pre, code, article, td, th") {
        for el in doc.select(&sel) {
            let chunk: String = el
                .text()
                .collect::<Vec<_>>()
                .join(" ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if chunk.len() < 3 {
                continue;
            }
            if out.len() + chunk.len() + 1 > MAX_EXTRACTED_CHARS {
                out.push_str("\n[...contenido truncado por eficiencia...]");
                return (title, out, true);
            }
            out.push_str(&chunk);
            out.push('\n');
        }
    }
    if out.trim().is_empty() {
        let fallback: String = doc
            .root_element()
            .text()
            .collect::<Vec<_>>()
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let truncated = fallback.chars().count() > MAX_EXTRACTED_CHARS;
        out = fallback.chars().take(MAX_EXTRACTED_CHARS).collect();
        return (title, out, truncated);
    }
    (title, out.trim().to_string(), false)
}

pub fn parse_duckduckgo_html(html: &str, max_results: usize) -> Vec<WebSearchResult> {
    let doc = Html::parse_document(html);
    let mut results = Vec::new();
    let Ok(item_sel) = Selector::parse(".result") else {
        return results;
    };
    let title_sel = Selector::parse(".result__a").ok();
    let snippet_sel = Selector::parse(".result__snippet").ok();

    for item in doc.select(&item_sel) {
        if results.len() >= max_results.clamp(1, 10) {
            break;
        }
        let Some(ref t_sel) = title_sel else { continue };
        let Some(a_el) = item.select(t_sel).next() else {
            continue;
        };
        let title = a_el
            .text()
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let raw_href = a_el.value().attr("href").unwrap_or("").trim();
        let url = unwrap_ddg_redirect(raw_href);
        if title.is_empty() || url.is_empty() {
            continue;
        }
        let snippet = snippet_sel
            .as_ref()
            .and_then(|s_sel| item.select(s_sel).next())
            .map(|el| {
                el.text()
                    .collect::<String>()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default();

        results.push(WebSearchResult {
            title,
            url,
            snippet,
        });
    }
    results
}

fn unwrap_ddg_redirect(raw: &str) -> String {
    let normalized = if raw.starts_with("//") {
        format!("https:{raw}")
    } else {
        raw.to_string()
    };
    if let Ok(parsed) = Url::parse(&normalized) {
        if let Some((_, uddg)) = parsed.query_pairs().find(|(k, _)| k == "uddg") {
            return uddg.into_owned();
        }
    }
    normalized
}

pub async fn web_search(query: &str, max_results: usize) -> PomaResult<Vec<WebSearchResult>> {
    let clean_q = query.trim();
    if clean_q.is_empty() {
        return Err(PomaError::Validation("Indica qué quieres buscar en Internet.".into()));
    }
    let client = Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(12))
        .user_agent(USER_AGENT)
        .build()?;

    let resp = client
        .get("https://html.duckduckgo.com/html/")
        .query(&[("q", clean_q)])
        .send()
        .await
        .map_err(|e| PomaError::Network(format!("Error al buscar en la web: {e}")))?;

    if !resp.status().is_success() {
        return Err(PomaError::Network(format!(
            "El buscador respondió HTTP {}.",
            resp.status()
        )));
    }
    let html = resp
        .text()
        .await
        .map_err(|e| PomaError::Network(format!("Error al leer resultados web: {e}")))?;
    Ok(parse_duckduckgo_html(&html, max_results))
}

pub async fn web_fetch(raw_url: &str) -> PomaResult<WebFetchResult> {
    let parsed = validate_public_http_url(raw_url)?;
    validate_dns_not_private(&parsed).await?;

    let client = Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(12))
        .user_agent(USER_AGENT)
        .build()?;

    let mut resp = client
        .get(parsed.clone())
        .send()
        .await
        .map_err(|e| PomaError::Network(format!("No se pudo abrir la página: {e}")))?;

    if !resp.status().is_success() {
        return Err(PomaError::Network(format!(
            "La página devolvió HTTP {}.",
            resp.status()
        )));
    }

    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();

    let mut bytes = Vec::new();
    let mut size_truncated = false;
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| PomaError::Network(format!("Error al descargar página: {e}")))?
    {
        if bytes.len() + chunk.len() > MAX_FETCH_BYTES {
            let take = MAX_FETCH_BYTES.saturating_sub(bytes.len());
            bytes.extend_from_slice(&chunk[..take]);
            size_truncated = true;
            break;
        }
        bytes.extend_from_slice(&chunk);
    }

    let raw_body = String::from_utf8_lossy(&bytes).into_owned();
    let (title, content, text_truncated) = if content_type.contains("html") || raw_body.contains("<html") {
        extract_clean_text_from_html(&raw_body)
    } else {
        let t = raw_body.chars().count() > MAX_EXTRACTED_CHARS;
        (
            parsed.host_str().unwrap_or("Documento").to_string(),
            raw_body.chars().take(MAX_EXTRACTED_CHARS).collect(),
            t,
        )
    };

    let signals: Vec<String> = detect_injection_signals(&content)
        .into_iter()
        .map(str::to_string)
        .collect();
    let untrusted_warning = !signals.is_empty();

    Ok(WebFetchResult {
        url: parsed.to_string(),
        title,
        content,
        truncated: size_truncated || text_truncated,
        untrusted_warning,
        injection_signals: signals,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ssrf_url_validation() {
        assert!(validate_public_http_url("https://example.com/docs").is_ok());
        assert!(validate_public_http_url("http://127.0.0.1:8080/secret").is_err());
        assert!(validate_public_http_url("http://localhost:11434/api/tags").is_err());
        assert!(validate_public_http_url("http://169.254.169.254/latest/meta-data/").is_err());
        assert!(validate_public_http_url("http://192.168.1.1/").is_err());
        assert!(validate_public_http_url("file:///etc/passwd").is_err());
    }

    #[test]
    fn test_extract_clean_text_and_ddg_parse() {
        let html = r#"
        <html><head><title>Guía Rust</title><script>alert(1)</script></head>
        <body><h1>Hola mundo</h1><p>Texto limpio para investigar.</p></body></html>"#;
        let (title, text, trunc) = extract_clean_text_from_html(html);
        assert_eq!(title, "Guía Rust");
        assert!(text.contains("Hola mundo"));
        assert!(text.contains("Texto limpio"));
        assert!(!text.contains("alert(1)"));
        assert!(!trunc);

        let ddg = r#"
        <div class="result">
          <a class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fdoc.rust-lang.org%2F">Rust Docs</a>
          <div class="result__snippet">Documentación oficial de Rust.</div>
        </div>"#;
        let parsed = parse_duckduckgo_html(ddg, 5);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].url, "https://doc.rust-lang.org/");
        assert_eq!(parsed[0].title, "Rust Docs");
    }
}
