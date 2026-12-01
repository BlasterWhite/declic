//! Réglages (maquette 06) : accès à Claude, menu, historique.
//!
//! Chaque changement est écrit tout de suite dans `~/.config/declic/config.toml` (en gardant
//! les commentaires du fichier), puis appliqué au menu par `on_change`.
use std::ffi::OsStr;
use std::rc::Rc;

use adw::prelude::*;
use gtk4::{self as gtk, gio, glib};
use libadwaita as adw;

use crate::claude;
use crate::config::{self, AccessMode, Config, Language};
use crate::history;
use crate::shortcut;

const MODELS: [(&str, &str); 3] = [("haiku", "Haiku 5.5"), ("sonnet", "Sonnet 5.5"), ("opus", "Opus 5.5")];

fn keycaps(keys: &[String]) -> gtk::Box {
    let b = gtk::Box::builder().spacing(4).valign(gtk::Align::Center).build();
    for k in keys {
        let l = gtk::Label::new(Some(k));
        l.add_css_class("keycap");
        b.append(&l);
    }
    b
}

fn save(dialog: &adw::PreferencesDialog, key: &str, value: impl Into<toml_edit::Value>, on_change: &Rc<dyn Fn()>) {
    match config::set_value(key, value) {
        Ok(()) => on_change(),
        Err(e) => dialog.add_toast(adw::Toast::new(&format!("Réglage non enregistré : {e}"))),
    }
}

/// État de la CLI : « claude 2.1.333 · compte Pro » et connecté ou non.
async fn claude_code_status(configured: Option<String>) -> (String, Option<bool>) {
    let Some(bin) = claude::find_binary(configured.as_deref()) else {
        return ("Introuvable : installe Claude Code".into(), None);
    };
    let run = |args: &[&str]| {
        let mut argv: Vec<&OsStr> = vec![bin.as_os_str()];
        argv.extend(args.iter().map(OsStr::new));
        gio::Subprocess::newv(&argv, gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_SILENCE)
    };
    let output = |p: gio::Subprocess| async move {
        p.communicate_future(None).await.ok().and_then(|(out, _)| out).map(|b| String::from_utf8_lossy(&b).into_owned())
    };
    let version = match run(&["--version"]) {
        Ok(p) => output(p).await.unwrap_or_default(),
        Err(_) => String::new(),
    };
    let version = version.split_whitespace().next().unwrap_or("?").to_owned();
    let status = match run(&["auth", "status"]) {
        Ok(p) => output(p).await.unwrap_or_default(),
        Err(_) => String::new(),
    };
    let json: serde_json::Value = serde_json::from_str(&status).unwrap_or_default();
    let logged_in = json["loggedIn"].as_bool();
    let plan = match json["subscriptionType"].as_str() {
        Some("pro") => " · compte Pro".to_owned(),
        Some("max") => " · compte Max".to_owned(),
        Some(other) if !other.is_empty() => format!(" · compte {other}"),
        _ => String::new(),
    };
    (format!("claude {version}{plan}"), logged_in)
}

