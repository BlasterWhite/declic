//! Analyse du flux `--output-format stream-json` de `claude -p`, ligne par ligne.
//!
//! Événements utiles (voir CLAUDE.md, « Milestone 0 findings ») :
//! - `system/init` : donne le `session_id` ;
//! - `stream_event` → `content_block_delta` / `text_delta` : texte à afficher ;
//! - `rate_limit_event` : `rate_limit_info.status` ;
//! - `result` : fin, avec `is_error` et `result`.
//!
//! Le message `assistant` complet répète les deltas : il est ignoré.
use serde_json::Value;

#[derive(Debug, PartialEq)]
pub enum Line {
    Session(String),
    Text(String),
    RateLimited(String),
    Result { is_error: bool, text: Option<String> },
    Ignored,
}

/// Analyse une ligne. Le `session_id` n'est renvoyé que pour `system/init`.
pub fn parse_line(line: &str) -> Line {
    let line = line.trim();
    if line.is_empty() {
        return Line::Ignored;
    }
    let Ok(ev) = serde_json::from_str::<Value>(line) else {
        return Line::Ignored;
    };
    let str_at = |v: &Value, path: &[&str]| -> Option<String> {
        path.iter().try_fold(v, |v, k| v.get(k))?.as_str().map(str::to_owned)
    };
    match ev.get("type").and_then(Value::as_str) {
        Some("system") if ev.get("subtype").and_then(Value::as_str) == Some("init") => {
            str_at(&ev, &["session_id"]).map_or(Line::Ignored, Line::Session)
        }
        Some("stream_event") => {
            let inner = &ev["event"];
            if inner["type"] == "content_block_delta" && inner["delta"]["type"] == "text_delta" {
                str_at(inner, &["delta", "text"]).map_or(Line::Ignored, Line::Text)
            } else {
                Line::Ignored
            }
        }
        Some("rate_limit_event") => match str_at(&ev, &["rate_limit_info", "status"]) {
            Some(s) if s != "allowed" && s != "allowed_warning" => Line::RateLimited(s),
            _ => Line::Ignored,
        },
        Some("result") => Line::Result {
            is_error: ev.get("is_error").and_then(Value::as_bool).unwrap_or(false),
            text: str_at(&ev, &["result"]),
        },
        _ => Line::Ignored,
    }
}

/// Erreur affichée dans un bandeau : titre court, puis ce qu'il faut faire.
#[derive(Debug, Clone, PartialEq)]
pub struct ErrorText {
    pub title: String,
    pub detail: String,
}

impl ErrorText {
    pub fn new(title: &str, detail: &str) -> Self {
        Self { title: title.into(), detail: detail.into() }
    }
}

/// Erreur compréhensible à partir de ce que la CLI a renvoyé (charte : tutoiement, sans jargon).
pub fn explain_error(detail: &str, rate_limited: Option<&str>) -> ErrorText {
    let d = detail.to_lowercase();
    if rate_limited.is_some() || d.contains("usage limit") || d.contains("rate limit") || d.contains("limit reached") {
        return ErrorText::new("Limite d'usage atteinte", "Ton abonnement a atteint sa limite pour le moment. Réessaie plus tard.");
    }
    if d.contains("login") || d.contains("log in") || d.contains("authenticat") || d.contains("api key")
        || d.contains("oauth")
    {
        return ErrorText::new("Claude Code n'est pas connecté", "Lance `claude login` dans un terminal, puis réessaie.");
    }
    if d.contains("enotfound") || d.contains("econnrefused") || d.contains("network")
        || d.contains("connection") || d.contains("fetch failed") || d.contains("timed out")
    {
        return ErrorText::new("Pas de connexion", "Vérifie le réseau, puis réessaie.");
    }
    let first = detail.lines().find(|l| !l.trim().is_empty()).unwrap_or("erreur inconnue");
    ErrorText::new("Claude Code a renvoyé une erreur", first.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Lignes réelles de `claude -p` 2.1.333 (abrégées).
    const INIT: &str = r#"{"type":"system","subtype":"init","cwd":"/tmp/x","session_id":"8acae748-3b70-4600-ac10-5eb7a6c09931","tools":[]}"#;
    const STATUS: &str = r#"{"type":"system","subtype":"status","status":"requesting","session_id":"8acae748-3b70-4600-ac10-5eb7a6c09931"}"#;
    const START: &str = r#"{"type":"stream_event","event":{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}},"session_id":"s"}"#;
    const DELTA: &str = r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"B. Réseau"}},"session_id":"s"}"#;
    const ASSISTANT: &str = r#"{"type":"assistant","message":{"content":[{"type":"text","text":"B. Réseau"}]},"session_id":"s"}"#;
    const RATE_OK: &str = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","rateLimitType":"five_hour"}}"#;
    const RATE_KO: &str = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected"}}"#;
    const RESULT: &str = r#"{"type":"result","subtype":"success","is_error":false,"result":"B. Réseau","duration_api_ms":900,"session_id":"s"}"#;
    const RESULT_ERR: &str = r#"{"type":"result","subtype":"error","is_error":true,"result":"Invalid API key · Please run /login"}"#;

    #[test]
    fn session_only_from_init() {
        assert_eq!(parse_line(INIT), Line::Session("8acae748-3b70-4600-ac10-5eb7a6c09931".into()));
        assert_eq!(parse_line(STATUS), Line::Ignored);
    }

    #[test]
    fn text_deltas_only() {
        assert_eq!(parse_line(START), Line::Ignored);
        assert_eq!(parse_line(DELTA), Line::Text("B. Réseau".into()));
        assert_eq!(parse_line(ASSISTANT), Line::Ignored, "le message complet ne doit pas être ré-affiché");
    }

    #[test]
    fn rate_limit() {
        assert_eq!(parse_line(RATE_OK), Line::Ignored);
        assert_eq!(parse_line(RATE_KO), Line::RateLimited("rejected".into()));
    }

    #[test]
    fn results() {
        assert_eq!(parse_line(RESULT), Line::Result { is_error: false, text: Some("B. Réseau".into()) });
        assert!(matches!(parse_line(RESULT_ERR), Line::Result { is_error: true, .. }));
    }

    #[test]
    fn garbage() {
        assert_eq!(parse_line(""), Line::Ignored);
        assert_eq!(parse_line("pas du json"), Line::Ignored);
        assert_eq!(parse_line("[1,2]"), Line::Ignored);
    }

    #[test]
    fn errors_explained() {
        assert!(explain_error("Invalid API key · Please run /login", None).detail.contains("claude login"));
        assert_eq!(explain_error("x", Some("rejected")).title, "Limite d'usage atteinte");
        assert_eq!(explain_error("getaddrinfo ENOTFOUND api.anthropic.com", None).title, "Pas de connexion");
        assert_eq!(explain_error("\nboom\nstack", None).detail, "boom");
    }
}
