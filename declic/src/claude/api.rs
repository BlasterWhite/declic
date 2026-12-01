//! Mode B : l'API Messages avec une clé API (paiement à l'usage).
//!
//! Requête HTTP en streaming (SSE) dans un fil à part (`ureq`, bloquant) ; les événements
//! reviennent au fil GTK par un canal. L'API est sans état : la conversation garde la liste
//! des messages et la renvoie à chaque tour, en ajoutant la réponse telle quelle (blocs de
//! réflexion compris, à renvoyer sans modification). Pour Sonnet 5.5 et Opus 5.5, le repli
//! côté serveur (`fallbacks: "default"`) est activé : une demande déclinée par les filtres de
//! sécurité est reprise par un autre modèle au lieu de s'arrêter.
//!
//! La clé est rangée dans le trousseau du système (Secret Service, via `secret-tool`),
//! jamais dans le fichier de réglages.
use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use base64::Engine;
use gtk4::glib;
use serde_json::{Value, json};

use super::{Conversation, ErrorText, Event, EventSink, Message, Provider};

const API_URL: &str = "https://api.anthropic.com/v1/messages";
const API_VERSION: &str = "2026-10-21";
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
const MAX_TOKENS: u32 = 64000;

/// Nom court de la config → identifiant de modèle de l'API.
pub fn model_id(model: &str) -> &str {
    match model {
        "haiku" => "claude-haiku-5-5",
        "sonnet" => "claude-sonnet-5-5",
        "opus" => "claude-opus-5-5",
        other => other,
    }
}

/// Le repli côté serveur existe pour Sonnet 5.5 et Opus 5.5 (pas pour Haiku 5.5).
fn supports_fallback(model_id: &str) -> bool {
    matches!(model_id, "claude-sonnet-5-5" | "claude-opus-5-5")
}

// ---------------------------------------------------------------------- trousseau

const SECRET_ATTRS: [&str; 4] = ["application", "fr.declic.Declic", "kind", "anthropic-api-key"];

/// Clé API rangée dans le trousseau, si elle existe.
pub fn load_key() -> Option<String> {
    let out = Command::new("secret-tool").arg("lookup").args(SECRET_ATTRS).output().ok()?;
    let key = String::from_utf8(out.stdout).ok()?.trim().to_owned();
    (out.status.success() && !key.is_empty()).then_some(key)
}

/// Range la clé dans le trousseau (remplace l'ancienne).
pub fn store_key(key: &str) -> Result<(), String> {
    let mut child = Command::new("secret-tool")
        .args(["store", "--label=Déclic : clé API Anthropic"])
        .args(SECRET_ATTRS)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("secret-tool introuvable (paquet libsecret) : {e}"))?;
    child.stdin.take().ok_or("stdin")?.write_all(key.trim().as_bytes()).map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_owned()) }
}

// ---------------------------------------------------------------------- requête

/// Ce que le fil HTTP renvoie au fil GTK.
enum Chunk {
    Start(usize, Value),
    Delta(usize, Value),
    Stop(Option<String>),
    Error(ErrorText),
    Interrupted,
    End,
}

/// Erreur lisible à partir du statut HTTP et du corps `{"type":"error","error":{...}}`.
pub fn explain_http(status: u16, body: &str) -> ErrorText {
    let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let kind = v["error"]["type"].as_str().unwrap_or_default();
    let message = v["error"]["message"].as_str().unwrap_or(body).trim().to_owned();
    match (status, kind) {
        (401, _) | (_, "authentication_error") => {
            ErrorText::new("Clé API refusée", "Vérifie ta clé dans les Réglages (Ctrl+,).")
        }
        (402, _) | (_, "billing_error") => {
            ErrorText::new("Problème de facturation", "Vérifie ton compte sur platform.claude.com.")
        }
        (429, _) | (_, "rate_limit_error") => ErrorText::new("Limite d'usage atteinte", "Réessaie dans un moment."),
        (529, _) | (_, "overloaded_error") => ErrorText::new("Claude est surchargé", "Réessaie dans un moment."),
        (500..=599, _) | (_, "api_error") => ErrorText::new("Erreur du service", "Réessaie dans un moment."),
        (404, _) | (_, "not_found_error") => ErrorText::new("Modèle indisponible", &message),
        (403, _) | (_, "permission_error") => ErrorText::new("Accès refusé", &message),
        _ => ErrorText::new("Requête refusée", &message),
    }
}

