//! Réglages dans `~/.config/declic/config.toml` (F19, F20).
//!
//! Toutes les clés sont facultatives : une clé absente prend sa valeur par défaut, et les
//! actions rapides par défaut sont celles du cahier des charges. Ajouter une action ne
//! demande pas de recompiler.
use std::path::PathBuf;

use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AccessMode {
    /// CLI Claude Code connectée à l'abonnement (défaut).
    #[default]
    Cli,
    /// Clé API (jalon 3).
    Api,
}

pub const MODELS: [&str; 3] = ["haiku", "sonnet", "opus"];

/// Langue des réponses (F21).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    /// Celle de la capture (défaut).
    #[default]
    Capture,
    /// Toujours en français.
    Fr,
}

/// Action rapide (F7) : consigne ajoutée au message, raccourci et modèle facultatifs.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Action {
    pub name: String,
    #[serde(default)]
    pub prompt: String,
    /// Sous-titre affiché sous le nom dans le menu.
    #[serde(default)]
    pub description: String,
    /// Icône symbolique (« declic-repondre-symbolic »… ou une icône d'Adwaita).
    pub icon: Option<String>,
    /// Réponse très courte : affichée en grand, avec la pastille « Réponse courte » (F23).
    #[serde(default)]
    pub short: bool,
    /// Raccourci au format GTK, ex. "<Control>Return" ou "<Alt>t".
    pub shortcut: Option<String>,
    /// Modèle utilisé si l'action ouvre la conversation.
    pub model: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub access: AccessMode,
    pub model: String,
    /// Chemin de la CLI `claude` si elle n'est pas trouvée automatiquement.
    pub claude_path: Option<String>,
    /// Raccourci proposé au portail GlobalShortcuts (syntaxe XDG, ex. "LOGO+c").
    pub shortcut: String,
    /// Lancer la CLI dès l'ouverture du menu (sans rien envoyer) pour gagner son temps de démarrage.
    pub prewarm: bool,
    /// Consigne système ; vide = consigne par défaut du cahier des charges.
    pub prompt: String,
    /// La première action est celle d'Entrée sur un champ vide.
    pub actions: Vec<Action>,
    /// Langue des réponses (F21).
    pub language: Language,
    /// Entrée sur un champ vide lance la réponse courte plutôt que « Répondre ».
    pub short_by_default: bool,
    /// Garder les 50 dernières conversations (F17).
    pub history: bool,
    /// Icône dans la zone de notification (F22).
    pub tray: bool,
    /// Raccourci « capture puis menu » (F5), syntaxe XDG.
    pub capture_shortcut: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            access: AccessMode::Cli,
            model: "sonnet".into(),
            claude_path: None,
            shortcut: "LOGO+c".into(),
            prewarm: true,
            prompt: String::new(),
            actions: default_actions(),
            language: Language::Capture,
            short_by_default: false,
            history: true,
            tray: true,
            capture_shortcut: "LOGO+SHIFT+c".into(),
        }
    }
}

impl Config {
    /// Consigne système, avec la règle de langue réglée (F21).
    pub fn system_prompt(&self) -> String {
        let base = if self.prompt.trim().is_empty() { crate::prompt::DEFAULT } else { &self.prompt };
        match self.language {
            Language::Capture => base.to_owned(),
            Language::Fr => {
                let rule = "- Réponds dans la langue de la capture, sauf réglage contraire.";
                if base.contains(rule) {
                    base.replace(rule, "- Réponds toujours en français, quelle que soit la langue de la capture.")
                } else {
                    format!("{}\n\nRéponds toujours en français.\n", base.trim_end())
                }
            }
        }
    }

    /// Action d'Entrée sur un champ vide.
    pub fn default_action(&self) -> usize {
        if self.short_by_default {
            self.actions.iter().position(|a| a.short).unwrap_or(0)
        } else {
            0
        }
    }
}

fn action(name: &str, description: &str, icon: &str, prompt: &str) -> Action {
    Action {
        name: name.into(),
        prompt: prompt.into(),
        description: description.into(),
        icon: Some(icon.into()),
        short: false,
        shortcut: None,
        model: None,
    }
}

