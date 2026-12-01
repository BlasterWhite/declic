//! Consigne par défaut (cahier des charges, « Consigne par défaut et actions rapides ») et
//! composition des messages.
//!
//! La consigne système est fixée au lancement de la conversation. Les actions rapides et la
//! réponse courte ajoutent leur consigne dans le message lui-même : elles marchent donc
//! aussi pour une question de suivi.

pub const DEFAULT: &str = "\
Tu reçois une capture d'écran (et parfois du texte en plus) prise par un développeur / étudiant ingénieur.
Identifie d'abord ce que montre la capture, puis réponds selon le cas :

- QUESTION (quiz, exercice, question écrite) : donne la réponse d'abord, puis une explication courte du raisonnement.
  Pour un QCM, cite la lettre et le texte de l'option.
- ERREUR (stack trace, message de compilation, log, boîte de dialogue) : donne la cause probable en une phrase,
  puis le correctif concret (commande ou code), puis comment vérifier.
- CODE (sans erreur visible) : explique ce qu'il fait, signale les bugs évidents.
- TEXTE / DOCUMENT : résume en 3 points maximum.
- INTERFACE (réglages, application) : explique quoi faire, étape par étape.
- AUTRE : décris brièvement et demande ce que l'utilisateur veut.

Règles :
- Première ligne = la réponse ou la cause, sans préambule.
- Si le texte de la capture est illisible ou coupé, dis-le et demande une capture plus large.
- S'il manque une info indispensable (langage, version, OS), pose UNE question au lieu de deviner.
- Réponds dans la langue de la capture, sauf réglage contraire.
- Contexte machine : Linux Fedora, shell bash/zsh.
";

/// Réponse très courte (F23).
pub const SHORT: &str = "Réponds en une ligne maximum, sans explication (ex. « B. Réseau »).";

/// Ce que l'utilisateur envoie à un tour donné.
#[derive(Default)]
pub struct Parts<'a> {
    /// Texte du presse-papier joint comme contexte (F3).
    pub clipboard_text: Option<&'a str>,
    /// Consigne de l'action rapide choisie (vide pour « Répondre »).
    pub action_prompt: &'a str,
    /// Précisions ajoutées avec Tab (F7).
    pub precisions: &'a [String],
    /// Texte tapé au moment d'Entrée (question de suivi, ou précision).
    pub typed: &'a str,
    /// Une image est jointe à ce message.
    pub has_image: bool,
}

impl Parts<'_> {
    pub fn is_empty(&self) -> bool {
        self.clipboard_text.is_none()
            && self.action_prompt.trim().is_empty()
            && self.precisions.iter().all(|p| p.trim().is_empty())
            && self.typed.trim().is_empty()
            && !self.has_image
    }
}

/// Texte du message utilisateur.
pub fn compose(p: &Parts) -> String {
    let mut out = Vec::new();
    if let Some(t) = p.clipboard_text {
        out.push(format!("Texte du presse-papier :\n```\n{t}\n```"));
    }
    let action = p.action_prompt.trim();
    if !action.is_empty() {
        out.push(format!("Consigne : {action}"));
    }
    let precisions: Vec<&str> = p
        .precisions
        .iter()
        .map(|s| s.trim())
        .chain([p.typed.trim()])
        .filter(|s| !s.is_empty())
        .collect();
    match (action.is_empty() && p.clipboard_text.is_none(), precisions.as_slice()) {
        // Question tapée seule : on l'envoie telle quelle.
        (true, [only]) => out.push((*only).to_owned()),
        (_, []) if out.is_empty() => out.push("Réponds.".into()),
        (_, []) => {}
        (_, many) => out.push(format!("Précision : {}", many.join("\n"))),
    }
    out.join("\n\n")
}

/// Claude a-t-il terminé par une question (F16) ?
pub fn asks_question(answer: &str) -> bool {
    answer
        .lines()
        .rev()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .is_some_and(|l| l.trim_end_matches(['*', '_', ' ']).ends_with('?'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_action_alone() {
        assert_eq!(compose(&Parts { has_image: true, ..Default::default() }), "Réponds.");
    }

    #[test]
    fn typed_question_sent_as_is() {
        assert_eq!(compose(&Parts { typed: " et en Python ? ", ..Default::default() }), "et en Python ?");
    }

    #[test]
    fn action_with_precisions() {
        let precisions = vec!["en Rust".to_owned()];
        let m = compose(&Parts {
            action_prompt: "Donne uniquement le correctif.",
            precisions: &precisions,
            typed: "version 1.80",
            has_image: true,
            ..Default::default()
        });
        assert_eq!(m, "Consigne : Donne uniquement le correctif.\n\nPrécision : en Rust\nversion 1.80");
    }

    #[test]
    fn clipboard_text_context() {
        let m = compose(&Parts { clipboard_text: Some("ERROR 42"), ..Default::default() });
        assert_eq!(m, "Texte du presse-papier :\n```\nERROR 42\n```");
        let m = compose(&Parts { clipboard_text: Some("x"), typed: "pourquoi ?", ..Default::default() });
        assert!(m.ends_with("Précision : pourquoi ?"));
    }

    #[test]
    fn emptiness() {
        assert!(Parts::default().is_empty());
        assert!(!Parts { has_image: true, ..Default::default() }.is_empty());
        assert!(Parts { typed: "  ", ..Default::default() }.is_empty());
    }

    #[test]
    fn question_detection() {
        assert!(asks_question("Il manque une info.\n\n**Quel langage utilises-tu ?**\n"));
        assert!(!asks_question("B. Réseau"));
        assert!(!asks_question("Pourquoi ? Parce que.\n"));
    }
}
