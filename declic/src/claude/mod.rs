//! Accès à Claude derrière une interface commune (F19). Seul ce module sait quel mode est
//! utilisé : le reste de l'application ne voit que `Provider`, `Conversation` et `Event`.
mod api;
mod cli;
pub mod stream_json;

pub use stream_json::ErrorText;

use std::rc::Rc;

pub use api::{ClaudeApi, load_key, store_key};
pub use cli::{ClaudeCli, find_binary};

use crate::config::{AccessMode, Config};

/// Image jointe, prête à envoyer (déjà redimensionnée).
#[derive(Clone)]
pub struct Image {
    pub bytes: Vec<u8>,
    pub media_type: &'static str,
}

/// Un message de l'utilisateur : texte, et images éventuelles (F2, F8).
#[derive(Clone)]
pub struct Message {
    pub text: String,
    pub images: Vec<Image>,
}

#[derive(Debug)]
pub enum Event {
    /// Fragment de la réponse en cours.
    Text(String),
    /// Fin normale du tour : la conversation attend la suite (F15, F16).
    TurnDone,
    /// Le tour a été interrompu (Échap) ; la conversation continue.
    Interrupted,
    /// Le tour a échoué (la conversation peut continuer).
    Error(ErrorText),
    /// La conversation est terminée (processus arrêté) ; un nouveau message en ouvrira une autre.
    Closed,
}

pub type EventSink = Rc<dyn Fn(Event)>;

/// Une conversation : un tour à la fois, chaque `send` se termine par `TurnDone`,
/// `Interrupted` ou `Error`.
pub trait Conversation {
    fn send(&self, message: Message);
    /// Interrompt le tour en cours sans perdre la conversation (F9).
    fn interrupt(&self);
    fn close(&self);
    fn is_alive(&self) -> bool;
    fn model(&self) -> &str;
    /// Jeton pour reprendre la conversation plus tard depuis l'historique (F17), s'il existe.
    fn resume_token(&self) -> Option<String>;
}

pub trait Provider {
    /// « cli » ou « api » : un jeton de reprise ne sert qu'au mode qui l'a produit.
    fn access(&self) -> &'static str;
    /// Ouvre une conversation (sans rien envoyer à Claude), éventuellement reprise d'un jeton.
    fn start(&self, system_prompt: &str, model: &str, resume: Option<&str>, on_event: EventSink) -> Rc<dyn Conversation>;
}

pub fn provider_for(config: &Config) -> Rc<dyn Provider> {
    match config.access {
        AccessMode::Cli => Rc::new(ClaudeCli::new(config.claude_path.clone(), config.history)),
        AccessMode::Api => Rc::new(ClaudeApi),
    }
}

/// Oublie ce qu'un mode a stocké pour reprendre une conversation (historique effacé).
pub fn forget(access: &str, token: &str) {
    if access == "cli" {
        cli::forget_session(token);
    }
}
