//! Déclic : capture d'écran → Claude, en deux gestes.
//!
//! Un seul processus résident (GtkApplication unique sur D-Bus) garde la fenêtre prête.
//! Les autres invocations (`declic toggle`, `declic quit`) transmettent leur commande à ce
//! processus ; s'il ne tourne pas encore, la commande le démarre.
mod actions;
mod claude;
mod clipboard;
mod config;
mod history;
mod settings;
mod tray;
mod prompt;
mod response;
mod shortcut;
mod theme;
mod window;

use std::cell::OnceCell;

use adw::prelude::*;
use gtk4::{self as gtk, gio, glib};
use libadwaita as adw;

use window::DeclicWindow;

pub const APP_ID: &str = "fr.declic.Declic";

const HELP: &str = "\
Déclic — capture d'écran → Claude

Usage : declic [COMMANDE]

  daemon   démarre le processus résident (par défaut, à l'ouverture de session)
  toggle   ouvre ou ferme le menu (démarre le processus si besoin)
  show     ouvre le menu
  capture  lance l'outil de capture, puis ouvre le menu avec la capture
  history  ouvre l'historique des conversations
  settings ouvre les réglages
  quit     arrête le processus résident

Raccourci : Super+C (portail GlobalShortcuts), réglable dans Paramètres > Clavier.
Réglages : ~/.config/declic/config.toml
";

thread_local! {
    static WINDOW: OnceCell<DeclicWindow> = const { OnceCell::new() };
}

fn with_window(f: impl FnOnce(&DeclicWindow)) {
    WINDOW.with(|w| {
        if let Some(w) = w.get() {
            f(w)
        }
    });
}

fn main() -> glib::ExitCode {
    // Aide et commandes inconnues traitées ici, sans contacter le processus résident.
    match std::env::args().nth(1).as_deref() {
        None | Some("daemon" | "toggle" | "show" | "capture" | "history" | "settings" | "quit" | "_send" | "_snapshot" | "_type" | "_key" | "_error") => {}
        Some("-h" | "--help" | "help") => {
            print!("{HELP}");
            return glib::ExitCode::SUCCESS;
        }
        Some(other) => {
            eprint!("Commande inconnue : {other}\n\n{HELP}");
            return glib::ExitCode::from(2);
        }
    }
    let app = adw::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();

    app.connect_startup(|app| {
        theme::install(&gtk::gdk::Display::default().expect("pas d'affichage"));

        let (config, config_error) = config::load();
        if let Some(e) = &config_error {
            eprintln!("declic : config ignorée : {e}");
        }
        let trigger = config.shortcut.clone();
        let config_capture = config.capture_shortcut.clone();
        let config_tray = config.tray;
        let window = DeclicWindow::new(app, config, config_error);
        WINDOW.with(|w| {
            let _ = w.set(window);
        });
        let tray = config_tray;
        shortcut::register(APP_ID, trigger, config_capture, |kind, token| {
            with_window(|w| match kind {
                shortcut::Kind::Toggle => w.toggle(token),
                shortcut::Kind::Capture => w.capture_then_open(token),
            })
        });
        if tray {
            tray::spawn(|command| match command {
                tray::Command::Open => with_window(|w| w.open(None)),
                tray::Command::Capture => with_window(|w| w.capture_then_open(None)),
                tray::Command::History => with_window(|w| w.open_history()),
                tray::Command::Settings => with_window(|w| w.show_settings()),
                tray::Command::Quit => {
                    if let Some(app) = gio::Application::default() {
                        app.quit();
                    }
                }
            });
        }

        // Processus résident : il reste actif sans fenêtre visible.
        std::mem::forget(app.hold());
    });

    app.connect_command_line(|app, cmd| {
        let args: Vec<String> = cmd.arguments().iter().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
        match args.first().map(String::as_str) {
            None | Some("daemon") => {}
            Some("toggle") => with_window(|w| w.toggle(None)),
            Some("show") => with_window(|w| w.open(None)),
            Some("capture") => with_window(|w| w.capture_then_open(None)),
            Some("history") => with_window(|w| w.open_history()),
            Some("settings") => with_window(|w| w.show_settings()),
            Some("quit") => app.quit(),
            // Commandes de test (non documentées) : envoyer, et capturer la fenêtre en PNG.
            Some("_send") => with_window(|w| w.debug_send()),
            Some("_error") => with_window(|w| w.debug_error()),
            Some("_type") => with_window(|w| w.debug_type(&args[1..].join(" "))),
            Some("_key") => {
                if let Some(k) = args.get(1) {
                    with_window(|w| w.debug_key(k));
                }
            }
            Some("_snapshot") => {
                if let Some(path) = args.get(1) {
                    with_window(|w| w.debug_snapshot(path));
                }
            }
            Some(other) => eprintln!("declic : commande inconnue ignorée : {other}"),
        }
        glib::ExitCode::SUCCESS
    });

    app.run()
}