fn stream(body: Value, fallback: bool, cancel: Arc<AtomicBool>, tx: async_channel::Sender<Chunk>) {
    let send = |c: Chunk| {
        let _ = tx.send_blocking(c);
    };
    let Some(key) = load_key() else {
        return send(Chunk::Error(ErrorText::new(
            "Pas de clé API",
            "Ajoute ta clé dans les Réglages (Ctrl+,), ou repasse en mode Claude Code.",
        )));
    };
    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
    let mut request = agent
        .post(API_URL)
        .header("x-api-key", &key)
        .header("anthropic-version", API_VERSION)
        .header("content-type", "application/json");
    if fallback {
        request = request.header("anthropic-beta", FALLBACK_BETA);
    }
    let response = match request.send_json(&body) {
        Ok(r) => r,
        Err(_) => return send(Chunk::Error(ErrorText::new("Pas de connexion", "Vérifie le réseau, puis réessaie."))),
    };
    let status = response.status().as_u16();
    if status != 200 {
        let text = response.into_body().read_to_string().unwrap_or_default();
        return send(Chunk::Error(explain_http(status, &text)));
    }
    let reader = BufReader::new(response.into_body().into_reader());
    let mut stop_reason = None;
    for line in reader.lines() {
        if cancel.load(Ordering::Relaxed) {
            return send(Chunk::Interrupted);
        }
        let Ok(line) = line else {
            return send(Chunk::Error(ErrorText::new("Connexion coupée", "Réessaie.")));
        };
        let Some(data) = line.strip_prefix("data:") else { continue };
        let Ok(event) = serde_json::from_str::<Value>(data.trim()) else { continue };
        let index = event["index"].as_u64().unwrap_or(0) as usize;
        match event["type"].as_str().unwrap_or_default() {
            "content_block_start" => send(Chunk::Start(index, event["content_block"].clone())),
            "content_block_delta" => send(Chunk::Delta(index, event["delta"].clone())),
            "message_delta" => {
                if let Some(r) = event["delta"]["stop_reason"].as_str() {
                    stop_reason = Some(r.to_owned());
                }
            }
            "error" => {
                let kind = event["error"]["type"].as_str().unwrap_or_default();
                let status = if kind == "overloaded_error" { 529 } else { 500 };
                return send(Chunk::Error(explain_http(status, &event.to_string())));
            }
            "message_stop" => break,
            _ => {}
        }
    }
    if cancel.load(Ordering::Relaxed) {
        return send(Chunk::Interrupted);
    }
    send(Chunk::Stop(stop_reason));
    send(Chunk::End);
}

// ---------------------------------------------------------------------- conversation

/// Message utilisateur au format de l'API : images (base64), puis le texte.
pub fn user_message(m: &Message) -> Value {
    let mut content: Vec<Value> = m
        .images
        .iter()
        .map(|img| {
            json!({
                "type": "image",
                "source": {
                    "type": "base64",
                    "media_type": img.media_type,
                    "data": base64::engine::general_purpose::STANDARD.encode(&img.bytes),
                }
            })
        })
        .collect();
    content.push(json!({ "type": "text", "text": m.text }));
    json!({ "role": "user", "content": content })
}