/// Actions par défaut, dans l'ordre des maquettes (design-system/, maquettes/01).
pub fn default_actions() -> Vec<Action> {
    vec![
        action("Répondre", "Consigne par défaut : question, erreur, code…", "declic-repondre-symbolic", ""),
        Action {
            short: true,
            shortcut: Some("<Control>Return".into()),
            ..action("Réponse courte", "Seulement la réponse, sans explication", "declic-court-symbolic", crate::prompt::SHORT)
        },
        action("Corriger l'erreur", "Donne uniquement le correctif, prêt à copier", "declic-corriger-symbolic",
            "Donne uniquement le correctif, prêt à copier."),
        action("Expliquer simplement", "Comme à un débutant, avec une analogie", "declic-expliquer-symbolic",
            "Explique comme à un débutant, avec une analogie."),
        action("Extraire le texte", "Recopie le texte de l'image tel quel", "declic-texte-symbolic",
            "Recopie le texte de l'image tel quel, sans commentaire."),
        action("Traduire", "En français, ou en anglais si c'est déjà du français", "preferences-desktop-locale-symbolic",
            "Traduis en français (ou en anglais si c'est déjà en français)."),
        action("Résumer", "En 3 points maximum", "view-list-bullet-symbolic", "Résume en 3 points maximum."),
        action("Commenter le code", "Réécrit le code avec des commentaires", "text-editor-symbolic",
            "Réécris le code avec des commentaires."),
        action("Convertir en CSV", "Convertit le tableau de l'image en CSV", "x-office-spreadsheet-symbolic",
            "Convertis le tableau de l'image en CSV, dans un bloc de code."),
    ]
}

const TEMPLATE_V2: &str = r#"# Réglages de Déclic — toutes les clés sont facultatives.

# Accès à Claude : "cli" (Claude Code connecté à l'abonnement) ou "api" (clé API, jalon 3)
access = "cli"

# Modèle par défaut : "haiku", "sonnet" ou "opus" (Ctrl+M le change avant la première question)
model = "sonnet"

# Raccourci global proposé à GNOME (il peut être modifié dans Paramètres > Clavier)
shortcut = "LOGO+c"

# Lancer Claude Code dès l'ouverture du menu (rien n'est envoyé avant Entrée)
prewarm = true

# Chemin de la CLI si elle n'est pas dans le PATH ni dans ~/.local/bin
# claude_path = "/chemin/vers/claude"

# Consigne système. Absente ou vide : consigne par défaut du cahier des charges.
# prompt = """
# Tu reçois une capture d'écran…
# """

# Actions rapides (F7) : filtrées en tapant, Entrée exécute la sélection.
# La première est l'action par défaut (Entrée sur un champ vide).
# shortcut : raccourci GTK facultatif ("<Control>Return", "<Alt>t"…) ; model : modèle facultatif.

[[actions]]
name = "Répondre"
prompt = ""

[[actions]]
name = "Expliquer simplement"
prompt = "Explique comme à un débutant, avec une analogie."

[[actions]]
name = "Corriger l'erreur"
prompt = "Donne uniquement le correctif, prêt à copier."

[[actions]]
name = "Extraire le texte"
prompt = "Recopie le texte de l'image tel quel, sans commentaire."

[[actions]]
name = "Traduire"
prompt = "Traduis en français (ou en anglais si c'est déjà en français)."

[[actions]]
name = "Résumer"
prompt = "Résume en 3 points maximum."

[[actions]]
name = "Code → commenter"
prompt = "Réécris le code avec des commentaires."

[[actions]]
name = "Tableau → CSV"
prompt = "Convertis le tableau de l'image en CSV, dans un bloc de code."

[[actions]]
name = "Réponse courte"
prompt = "Réponds en une ligne maximum, sans explication (ex. « B. Réseau »)."
shortcut = "<Control>Return"
"#;

const TEMPLATE: &str = r#"# Réglages de Déclic — toutes les clés sont facultatives.

# Accès à Claude : "cli" (Claude Code connecté à l'abonnement) ou "api" (clé API, jalon 3)
access = "cli"

# Modèle par défaut : "haiku", "sonnet" ou "opus" (Ctrl+M le change avant la première question)
model = "sonnet"

# Raccourci global proposé à GNOME (il peut être modifié dans Paramètres > Clavier)
shortcut = "LOGO+c"

# Lancer Claude Code dès l'ouverture du menu (rien n'est envoyé avant Entrée)
prewarm = true

