//! Interpreta lo que se escribe en la barra de direcciones:
//! dirección web, página interna (utortment://...) o búsqueda.

/// (id, nombre, dirección base de búsqueda)
pub const ENGINES: &[(&str, &str, &str)] = &[
    ("duckduckgo", "DuckDuckGo", "https://duckduckgo.com/?q="),
    ("google", "Google", "https://www.google.com/search?q="),
    ("bing", "Bing", "https://www.bing.com/search?q="),
    ("brave", "Brave Search", "https://search.brave.com/search?q="),
];

fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub fn search_url(engine: &str, q: &str) -> String {
    let base = ENGINES
        .iter()
        .find(|e| e.0 == engine)
        .map(|e| e.2)
        .unwrap_or(ENGINES[0].2);
    format!("{}{}", base, encode(q))
}

/// `utortment://ajustes` -> Some("ajustes")
pub fn internal_name(url: &str) -> Option<&str> {
    url.strip_prefix("utortment://")
}

/// Some(true) = dirección local (se usa http), Some(false) = dominio (se usa https),
/// None = no parece una dirección.
fn host_kind(l: &str) -> Option<bool> {
    let host = l
        .split(|c: char| c == '/' || c == '?' || c == '#')
        .next()
        .unwrap_or("");
    let host = host.split(':').next().unwrap_or("");
    if host == "localhost" {
        return Some(true);
    }
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() == 4 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())) {
        return Some(true);
    }
    let ok = parts.len() >= 2
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        && parts
            .last()
            .map(|t| t.len() >= 2 && t.chars().all(|c| c.is_ascii_alphabetic()))
            .unwrap_or(false);
    if ok {
        Some(false)
    } else {
        None
    }
}

/// Convierte lo escrito en la barra en la dirección a abrir.
pub fn resolve_input(text: &str, engine: &str) -> String {
    let t = text.trim();
    if t.is_empty() {
        return "utortment://newtab".to_string();
    }
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("utortment://")
        || lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower == "about:blank"
    {
        return t.to_string();
    }
    // Por seguridad no se ejecutan javascript:, data: ni file: escritos a mano: se buscan.
    if lower.starts_with("javascript:") || lower.starts_with("data:") || lower.starts_with("file:") {
        return search_url(engine, t);
    }
    if !t.contains(' ') {
        if let Some(local) = host_kind(&lower) {
            return format!("{}://{}", if local { "http" } else { "https" }, t);
        }
    }
    search_url(engine, t)
}