/// Copie pour l'historique : les images deviennent une mention (trop lourdes à garder), et
/// les blocs de réflexion sont retirés (liés à l'historique exact, ils ne seraient plus valides).
pub fn history_copy(messages: &[Value]) -> Vec<Value> {
    messages
        .iter()
        .map(|m| {
            let content: Vec<Value> = m["content"]
                .as_array()
                .map(|blocks| {
                    blocks
                        .iter()
                        .filter(|b| b["type"] != "thinking" && b["type"] != "redacted_thinking")
                        .map(|b| {
                            if b["type"] == "image" {
                                json!({ "type": "text", "text": "(capture d'écran envoyée, non conservée dans l'historique)" })
                            } else {
                                b.clone()
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            json!({ "role": m["role"], "content": content })
        })
        .filter(|m| m["content"].as_array().is_some_and(|c| !c.is_empty()))
        .collect()
}

pub struct ClaudeApi;

struct ApiConversation {
    model: String,
    system: String,
    messages: Rc<RefCell<Vec<Value>>>,
    on_event: EventSink,
    cancel: RefCell<Option<Arc<AtomicBool>>>,
    alive: Cell<bool>,
}

impl Provider for ClaudeApi {
    fn access(&self) -> &'static str {
        "api"
    }

    fn start(&self, system_prompt: &str, model: &str, resume: Option<&str>, on_event: EventSink) -> Rc<dyn Conversation> {
        let messages = resume.and_then(|r| serde_json::from_str::<Vec<Value>>(r).ok()).unwrap_or_default();
        Rc::new(ApiConversation {
            model: model.into(),
            system: system_prompt.into(),
            messages: Rc::new(RefCell::new(messages)),
            on_event,
            cancel: RefCell::new(None),
            alive: Cell::new(true),
        })
    }
}

impl Conversation for ApiConversation {
    fn send(&self, message: Message) {
        self.messages.borrow_mut().push(user_message(&message));
        let id = model_id(&self.model).to_owned();
        let fallback = supports_fallback(&id);
        let mut body = json!({
            "model": id,
            "max_tokens": MAX_TOKENS,
            "stream": true,
            "system": self.system,
            "messages": *self.messages.borrow(),
            // Réponses rapides : le menu vise le premier mot en moins de 2 s.
            "output_config": { "effort": "low" },
        });
        if fallback {
            body["fallbacks"] = json!("default");
        }
        let cancel = Arc::new(AtomicBool::new(false));
        *self.cancel.borrow_mut() = Some(cancel.clone());
        let (tx, rx) = async_channel::unbounded();
        std::thread::spawn(move || stream(body, fallback, cancel, tx));

        let (messages, on_event) = (self.messages.clone(), self.on_event.clone());
        glib::spawn_future_local(async move {
            let mut blocks: Vec<Value> = Vec::new();
            let mut stop_reason = None;
            while let Ok(chunk) = rx.recv().await {
                match chunk {
                    Chunk::Start(i, block) => {
                        if blocks.len() <= i {
                            blocks.resize(i + 1, Value::Null);
                        }
                        if let Some(t) = block["text"].as_str().filter(|t| !t.is_empty() && block["type"] == "text") {
                            on_event(Event::Text(t.to_owned()));
                        }
                        blocks[i] = block;
                    }
                    Chunk::Delta(i, delta) => {
                        let Some(block) = blocks.get_mut(i) else { continue };
                        let append = |block: &mut Value, field: &str, value: &str| {
                            let current = block[field].as_str().unwrap_or_default().to_owned();
                            block[field] = json!(current + value);
                        };
                        match delta["type"].as_str().unwrap_or_default() {
                            "text_delta" => {
                                let text = delta["text"].as_str().unwrap_or_default();
                                append(block, "text", text);
                                on_event(Event::Text(text.to_owned()));
                            }
                            "thinking_delta" => append(block, "thinking", delta["thinking"].as_str().unwrap_or_default()),
                            "signature_delta" => {
                                block["signature"] = delta["signature"].clone();
                            }
                            _ => {}
                        }
                    }
                    Chunk::Stop(r) => stop_reason = r,
                    Chunk::Error(e) => {
                        // Le message n'a pas eu de réponse : « Réessayer » le renverra.
                        messages.borrow_mut().pop();
                        on_event(Event::Error(e));
                        return;
                    }
                    Chunk::Interrupted => {
                        // On garde le texte déjà reçu (sans la réflexion, incomplète).
                        let text: Vec<Value> =
                            blocks.into_iter().filter(|b| b["type"] == "text" && b["text"] != "").collect();
                        if text.is_empty() {
                            messages.borrow_mut().pop();
                        } else {
                            messages.borrow_mut().push(json!({ "role": "assistant", "content": text }));
                        }
                        on_event(Event::Interrupted);
                        return;
                    }
                    Chunk::End => {
                        if stop_reason.as_deref() == Some("refusal") {
                            messages.borrow_mut().pop();
                            on_event(Event::Error(ErrorText::new(
                                "Claude a décliné cette demande",
                                "Reformule ta demande, ou essaie un autre modèle.",
                            )));
                            return;
                        }
                        let content: Vec<Value> = blocks.into_iter().filter(|b| !b.is_null()).collect();
                        messages.borrow_mut().push(json!({ "role": "assistant", "content": content }));
                        on_event(Event::TurnDone);
                        return;
                    }
                }
            }
        });
    }

    fn interrupt(&self) {
        if let Some(c) = self.cancel.borrow().as_ref() {
            c.store(true, Ordering::Relaxed);
        }
    }

    fn close(&self) {
        self.interrupt();
        self.alive.set(false);
    }

    fn is_alive(&self) -> bool {
        self.alive.get()
    }

    fn model(&self) -> &str {
        &self.model
    }

    fn resume_token(&self) -> Option<String> {
        let copy = history_copy(&self.messages.borrow());
        (!copy.is_empty()).then(|| serde_json::to_string(&copy).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::claude::Image;

    #[test]
    fn models_and_fallback() {
        assert_eq!(model_id("sonnet"), "claude-sonnet-5-5");
        assert_eq!(model_id("claude-opus-5-5"), "claude-opus-5-5");
        assert!(supports_fallback("claude-opus-5-5") && !supports_fallback("claude-haiku-5-5"));
    }

    #[test]
    fn user_message_images_first() {
        let m = user_message(&Message {
            text: "Réponds.".into(),
            images: vec![Image { bytes: vec![1, 2, 3], media_type: "image/png" }],
        });
        assert_eq!(m["content"][0]["source"]["data"], "AQID");
        assert_eq!(m["content"][1]["text"], "Réponds.");
    }

    #[test]
    fn history_copy_drops_images_and_thinking() {
        let messages = vec![
            json!({"role": "user", "content": [{"type": "image", "source": {}}, {"type": "text", "text": "Q"}]}),
            json!({"role": "assistant", "content": [{"type": "thinking", "thinking": "", "signature": "x"}, {"type": "text", "text": "R"}]}),
        ];
        let copy = history_copy(&messages);
        assert_eq!(copy[0]["content"][0]["type"], "text");
        assert_eq!(copy[1]["content"].as_array().unwrap().len(), 1);
        assert_eq!(copy[1]["content"][0]["text"], "R");
    }

    #[test]
    fn http_errors() {
        let body = r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#;
        assert_eq!(explain_http(401, body).title, "Clé API refusée");
        assert_eq!(explain_http(529, "").title, "Claude est surchargé");
        assert_eq!(explain_http(400, r#"{"error":{"type":"invalid_request_error","message":"bad"}}"#).detail, "bad");
    }
}