# Langue des réponses : "capture" (celle de la capture) ou "fr" (toujours en français)
language = "capture"

# Entrée sur un champ vide lance la réponse courte plutôt que « Répondre »
short_by_default = false

# Garder les 50 dernières conversations sur cet ordinateur (Ctrl+H pour les rouvrir)
history = true

# Icône dans la zone de notification (extension AppIndicator sous GNOME)
tray = true

# Raccourci « capture puis menu » : lance l'outil de capture, puis ouvre le menu
capture_shortcut = "LOGO+SHIFT+c"

# Chemin de la CLI si elle n'est pas dans le PATH ni dans ~/.local/bin
# claude_path = "/chemin/vers/claude"

# Consigne système. Absente ou vide : consigne par défaut du cahier des charges.
# prompt = """
# Tu reçois une capture d'écran…
# """

# Actions rapides (F7) : filtrées en tapant, Entrée exécute la sélection.
# La première est l'action par défaut (Entrée sur un champ vide).
#   description : sous-titre dans le menu ;  icon : icône symbolique (Déclic ou Adwaita)
#   shortcut : raccourci GTK facultatif ("<Control>Return", "<Alt>t"…) ;  model : modèle facultatif
#   short = true : réponse très courte, affichée en grand

[[actions]]
name = "Répondre"
description = "Consigne par défaut : question, erreur, code…"
icon = "declic-repondre-symbolic"
prompt = ""

[[actions]]
name = "Réponse courte"
description = "Seulement la réponse, sans explication"
icon = "declic-court-symbolic"
prompt = "Réponds en une ligne maximum, sans explication (ex. « B. Réseau »)."
shortcut = "<Control>Return"
short = true

[[actions]]
name = "Corriger l'erreur"
description = "Donne uniquement le correctif, prêt à copier"
icon = "declic-corriger-symbolic"
prompt = "Donne uniquement le correctif, prêt à copier."

[[actions]]
name = "Expliquer simplement"
description = "Comme à un débutant, avec une analogie"
icon = "declic-expliquer-symbolic"
prompt = "Explique comme à un débutant, avec une analogie."

[[actions]]
name = "Extraire le texte"
description = "Recopie le texte de l'image tel quel"
icon = "declic-texte-symbolic"
prompt = "Recopie le texte de l'image tel quel, sans commentaire."

[[actions]]
name = "Traduire"
description = "En français, ou en anglais si c'est déjà du français"
icon = "preferences-desktop-locale-symbolic"
prompt = "Traduis en français (ou en anglais si c'est déjà en français)."

[[actions]]
name = "Résumer"
description = "En 3 points maximum"
icon = "view-list-bullet-symbolic"
prompt = "Résume en 3 points maximum."

[[actions]]
name = "Commenter le code"
description = "Réécrit le code avec des commentaires"
icon = "text-editor-symbolic"
prompt = "Réécris le code avec des commentaires."

[[actions]]
name = "Convertir en CSV"
description = "Convertit le tableau de l'image en CSV"
icon = "x-office-spreadsheet-symbolic"
prompt = "Convertis le tableau de l'image en CSV, dans un bloc de code."
"#;

/// Modèle du jalon 1 : remplacé tel quel par le nouveau s'il n'a pas été modifié.
const TEMPLATE_V1: &str = r#"# Réglages de Déclic

# Accès à Claude : "cli" (Claude Code connecté à l'abonnement) ou "api" (clé API, jalon 3)
access = "cli"

# Modèle par défaut : "haiku", "sonnet" ou "opus" (Ctrl+M change le modèle dans le menu)
model = "sonnet"

# Raccourci global proposé à GNOME (il peut être modifié dans Paramètres > Clavier)
shortcut = "LOGO+c"

# Chemin de la CLI si elle n'est pas dans le PATH ni dans ~/.local/bin
# claude_path = "/chemin/vers/claude"
"#;

pub fn path() -> PathBuf {
    gtk4::glib::user_config_dir().join("declic").join("config.toml")
}

