//! Icône dans la zone de notification (F22) : Ouvrir, Réglages, Quitter.
//!
//! Protocole StatusNotifierItem (`ksni`), affiché sous GNOME par l'extension AppIndicator.
//! `ksni` tourne dans son propre fil : les choix du menu reviennent au fil GTK par un canal.
use gtk4::glib;
use ksni::blocking::TrayMethods;

#[derive(Debug, Clone, Copy)]
pub enum Command {
    Open,
    Capture,
    History,
    Settings,
    Quit,
}

struct DeclicTray {
    tx: async_channel::Sender<Command>,
}

impl DeclicTray {
    fn send(&self, c: Command) {
        let _ = self.tx.send_blocking(c);
    }
}

impl ksni::Tray for DeclicTray {
    fn id(&self) -> String {
        crate::APP_ID.into()
    }

    fn title(&self) -> String {
        "Déclic".into()
    }

    fn icon_name(&self) -> String {
        "fr.declic.Declic-symbolic".into()
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip { title: "Déclic".into(), description: "Super+C : demander à Claude".into(), ..Default::default() }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.send(Command::Open);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        let item = |label: &str, c: Command| -> ksni::MenuItem<Self> {
            StandardItem { label: label.into(), activate: Box::new(move |t: &mut Self| t.send(c)), ..Default::default() }.into()
        };
        vec![
            item("Ouvrir", Command::Open),
            item("Capturer puis demander", Command::Capture),
            item("Historique", Command::History),
            item("Réglages", Command::Settings),
            ksni::MenuItem::Separator,
            item("Quitter", Command::Quit),
        ]
    }
}

/// Lance l'icône ; `on_command` est appelé sur le fil GTK. Sans hôte (extension absente),
/// l'icône n'apparaît pas et rien d'autre ne change.
pub fn spawn(on_command: impl Fn(Command) + 'static) {
    let (tx, rx) = async_channel::unbounded();
    std::thread::spawn(move || match (DeclicTray { tx }).spawn() {
        // Le service vit tant que sa poignée existe : ce fil la garde.
        Ok(_handle) => loop {
            std::thread::park();
        },
        Err(e) => eprintln!("declic : icône de notification indisponible ({e})"),
    });
    glib::spawn_future_local(async move {
        while let Ok(c) = rx.recv().await {
            on_command(c);
        }
    });
}
