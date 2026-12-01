//! Raccourcis globaux via le portail XDG GlobalShortcuts (F1, F5), et capture d'écran via le
//! portail Screenshot (F5).
//!
//! Sous Wayland, une application ne peut pas capter un raccourci elle-même : elle le déclare
//! au portail, qui demande confirmation à l'utilisateur la première fois. Si le portail
//! échoue, `declic toggle` / `declic capture` peuvent être associés à des raccourcis
//! personnalisés de GNOME.
use std::cell::RefCell;
use std::path::PathBuf;

use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use ashpd::desktop::screenshot::Screenshot;
use futures_util::StreamExt;
use gtk4::{gio, gio::prelude::*, glib};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// Ouvrir ou fermer le menu (Super+C).
    Toggle,
    /// Lancer l'outil de capture, puis ouvrir le menu avec la capture (Super+Maj+C).
    Capture,
}

impl Kind {
    fn id(self) -> &'static str {
        match self {
            Kind::Toggle => "toggle",
            Kind::Capture => "capture",
        }
    }
}

thread_local! {
    /// Raccourcis tels que GNOME les a enregistrés (affichés dans les Réglages).
    static BOUND: RefCell<Vec<(Kind, String)>> = const { RefCell::new(Vec::new()) };
}

/// Description du raccourci enregistré (« Press <Super>c »), s'il l'a été.
pub fn bound_trigger(kind: Kind) -> Option<String> {
    BOUND.with(|b| b.borrow().iter().find(|(k, _)| *k == kind).map(|(_, t)| t.clone()))
}

pub fn register(
    app_id: &'static str,
    toggle: String,
    capture: String,
    on_activate: impl Fn(Kind, Option<String>) + 'static,
) {
    glib::spawn_future_local(async move {
        if let Err(e) = run(app_id, &toggle, &capture, on_activate).await {
            eprintln!(
                "declic : raccourcis globaux indisponibles ({e}).\n\
                 Solution de repli : Paramètres > Clavier > Raccourcis personnalisés, \
                 commandes `declic toggle` et `declic capture`."
            );
        }
    });
}

async fn run(
    app_id: &str,
    toggle: &str,
    capture: &str,
    on_activate: impl Fn(Kind, Option<String>),
) -> ashpd::Result<()> {
    // Hors Flatpak, le portail identifie l'application par cet appel (et le fichier .desktop).
    match ashpd::AppID::try_from(app_id) {
        Ok(id) => {
            if let Err(e) = ashpd::register_host_app(id).await {
                eprintln!("declic : enregistrement auprès du portail refusé : {e}");
            }
        }
        Err(e) => eprintln!("declic : identifiant d'application invalide : {e}"),
    }
    let portal = GlobalShortcuts::new().await?;
    let mut activated = portal.receive_activated().await?;
    let session = portal.create_session(Default::default()).await?;
    let shortcuts = [
        NewShortcut::new(Kind::Toggle.id(), "Ouvrir Déclic").preferred_trigger(Some(toggle)),
        NewShortcut::new(Kind::Capture.id(), "Capturer une zone, puis demander à Claude").preferred_trigger(Some(capture)),
    ];
    let bound = portal.bind_shortcuts(&session, &shortcuts, None, Default::default()).await?.response()?;
    for s in bound.shortcuts() {
        eprintln!("declic : raccourci « {} » = {}", s.description(), s.trigger_description());
        let kind = if s.id() == Kind::Capture.id() { Kind::Capture } else { Kind::Toggle };
        BOUND.with(|b| b.borrow_mut().push((kind, s.trigger_description().to_owned())));
    }
    while let Some(event) = activated.next().await {
        let kind = match event.shortcut_id() {
            id if id == Kind::Toggle.id() => Kind::Toggle,
            id if id == Kind::Capture.id() => Kind::Capture,
            _ => continue,
        };
        // Jeton d'activation (portail v2+) : permet à la fenêtre de prendre le focus.
        let token = event
            .options()
            .get("activation_token")
            .and_then(|v| v.try_clone().ok())
            .and_then(|v| String::try_from(v).ok());
        on_activate(kind, token);
    }
    drop(session);
    Ok(())
}

/// Ouvre l'outil de capture de GNOME (sélection d'une zone) et renvoie le fichier obtenu.
/// `Ok(None)` si l'utilisateur a annulé.
pub async fn take_screenshot() -> Result<Option<PathBuf>, String> {
    let request = Screenshot::request().interactive(true).modal(true).send().await.map_err(|e| e.to_string())?;
    match request.response() {
        Ok(shot) => {
            let path = gio::File::for_uri(&shot.uri().to_string()).path();
            Ok(path)
        }
        Err(ashpd::Error::Response(_)) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Description lisible d'un raccourci du portail : « Press <Super>c » → ["Super", "C"].
pub fn trigger_keys(description: &str) -> Vec<String> {
    let d = description.trim_start_matches("Press ").trim();
    let mut keys = Vec::new();
    let mut rest = d;
    while let Some(start) = rest.find('<') {
        let Some(end) = rest[start..].find('>') else { break };
        let m = &rest[start + 1..start + end];
        keys.push(match m.to_lowercase().as_str() {
            "control" | "primary" | "ctrl" => "Ctrl".to_owned(),
            "shift" => "Maj".to_owned(),
            "alt" => "Alt".to_owned(),
            "super" | "logo" => "Super".to_owned(),
            _ => m.to_owned(),
        });
        rest = &rest[start + end + 1..];
    }
    if !rest.trim().is_empty() {
        keys.push(rest.trim().to_uppercase());
    }
    keys
}

/// Raccourci de la config (« LOGO+SHIFT+c ») en touches lisibles.
pub fn config_keys(trigger: &str) -> Vec<String> {
    trigger
        .split('+')
        .map(|k| match k.to_uppercase().as_str() {
            "LOGO" | "SUPER" => "Super".to_owned(),
            "SHIFT" => "Maj".to_owned(),
            "CTRL" | "CONTROL" => "Ctrl".to_owned(),
            "ALT" => "Alt".to_owned(),
            other => other.to_owned(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readable_triggers() {
        assert_eq!(trigger_keys("Press <Super>c"), ["Super", "C"]);
        assert_eq!(trigger_keys("Press <Shift><Super>c"), ["Maj", "Super", "C"]);
        assert_eq!(config_keys("LOGO+SHIFT+c"), ["Super", "Maj", "C"]);
    }
}