/// Charge la config (et crée le fichier commenté s'il n'existe pas).
/// En cas d'erreur, renvoie la config par défaut et le message à afficher.
pub fn load() -> (Config, Option<String>) {
    let path = path();
    let text = match std::fs::read_to_string(&path) {
        // Modèles des jalons précédents jamais modifiés : remplacés par le nouveau.
        Ok(t) if t == TEMPLATE_V1 || t == TEMPLATE_V2 => {
            let _ = std::fs::write(&path, TEMPLATE);
            TEMPLATE.to_owned()
        }
        Ok(t) => t,
        Err(_) => {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(&path, TEMPLATE);
            TEMPLATE.to_owned()
        }
    };
    match parse(&text) {
        Ok(c) => (c, None),
        Err(e) => (Config::default(), Some(format!("{} : {e}", path.display()))),
    }
}

/// Change une clé du fichier de réglages en gardant le reste (commentaires compris).
pub fn set_value(key: &str, value: impl Into<toml_edit::Value>) -> Result<(), String> {
    let path = path();
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| TEMPLATE.to_owned());
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
    doc[key] = toml_edit::value(value);
    let new = doc.to_string();
    parse(&new)?;
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(&path, new).map_err(|e| e.to_string())
}

fn valid_model(m: &str) -> bool {
    MODELS.contains(&m) || m.starts_with("claude-")
}

pub fn parse(text: &str) -> Result<Config, String> {
    let c: Config = toml::from_str(text).map_err(|e| e.message().to_owned())?;
    if !valid_model(&c.model) {
        return Err(format!("modèle inconnu « {} » (haiku, sonnet, opus)", c.model));
    }
    if c.actions.is_empty() {
        return Err("il faut au moins une action dans [[actions]]".into());
    }
    for a in &c.actions {
        if a.name.trim().is_empty() {
            return Err("une action n'a pas de nom".into());
        }
        if let Some(m) = &a.model
            && !valid_model(m)
        {
            return Err(format!("action « {} » : modèle inconnu « {m} »", a.name));
        }
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_equals_defaults() {
        let c = parse(TEMPLATE).unwrap();
        assert_eq!(c.access, AccessMode::Cli);
        assert_eq!(c.model, "sonnet");
        assert!(c.prewarm);
        assert_eq!(c.actions, default_actions(), "le modèle de config doit refléter les actions par défaut");
        assert_eq!(c.system_prompt(), crate::prompt::DEFAULT);
        assert_eq!(c.language, Language::Capture);
        assert!(c.history && c.tray && !c.short_by_default);
        assert_eq!(c.capture_shortcut, "LOGO+SHIFT+c");
    }

    #[test]
    fn old_templates_still_valid() {
        assert_eq!(parse(TEMPLATE_V1).unwrap().actions, default_actions());
        assert_eq!(parse(TEMPLATE_V2).unwrap().actions.len(), 9);
    }

    #[test]
    fn partial_and_invalid() {
        assert_eq!(parse("model = \"opus\"").unwrap().model, "opus");
        assert_eq!(parse("access = \"api\"").unwrap().access, AccessMode::Api);
        assert!(parse("model = \"gpt\"").is_err());
        assert!(parse("modele = \"opus\"").is_err(), "clé inconnue refusée");
        assert!(parse("actions = []").is_err());
        assert!(parse("[[actions]]\nname = \"X\"\nmodel = \"gpt\"").is_err());
        assert!(parse("[[actions]]\nname = \"X\"\nconsigne = \"y\"").is_err());
    }

    #[test]
    fn language_and_short_default() {
        let c = parse("language = \"fr\"\nshort_by_default = true").unwrap();
        assert!(c.system_prompt().contains("Réponds toujours en français"));
        assert!(!c.system_prompt().contains("langue de la capture, sauf"));
        assert_eq!(c.actions[c.default_action()].name, "Réponse courte");
        let custom = parse("language = \"fr\"\nprompt = \"Sois bref.\"").unwrap();
        assert!(custom.system_prompt().ends_with("Réponds toujours en français.\n"));
    }

    #[test]
    fn custom_actions_and_prompt() {
        let c = parse("prompt = \"Sois bref.\"\n[[actions]]\nname = \"Haïku\"\nprompt = \"En haïku.\"\nmodel = \"haiku\"").unwrap();
        assert_eq!(c.system_prompt(), "Sois bref.");
        assert_eq!(c.actions.len(), 1);
        assert_eq!(c.actions[0].model.as_deref(), Some("haiku"));
    }
}