/// Ouvre la fenêtre de réglages (au-dessus du menu s'il est ouvert).
pub fn show(parent: Option<&gtk::Widget>, current: Config, on_change: Rc<dyn Fn()>) {
    let dialog = adw::PreferencesDialog::builder().title("Réglages").search_enabled(false).build();
    dialog.add_css_class("declic-settings");
    let page = adw::PreferencesPage::new();

    // --- Accès à Claude
    let access_group = adw::PreferencesGroup::builder().title("Accès à Claude").build();
    let access = adw::ComboRow::builder()
        .title("Mode d'accès")
        .model(&gtk::StringList::new(&["Claude Code", "Clé API"]))
        .selected(if current.access == AccessMode::Api { 1 } else { 0 })
        .build();
    let access_subtitle = |api: bool| {
        if api { "Paiement à l'usage ; la clé reste dans le trousseau du système" } else { "Utilise ton abonnement via la CLI officielle" }
    };
    access.set_subtitle(access_subtitle(current.access == AccessMode::Api));
    let model = adw::ComboRow::builder()
        .title("Modèle")
        .model(&gtk::StringList::new(&MODELS.map(|(_, n)| n)))
        .selected(MODELS.iter().position(|(m, _)| *m == current.model).unwrap_or(1) as u32)
        .build();
    let cli_row = adw::ActionRow::builder().title("Claude Code").subtitle("Vérification…").build();
    let cli_state = gtk::Label::new(None);
    cli_state.add_css_class("heading");
    cli_row.add_suffix(&cli_state);
    let key_row = adw::PasswordEntryRow::builder()
        .title(if claude::load_key().is_some() { "Clé API (enregistrée, saisis-en une autre pour la remplacer)" } else { "Clé API" })
        .show_apply_button(true)
        .visible(current.access == AccessMode::Api)
        .build();
    access_group.add(&access);
    access_group.add(&model);
    access_group.add(&cli_row);
    access_group.add(&key_row);
    page.add(&access_group);

    // --- Menu
    let menu_group = adw::PreferencesGroup::builder().title("Menu").build();
    let shortcut_row = |title: &str, kind: shortcut::Kind, configured: &str| {
        let row = adw::ActionRow::builder().title(title).build();
        let keys = match shortcut::bound_trigger(kind) {
            Some(t) => {
                row.set_subtitle("Enregistré par le portail GNOME");
                shortcut::trigger_keys(&t)
            }
            None => {
                row.set_subtitle("Proposé au portail GNOME (Paramètres > Clavier pour le changer)");
                shortcut::config_keys(configured)
            }
        };
        row.add_suffix(&keycaps(&keys));
        row
    };
    menu_group.add(&shortcut_row("Raccourci", shortcut::Kind::Toggle, &current.shortcut));
    menu_group.add(&shortcut_row("Capturer puis demander", shortcut::Kind::Capture, &current.capture_shortcut));
    let language = adw::ComboRow::builder()
        .title("Langue des réponses")
        .model(&gtk::StringList::new(&["Celle de la capture", "Français"]))
        .selected(if current.language == Language::Fr { 1 } else { 0 })
        .build();
    let short = adw::SwitchRow::builder()
        .title("Réponse courte par défaut")
        .subtitle("Entrée renvoie seulement la réponse")
        .active(current.short_by_default)
        .build();
    let actions_row = adw::ActionRow::builder()
        .title("Actions rapides et consigne")
        .subtitle("Modifiables dans le fichier de réglages")
        .build();
    let open_file = gtk::Button::builder().label("Ouvrir").valign(gtk::Align::Center).build();
    actions_row.add_suffix(&open_file);
    menu_group.add(&language);
    menu_group.add(&short);
    menu_group.add(&actions_row);
    page.add(&menu_group);

    // --- Historique
    let history_group = adw::PreferencesGroup::builder().title("Historique").build();
    let keep = adw::SwitchRow::builder()
        .title(format!("Garder les {} dernières conversations", history::KEEP))
        .subtitle("Stockées sur cet ordinateur uniquement")
        .active(current.history)
        .build();
    let clear_row = adw::ActionRow::builder().title("Effacer l'historique").build();
    let clear = gtk::Button::builder().label("Effacer").valign(gtk::Align::Center).build();
    clear.add_css_class("destructive");
    clear_row.add_suffix(&clear);
    history_group.add(&keep);
    history_group.add(&clear_row);
    page.add(&history_group);

    dialog.add(&page);

    // --- Comportement
    {
        let (d, c, key_row) = (dialog.clone(), on_change.clone(), key_row.clone());
        access.connect_selected_notify(move |row| {
            let api = row.selected() == 1;
            row.set_subtitle(access_subtitle(api));
            key_row.set_visible(api);
            save(&d, "access", if api { "api" } else { "cli" }, &c);
        });
    }
    {
        let (d, c) = (dialog.clone(), on_change.clone());
        model.connect_selected_notify(move |row| {
            let (m, _) = MODELS[(row.selected() as usize).min(MODELS.len() - 1)];
            save(&d, "model", m, &c);
        });
    }
    {
        let d = dialog.clone();
        key_row.connect_apply(move |row| {
            let key = row.text().to_string();
            if key.trim().is_empty() {
                return;
            }
            match claude::store_key(&key) {
                Ok(()) => {
                    row.set_text("");
                    row.set_title("Clé API (enregistrée, saisis-en une autre pour la remplacer)");
                    d.add_toast(adw::Toast::new("Clé enregistrée dans le trousseau"));
                }
                Err(e) => d.add_toast(adw::Toast::new(&format!("Clé non enregistrée : {e}"))),
            }
        });
    }
    {
        let (d, c) = (dialog.clone(), on_change.clone());
        language.connect_selected_notify(move |row| save(&d, "language", if row.selected() == 1 { "fr" } else { "capture" }, &c));
    }
    {
        let (d, c) = (dialog.clone(), on_change.clone());
        short.connect_active_notify(move |row| save(&d, "short_by_default", row.is_active(), &c));
    }
    {
        let (d, c) = (dialog.clone(), on_change.clone());
        keep.connect_active_notify(move |row| save(&d, "history", row.is_active(), &c));
    }
    open_file.connect_clicked(|_| {
        let uri = gio::File::for_path(config::path()).uri();
        let _ = gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>);
    });
    {
        let d = dialog.clone();
        clear.connect_clicked(move |_| {
            let removed = history::with(|h| h.clear()).and_then(|r| r.ok()).unwrap_or_default();
            for (access, token) in &removed {
                claude::forget(access, token);
            }
            d.add_toast(adw::Toast::new("Historique effacé"));
        });
    }

    // État de Claude Code, vérifié sans bloquer la fenêtre.
    let configured = current.claude_path.clone();
    glib::spawn_future_local(async move {
        let (subtitle, logged_in) = claude_code_status(configured).await;
        cli_row.set_subtitle(&subtitle);
        let (text, class) = match logged_in {
            Some(true) => ("✓ Connecté", "success"),
            Some(false) => ("Non connecté : lance claude login", "error"),
            None => ("", "dim-label"),
        };
        cli_state.set_label(text);
        cli_state.add_css_class(class);
    });

    dialog.present(parent);
}
