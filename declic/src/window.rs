//! Le menu flottant, d'après `maquettes/` et `design-system/` :
//!
//! - barre du haut : puces de contexte (capture, texte copié, précisions) et champ de saisie ;
//! - avant l'envoi : liste « Actions rapides » (icône, nom, description, touches) ;
//! - après l'envoi : la barre du haut résume la demande, la réponse s'affiche dessous, et le
//!   champ descend en bas, avec la marque, pour répondre à Claude ou poser une autre question ;
//! - pied : touches et ce qu'elles font, selon l'état.
//!
//! Clavier (F10) :
//! - Entrée : exécute l'action sélectionnée (« Répondre » sur un champ vide) ou envoie le
//!   texte tapé (F6, F7) ; dans une conversation, envoie la question de suivi (F15, F16),
//!   « Expliquer » après une réponse courte, « Réessayer » après une erreur ;
//! - Maj+Entrée : nouvelle ligne (F8) ; Tab : le texte tapé devient une précision (F7) ;
//! - Haut/Bas : choisir une action ; raccourcis d'action de la config (Ctrl+Entrée : réponse courte, F23) ;
//! - Ctrl+V : ajoute l'image du presse-papier (le texte se colle normalement) ; glisser-déposer une image (F8) ;
//! - Retour arrière sur un champ vide : retire le dernier élément de contexte ;
//! - Échap : arrête la réponse en cours, sinon ferme le menu (F9) ;
//! - Ctrl+C : copie la dernière réponse, sauf si du texte est sélectionné ; Alt+1…9 : copie un bloc de code (F13) ;
//! - Ctrl+M : change de modèle avant la première question (F19) ; Ctrl+N : nouvelle conversation.
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk4::{self as gtk, gdk, gio, glib};
use libadwaita as adw;

use crate::actions;
use crate::claude::{self, Conversation, ErrorText, Event, Image, Message, Provider};
use crate::clipboard;
use crate::config::{self, Config, MODELS};
use crate::history::{self, Turn};
use crate::prompt;
use crate::response::ResponseView;
use crate::theme;

/// Nombre maximal d'images jointes à un message.
const MAX_IMAGES: usize = 5;
/// Lignes d'action visibles sans défiler (une ligne fait 48 px, charte).
const VISIBLE_ACTIONS: i32 = 5;
/// Hauteur d'une ligne d'action affichée (48 px + marges).
const ACTION_ROW_HEIGHT: i32 = 54;

struct Attachment {
    image: Image,
    texture: Option<gdk::Texture>,
    fingerprint: u64,
    size: (u32, u32),
    /// Miniature PNG (gardée dans l'historique).
    thumb_bytes: Vec<u8>,
}

/// Dernier envoi, pour « Réessayer » après une erreur.
#[derive(Clone)]
struct Sent {
    message: Message,
    short: bool,
}

struct State {
    model: String,
    /// Lecture du presse-papier en cours (à l'ouverture).
    clip_loading: bool,
    /// Envoi demandé pendant cette lecture : (action, texte tapé).
    queued: Option<(Option<usize>, String)>,
    // Contexte en attente du prochain message.
    clip_text: Option<String>,
    images: Vec<Attachment>,
    precisions: Vec<String>,
    /// Contexte du premier message, affiché (non retirable) dans la barre du haut pendant la conversation.
    header_images: Vec<Attachment>,
    header_text_len: Option<usize>,
    /// Empreintes des images déjà envoyées depuis le démarrage (F4 : « déjà envoyée »).
    sent_fingerprints: HashSet<u64>,
    // Conversation.
    conv: Option<Rc<dyn Conversation>>,
    conv_id: u64,
    turns: usize,
    busy: bool,
    last: Option<ResponseView>,
    last_short: bool,
    last_sent: Option<Sent>,
    /// Bandeau d'erreur du dernier tour (Entrée : Réessayer).
    error_banner: Option<gtk::Widget>,
    sent_at: Option<Instant>,
    first_at: Option<Instant>,
    duration: Option<f64>,
    follow: bool,
    /// Incrémenté à chaque ouverture/fermeture : les résultats asynchrones périmés sont ignorés.
    generation: u64,
    /// Action sélectionnée (index dans `config.actions`).
    selected: Option<usize>,
    /// Message passager du pied (« Copié »), et son numéro pour l'effacer.
    flash: Option<String>,
    flash_id: u64,
    // Historique (F17).
    history_id: Option<i64>,
    title: String,
    transcript: Vec<Turn>,
    /// Ce qui a été demandé au tour en cours (pour l'historique).
    pending_asked: String,
    /// Rien n'a été tapé au premier tour : le titre viendra de la ligne de synthèse de la réponse.
    title_from_answer: bool,
    /// Vue « Historique » ouverte (Ctrl+H), avec les conversations affichées et la sélection.
    history_open: bool,
    history_items: Vec<history::Summary>,
    history_selected: usize,
}

struct Widgets {
    window: adw::ApplicationWindow,
    top: gtk::Box,
    top_mark: gtk::Image,
    chips: gtk::Box,
    /// Résumé de la demande dans la barre du haut, une fois la conversation lancée.
    asked: gtk::Label,
    input_box: gtk::Overlay,
    input: gtk::TextView,
    placeholder: gtk::Label,
    banners: gtk::Box,
    list_area: gtk::Box,
    list_scroller: gtk::ScrolledWindow,
    model_label: gtk::Label,
    actions_list: gtk::ListBox,
    action_rows: Vec<(gtk::ListBoxRow, gtk::Box, gtk::Image)>,
    history_area: gtk::Box,
    history_list: gtk::ListBox,
    conv_scroller: gtk::ScrolledWindow,
    conversation: gtk::Box,
    followup: gtk::Box,
    footer_left: gtk::Box,
    footer_right: gtk::Box,
}

struct Inner {
    w: Widgets,
    /// Réglages courants (relus quand la fenêtre Réglages les change).
    config: RefCell<Config>,
    config_error: Option<String>,
    provider: RefCell<Rc<dyn Provider>>,
    /// Raccourcis des actions : (touche en minuscule, modificateurs, index de l'action).
    accels: Vec<(gdk::Key, gdk::ModifierType, usize)>,
    state: RefCell<State>,
}

#[derive(Clone)]
pub struct DeclicWindow(Rc<Inner>);

thread_local! {
    static CURRENT: RefCell<Option<DeclicWindow>> = const { RefCell::new(None) };
}

/// Confirmation passagère dans le pied du menu (boutons Copier des blocs de code).
pub fn notify_copied(_from: &impl IsA<gtk::Widget>, message: &str) {
    CURRENT.with(|c| {
        if let Some(w) = c.borrow().as_ref() {
            w.flash(message);
        }
    });
}

// ---------------------------------------------------------------------- composants

fn label(text: &str, classes: &[&str]) -> gtk::Label {
    let l = gtk::Label::builder().label(text).xalign(0.0).build();
    for c in classes {
        l.add_css_class(c);
    }
    l
}

/// Texte d'état du pied (modèle, durée) : se raccourcit plutôt que d'élargir la fenêtre.
fn status_label(text: &str) -> gtk::Label {
    let l = label(text, &["caption"]);
    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
    l
}

/// Touches d'un raccourci (composant Keycap).
fn keycaps(keys: &[&str]) -> gtk::Box {
    let b = gtk::Box::builder().spacing(4).valign(gtk::Align::Center).build();
    for k in keys {
        b.append(&label(k, &["keycap"]));
    }
    b
}

/// Libellés français des touches d'un raccourci GTK.
fn accel_keys(accel: &str) -> Vec<String> {
    let Some((key, mods)) = gtk::accelerator_parse(accel) else { return Vec::new() };
    let mut keys = Vec::new();
    if mods.contains(gdk::ModifierType::CONTROL_MASK) {
        keys.push("Ctrl".to_owned());
    }
    if mods.contains(gdk::ModifierType::ALT_MASK) {
        keys.push("Alt".to_owned());
    }
    if mods.contains(gdk::ModifierType::SHIFT_MASK) {
        keys.push("Maj".to_owned());
    }
    if mods.contains(gdk::ModifierType::SUPER_MASK) {
        keys.push("Super".to_owned());
    }
    keys.push(match key {
        gdk::Key::Return | gdk::Key::KP_Enter => "Entrée".to_owned(),
        gdk::Key::Escape => "Échap".to_owned(),
        gdk::Key::Tab => "Tab".to_owned(),
        k => k.to_upper().name().map(|n| n.to_string()).unwrap_or_default(),
    });
    keys
}

#[derive(Clone, Copy, PartialEq)]
enum BannerKind {
    Info,
    Error,
}

/// Bandeau (composant Banner) : icône, titre, texte, bouton facultatif.
fn banner(kind: BannerKind, title: &str, detail: &str, button: Option<(&str, Box<dyn Fn()>)>) -> gtk::Box {
    let b = gtk::Box::builder().spacing(12).build();
    b.add_css_class("banner");
    if kind == BannerKind::Info {
        b.add_css_class("info");
    }
    let icon = if kind == BannerKind::Info {
        theme::icon("declic-info-symbolic", theme::Role::Link)
    } else {
        theme::icon("declic-erreur-symbolic", theme::Role::Error)
    };
    icon.set_valign(gtk::Align::Center);
    icon.add_css_class("banner-icon");
    b.append(&icon);
    let text = gtk::Box::builder().orientation(gtk::Orientation::Vertical).hexpand(true).build();
    text.append(&label(title, &["banner-title"]));
    if !detail.is_empty() {
        let d = gtk::Label::builder().xalign(0.0).wrap(true).build();
        d.set_markup(&inline_code_markup(detail));
        text.append(&d);
    }
    b.append(&text);
    if let Some((name, action)) = button {
        let btn = gtk::Button::builder().label(name).valign(gtk::Align::Center).focusable(false).build();
        btn.connect_clicked(move |_| action());
        b.append(&btn);
    }
    b
}

/// Texte simple avec `code` en ligne → balisage Pango.
fn inline_code_markup(text: &str) -> String {
    text.split('`')
        .enumerate()
        .map(|(i, part)| {
            let esc = glib::markup_escape_text(part);
            if i % 2 == 1 { format!("<tt>{esc}</tt>") } else { esc.to_string() }
        })
        .collect()
}

/// Dernière ligne non vide d'une réponse, sans balisage Markdown (question de Claude, F16).
fn last_line(answer: &str) -> String {
    answer
        .lines()
        .rev()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or_default()
        .trim_matches(|c| c == '*' || c == '_' || c == '#' || c == ' ')
        .to_owned()
}

/// Titre d'historique tiré de la ligne de synthèse (première ligne, sans Markdown, 80 car. max).
fn summary_title(answer: &str) -> String {
    let line = answer.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("Conversation");
    let clean: String = line.trim_start_matches(['#', '>', '-', ' ']).chars().filter(|c| !matches!(c, '*' | '`' | '_')).collect();
    let clean = clean.trim();
    if clean.chars().count() > 80 {
        format!("{}…", clean.chars().take(79).collect::<String>().trim_end())
    } else {
        clean.to_owned()
    }
}

fn model_name(model: &str) -> String {
    let mut name = model.to_owned();
    if let Some(c) = name.get_mut(0..1) {
        c.make_ascii_uppercase();
    }
    name
}

impl DeclicWindow {
    pub fn new(app: &adw::Application, config: Config, config_error: Option<String>) -> Self {
        // Champ de saisie (style `entry` : 17 px) avec texte indicatif.
        let input = gtk::TextView::builder()
            .wrap_mode(gtk::WrapMode::WordChar)
            .accepts_tab(false)
            .top_margin(4)
            .bottom_margin(4)
            .hexpand(true)
            .valign(gtk::Align::Center)
            .build();
        input.add_css_class("declic-entry");
        let input_scroller = gtk::ScrolledWindow::builder()
            .child(&input)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(150)
            .hexpand(true)
            .valign(gtk::Align::Center)
            .build();
        let placeholder = gtk::Label::builder()
            .xalign(0.0)
            .valign(gtk::Align::Center)
            .can_target(false)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        placeholder.add_css_class("declic-entry");
        placeholder.add_css_class("placeholder");
        let input_box = gtk::Overlay::builder().child(&input_scroller).hexpand(true).build();
        input_box.add_overlay(&placeholder);

        // Barre du haut.
        let top_mark = theme::mark(24);
        let chips = gtk::Box::builder().spacing(8).visible(false).build();
        let asked = gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .wrap(true)
            .lines(2)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .visible(false)
            .build();
        asked.add_css_class("declic-entry");
        let top = gtk::Box::builder().spacing(12).build();
        top.add_css_class("topbar");
        top.append(&top_mark);
        top.append(&chips);
        top.append(&asked);
        top.append(&input_box);

        // Bandeaux (presse-papier vide, rien à envoyer, config).
        let banners = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).visible(false).build();
        banners.add_css_class("banners");

        // Actions rapides (F7).
        let model_label = label("", &["caption", "dim-label"]);
        let list_head = gtk::Box::builder().spacing(4).build();
        list_head.add_css_class("list-title");
        list_head.append(&label("Actions rapides", &["caption-heading", "dim-label"]));
        list_head.append(&gtk::Box::builder().hexpand(true).build());
        list_head.append(&label("Historique", &["caption", "dim-label"]));
        list_head.append(&keycaps(&["Ctrl", "H"]));
        let spacer = gtk::Box::builder().width_request(12).build();
        list_head.append(&spacer);
        list_head.append(&model_label);
        list_head.append(&keycaps(&["Ctrl", "M"]));
        let actions_list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Single).build();
        actions_list.add_css_class("actions");
        let mut action_rows = Vec::new();
        for a in &config.actions {
            let row_box = gtk::Box::builder().spacing(12).build();
            row_box.add_css_class("action-row");
            let icon = theme::icon(a.icon.as_deref().unwrap_or("declic-repondre-symbolic"), theme::Role::Dim);
            icon.add_css_class("action-icon");
            row_box.append(&icon);
            let text = gtk::Box::builder().orientation(gtk::Orientation::Vertical).hexpand(true).valign(gtk::Align::Center).build();
            text.append(&label(&a.name, &["action-title"]));
            if !a.description.is_empty() {
                let d = label(&a.description, &["caption", "dim-label"]);
                d.set_ellipsize(gtk::pango::EllipsizeMode::End);
                text.append(&d);
            }
            row_box.append(&text);
            let keys = gtk::Box::builder().spacing(8).valign(gtk::Align::Center).build();
            row_box.append(&keys);
            let row = gtk::ListBoxRow::builder().child(&row_box).focusable(false).build();
            actions_list.append(&row);
            action_rows.push((row, keys, icon));
        }
        let list_scroller = gtk::ScrolledWindow::builder()
            .child(&actions_list)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(VISIBLE_ACTIONS * ACTION_ROW_HEIGHT)
            .build();
        let list_area = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
        list_area.add_css_class("list-area");
        list_area.append(&list_head);
        list_area.append(&list_scroller);

        // Historique (F17) : même place que la liste d'actions.
        let history_list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Single).build();
        history_list.add_css_class("actions");
        let history_scroller = gtk::ScrolledWindow::builder()
            .child(&history_list)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(VISIBLE_ACTIONS * ACTION_ROW_HEIGHT)
            .build();
        let history_area = gtk::Box::builder().orientation(gtk::Orientation::Vertical).visible(false).build();
        history_area.add_css_class("list-area");
        let history_head = gtk::Box::builder().spacing(4).build();
        history_head.add_css_class("list-title");
        history_head.append(&label("Historique", &["caption-heading", "dim-label"]));
        history_area.append(&history_head);
        history_area.append(&history_scroller);

        // Conversation (F11, F15), puis la ligne de suivi.
        let conversation = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(16).build();
        conversation.add_css_class("conversation");
        let conv_scroller = gtk::ScrolledWindow::builder()
            .child(&conversation)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .visible(false)
            .build();
        conv_scroller.add_css_class("answer-area");
        let followup = gtk::Box::builder().spacing(12).visible(false).build();
        followup.add_css_class("followup");
        followup.append(&theme::mark(24));

        // Pied.
        let footer_left = gtk::Box::builder().spacing(16).hexpand(true).build();
        let footer_right = gtk::Box::builder().spacing(16).build();
        let footer = gtk::Box::builder().spacing(16).build();
        footer.add_css_class("footer");
        footer.append(&footer_left);
        footer.append(&footer_right);

        let content = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
        content.append(&top);
        content.append(&banners);
        content.append(&list_area);
        content.append(&history_area);
        content.append(&conv_scroller);
        content.append(&followup);
        content.append(&footer);

        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("Déclic")
            .icon_name("fr.declic.Declic")
            .default_width(640)
            .resizable(false)
            .content(&content)
            .build();
        // add_css_class et non .css_classes() : ce dernier remplacerait la classe `background`.
        window.add_css_class("declic");
        // libadwaita impose une taille minimale par défaut : le menu doit coller à son contenu.
        window.set_size_request(-1, -1);

        let mut accels = Vec::new();
        let mut config_error = config_error;
        for (i, a) in config.actions.iter().enumerate() {
            if let Some(s) = &a.shortcut {
                match gtk::accelerator_parse(s) {
                    Some((key, mods)) => accels.push((key.to_lower(), mods, i)),
                    None => {
                        let msg = format!("raccourci invalide « {s} » pour « {} »", a.name);
                        config_error = Some(config_error.map_or(msg.clone(), |e| format!("{e} ; {msg}")));
                    }
                }
            }
        }

        let provider = claude::provider_for(&config);
        let model = config.model.clone();
        let this = Self(Rc::new(Inner {
            w: Widgets {
                window,
                top,
                top_mark,
                chips,
                asked,
                input_box,
                input,
                placeholder,
                banners,
                list_area,
                list_scroller,
                history_area,
                history_list,
                model_label,
                actions_list,
                action_rows,
                conv_scroller,
                conversation,
                followup,
                footer_left,
                footer_right,
            },
            config: RefCell::new(config),
            config_error,
            provider: RefCell::new(provider),
            accels,
            state: RefCell::new(State {
                model,
                clip_loading: false,
                queued: None,
                clip_text: None,
                images: Vec::new(),
                precisions: Vec::new(),
                header_images: Vec::new(),
                header_text_len: None,
                sent_fingerprints: HashSet::new(),
                conv: None,
                conv_id: 0,
                turns: 0,
                busy: false,
                last: None,
                last_short: false,
                last_sent: None,
                error_banner: None,
                sent_at: None,
                first_at: None,
                duration: None,
                follow: true,
                generation: 0,
                selected: Some(0),
                flash: None,
                flash_id: 0,
                history_id: None,
                title: String::new(),
                transcript: Vec::new(),
                pending_asked: String::new(),
                title_from_answer: false,
                history_open: false,
                history_items: Vec::new(),
                history_selected: 0,
            }),
        }));
        this.connect_signals();
        CURRENT.with(|c| *c.borrow_mut() = Some(this.clone()));
        this
    }

    fn connect_signals(&self) {
        let w = &self.0.w;

        let this = self.clone();
        w.window.connect_close_request(move |_| {
            this.hide();
            glib::Propagation::Stop
        });

        let this = self.clone();
        w.input.buffer().connect_changed(move |_| this.update_actions());

        let this = self.clone();
        w.actions_list.connect_row_activated(move |_, row| {
            let i = row.index() as usize;
            this.run(Some(i), String::new());
        });

        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let this = self.clone();
        keys.connect_key_pressed(move |_, key, _, mods| this.on_key(key, mods));
        w.window.add_controller(keys);

        // Glisser-déposer d'images (F8).
        let drop = gtk::DropTarget::new(glib::Type::INVALID, gdk::DragAction::COPY);
        drop.set_types(&[gdk::FileList::static_type(), gdk::Texture::static_type()]);
        let this = self.clone();
        drop.connect_drop(move |_, value, _, _| this.on_drop(value));
        w.window.add_controller(drop);

        // Suivre la fin de la réponse tant que l'utilisateur ne remonte pas.
        let adj = w.conv_scroller.vadjustment();
        let this = self.clone();
        adj.connect_upper_notify(move |adj| {
            if this.0.state.borrow().follow {
                adj.set_value(adj.upper() - adj.page_size());
            }
        });
        let this = self.clone();
        adj.connect_value_changed(move |adj| {
            this.0.state.borrow_mut().follow = adj.value() >= adj.upper() - adj.page_size() - 4.0;
        });
    }

    // ------------------------------------------------------------------ clavier

    fn on_key(&self, key: gdk::Key, mods: gdk::ModifierType) -> glib::Propagation {
        use glib::Propagation::{Proceed, Stop};
        let mods = mods & gtk::accelerator_get_default_mod_mask();
        let ctrl = mods.contains(gdk::ModifierType::CONTROL_MASK);
        let alt = mods.contains(gdk::ModifierType::ALT_MASK);
        let shift = mods.contains(gdk::ModifierType::SHIFT_MASK);

        // Raccourcis des actions (ex. Ctrl+Entrée : réponse courte).
        if !mods.is_empty() && mods != gdk::ModifierType::SHIFT_MASK {
            let lower = key.to_lower();
            if let Some(&(_, _, i)) = self.0.accels.iter().find(|(k, m, _)| *k == lower && *m == mods) {
                self.run(Some(i), self.typed());
                return Stop;
            }
        }

        if self.0.state.borrow().history_open {
            match key {
                gdk::Key::Escape => {
                    self.close_history();
                    return Stop;
                }
                gdk::Key::Up | gdk::Key::Down => {
                    self.move_history(if key == gdk::Key::Up { -1 } else { 1 });
                    return Stop;
                }
                gdk::Key::Return | gdk::Key::KP_Enter => {
                    self.reopen_selected();
                    return Stop;
                }
                gdk::Key::Delete => {
                    self.delete_selected();
                    return Stop;
                }
                _ => {}
            }
        }
        match key {
            gdk::Key::h | gdk::Key::H if ctrl => {
                if self.0.state.borrow().history_open {
                    self.close_history();
                } else {
                    self.open_history();
                }
                Stop
            }
            gdk::Key::o | gdk::Key::O if ctrl => {
                self.open_in_claude_ai();
                Stop
            }
            gdk::Key::comma if ctrl => {
                self.show_settings();
                Stop
            }
            gdk::Key::Escape => {
                if self.0.state.borrow().busy {
                    self.interrupt();
                } else {
                    self.hide();
                }
                Stop
            }
            gdk::Key::Return | gdk::Key::KP_Enter if shift => Proceed,
            gdk::Key::Return | gdk::Key::KP_Enter if mods.is_empty() => {
                self.activate();
                Stop
            }
            gdk::Key::Tab if mods.is_empty() => {
                self.typed_to_precision();
                Stop
            }
            gdk::Key::Up | gdk::Key::Down if mods.is_empty() && self.0.w.list_area.get_visible() => {
                self.move_selection(if key == gdk::Key::Up { -1 } else { 1 });
                Stop
            }
            gdk::Key::BackSpace if mods.is_empty() && self.typed().is_empty() => {
                if self.remove_last_context() { Stop } else { Proceed }
            }
            gdk::Key::v | gdk::Key::V if ctrl && self.clipboard_has_image() => {
                self.paste_image();
                Stop
            }
            gdk::Key::c | gdk::Key::C if ctrl && !self.has_selection() => {
                let last = self.0.state.borrow().last.clone();
                match last {
                    Some(r) if !r.is_empty() => {
                        self.0.w.window.clipboard().set_text(&r.text());
                        self.flash("Copié");
                        Stop
                    }
                    _ => Proceed,
                }
            }
            gdk::Key::m | gdk::Key::M if ctrl => {
                self.cycle_model();
                Stop
            }
            gdk::Key::n | gdk::Key::N if ctrl => {
                self.open(None);
                Stop
            }
            _ if alt => {
                let Some(n) = key.to_unicode().and_then(|c| c.to_digit(10)).filter(|n| (1..=9).contains(n)) else {
                    return Proceed;
                };
                let code = self.0.state.borrow().last.as_ref().and_then(|r| r.code_block(n as usize - 1));
                match code {
                    Some(code) => {
                        self.0.w.window.clipboard().set_text(&code);
                        self.flash("Copié");
                    }
                    None => self.flash(&format!("Pas de bloc de code {n}")),
                }
                Stop
            }
            _ => Proceed,
        }
    }

    fn typed(&self) -> String {
        let b = self.0.w.input.buffer();
        b.text(&b.start_iter(), &b.end_iter(), false).to_string()
    }

    fn set_typed(&self, text: &str) {
        self.0.w.input.buffer().set_text(text);
    }

    /// Du texte est-il sélectionné ? (Ctrl+C garde alors son sens habituel.)
    fn has_selection(&self) -> bool {
        if self.0.w.input.buffer().has_selection() {
            return true;
        }
        match gtk::prelude::GtkWindowExt::focus(&self.0.w.window) {
            Some(f) => {
                if let Ok(label) = f.clone().downcast::<gtk::Label>() {
                    return label.selection_bounds().is_some();
                }
                if let Ok(tv) = f.downcast::<gtk::TextView>() {
                    return tv.buffer().has_selection();
                }
                false
            }
            None => false,
        }
    }

    // ------------------------------------------------------------------ actions rapides (F7)

    /// Filtre les actions selon le texte tapé, met à jour la sélection, le texte indicatif et le pied.
    fn update_actions(&self) {
        let query = self.typed();
        let (turns, has_banner) = {
            let s = self.0.state.borrow();
            (s.turns, self.0.w.banners.get_visible())
        };
        let mut any = false;
        for ((row, _, _), action) in self.0.w.action_rows.iter().zip(&self.0.config.borrow().actions) {
            let visible = turns == 0 && actions::matches(&action.name, &query);
            row.set_visible(visible);
            any |= visible;
        }
        // Presse-papier vide : le bandeau remplace la liste tant qu'on ne tape rien.
        self.0.w.list_area.set_visible(any && !(has_banner && query.trim().is_empty()));
        let selected = {
            let mut s = self.0.state.borrow_mut();
            let visible = |i: usize| self.0.w.action_rows[i].0.get_visible();
            s.selected = match s.selected {
                Some(i) if visible(i) && !query.is_empty() => Some(i),
                _ => (0..self.0.w.action_rows.len()).find(|&i| visible(i)),
            };
            s.selected
        };
        for (i, ((row, keys, icon), action)) in self.0.w.action_rows.iter().zip(&self.0.config.borrow().actions).enumerate() {
            while let Some(c) = keys.first_child() {
                keys.remove(&c);
            }
            theme::set_icon_role(icon, if selected == Some(i) { theme::Role::Accent } else { theme::Role::Dim });
            if selected == Some(i) {
                self.0.w.actions_list.select_row(Some(row));
                keys.append(&keycaps(&["Entrée"]));
            }
            if let Some(accel) = &action.shortcut {
                let k = accel_keys(accel);
                keys.append(&keycaps(&k.iter().map(String::as_str).collect::<Vec<_>>()));
            }
        }
        if selected.is_none() {
            self.0.w.actions_list.unselect_all();
        }
        let (short, error) = {
            let s = self.0.state.borrow();
            (s.last_short, s.error_banner.is_some())
        };
        self.0.w.placeholder.set_visible(query.is_empty());
        self.0.w.placeholder.set_label(if turns == 0 {
            "Demande ou choisis une action…"
        } else if error {
            "Entrée pour réessayer, ou écris autre chose…"
        } else if short {
            "Entrée pour l'explication, ou pose une autre question…"
        } else {
            "Réponds ou pose une autre question…"
        });
        self.refresh_footer();
    }

    fn move_selection(&self, delta: i32) {
        let visible: Vec<usize> =
            (0..self.0.w.action_rows.len()).filter(|&i| self.0.w.action_rows[i].0.get_visible()).collect();
        if visible.is_empty() {
            return;
        }
        let current = self.0.state.borrow().selected.and_then(|s| visible.iter().position(|&i| i == s)).unwrap_or(0);
        let next = (current as i32 + delta).rem_euclid(visible.len() as i32) as usize;
        let i = visible[next];
        self.0.state.borrow_mut().selected = Some(i);
        self.update_actions();
        // Garder la ligne choisie visible dans la liste qui défile.
        let row = self.0.w.action_rows[i].0.clone();
        let scroller = self.0.w.list_scroller.clone();
        glib::idle_add_local_once(move || {
            if let Some(b) = row.compute_bounds(&scroller) {
                let adj = scroller.vadjustment();
                let (top, bottom) = (b.y() as f64 + adj.value(), (b.y() + b.height()) as f64 + adj.value());
                if top < adj.value() {
                    adj.set_value(top);
                } else if bottom > adj.value() + adj.page_size() {
                    adj.set_value(bottom - adj.page_size());
                }
            }
        });
    }

    /// Entrée : selon l'état, réessayer, expliquer la réponse courte, exécuter l'action ou envoyer.
    fn activate(&self) {
        let typed = self.typed();
        let (turns, short, error) = {
            let s = self.0.state.borrow();
            (s.turns, s.last_short, s.error_banner.is_some())
        };
        if turns > 0 && typed.trim().is_empty() {
            if error {
                self.retry();
            } else if short {
                self.run(None, "Explique ta réponse.".into());
            }
            return;
        }
        let selected = if self.0.w.list_area.get_visible() { self.0.state.borrow().selected } else { None };
        match selected {
            Some(i) if typed.trim().is_empty() || actions::matches(&self.0.config.borrow().actions[i].name, &typed) => {
                self.run(Some(i), String::new())
            }
            _ => self.run(None, typed),
        }
    }

    /// Tab : le texte tapé devient une précision ; dans une conversation, il est envoyé tel quel.
    fn typed_to_precision(&self) {
        let typed = self.typed();
        if typed.trim().is_empty() {
            return;
        }
        if self.0.state.borrow().turns > 0 {
            self.run(None, typed);
            return;
        }
        self.0.state.borrow_mut().precisions.push(typed.trim().to_owned());
        self.set_typed("");
        self.update_chips();
    }

    // ------------------------------------------------------------------ pied

    /// Pied du menu : ce que font les touches dans l'état courant (charte : tout au clavier).
    fn refresh_footer(&self) {
        let (left, right) = (&self.0.w.footer_left, &self.0.w.footer_right);
        for b in [left, right] {
            while let Some(c) = b.first_child() {
                b.remove(&c);
            }
        }
        let item = |keys: &[&str], text: &str| {
            let b = gtk::Box::builder().spacing(4).build();
            b.append(&keycaps(keys));
            b.append(&label(text, &["caption"]));
            b
        };
        let s = self.0.state.borrow();
        let typed = !self.typed().trim().is_empty();
        let status = |s: &State| {
            let mut t = format!("{} · via Claude Code", model_name(&s.model));
            if let Some(d) = s.duration {
                t.push_str(&format!(" · {d:.1} s").replace('.', ","));
            }
            t
        };
        if let Some(msg) = &s.flash {
            left.append(&label(msg, &["caption", "flash"]));
        }
        if s.history_open {
            left.append(&item(&["Entrée"], "Rouvrir"));
            left.append(&item(&["Suppr"], "Supprimer"));
            right.append(&item(&["Échap"], "Retour"));
        } else if s.turns == 0 {
            left.append(&item(&["Entrée"], "Envoyer"));
            if let Some(a) = self.0.config.borrow().actions.iter().find(|a| a.short && a.shortcut.is_some()) {
                let k = accel_keys(a.shortcut.as_deref().unwrap_or_default());
                left.append(&item(&k.iter().map(String::as_str).collect::<Vec<_>>(), &a.name));
            }
            left.append(&item(&["Tab"], "Préciser"));
            right.append(&item(&["Échap"], "Fermer"));
        } else if s.busy {
            if s.flash.is_none() {
                left.append(&status_label(&status(&s)));
            }
            left.append(&item(&["Ctrl", "C"], "Copier tout"));
            right.append(&item(&["Échap"], "Arrêter"));
        } else {
            if s.error_banner.is_some() && !typed {
                left.append(&item(&["Entrée"], "Réessayer"));
            } else if s.last_short && !typed {
                left.append(&item(&["Entrée"], "Expliquer"));
            } else {
                if s.flash.is_none() {
                    left.append(&status_label(&status(&s)));
                }
                left.append(&item(&["Ctrl", "C"], "Copier tout"));
                if s.last.as_ref().is_some_and(|r| r.code_block(0).is_some()) {
                    left.append(&item(&["Alt", "1"], "Copier le code"));
                }
            }
            right.append(&item(&["Échap"], "Fermer"));
        }
    }

    /// Message passager à gauche du pied (« Copié »), effacé après 2 s.
    fn flash(&self, message: &str) {
        let id = {
            let mut s = self.0.state.borrow_mut();
            s.flash = Some(message.to_owned());
            s.flash_id += 1;
            s.flash_id
        };
        self.refresh_footer();
        let this = self.clone();
        glib::timeout_add_local_once(Duration::from_secs(2), move || {
            let current = this.0.state.borrow().flash_id == id;
            if current {
                this.0.state.borrow_mut().flash = None;
                this.refresh_footer();
            }
        });
    }

    // ------------------------------------------------------------------ ouverture / fermeture

    /// Raccourci global : ouvre le menu, ou le ferme s'il est déjà au premier plan.
    pub fn toggle(&self, activation_token: Option<String>) {
        let win = &self.0.w.window;
        if win.is_visible() && win.is_active() {
            self.hide();
        } else if win.is_visible() {
            self.present(activation_token);
        } else {
            self.open(activation_token);
        }
    }

    /// Ouvre le menu sur une nouvelle conversation, avec le presse-papier comme contexte.
    pub fn open(&self, activation_token: Option<String>) {
        self.reset();
        self.present(activation_token);
        self.load_clipboard();
        if self.0.config.borrow().prewarm {
            self.ensure_conversation(None);
        }
    }

    fn present(&self, activation_token: Option<String>) {
        let win = &self.0.w.window;
        if let Some(token) = activation_token {
            win.set_startup_id(&token);
        }
        self.0.w.conv_scroller.set_max_content_height(max_conversation_height());
        win.present();
        self.0.w.input.grab_focus();
    }

    pub fn hide(&self) {
        self.close_conversation();
        self.0.state.borrow_mut().generation += 1;
        self.0.w.window.set_visible(false);
        self.clear_conversation_view();
    }

    fn reset(&self) {
        self.close_conversation();
        {
            let mut s = self.0.state.borrow_mut();
            s.generation += 1;
            s.clip_loading = true;
            s.queued = None;
            s.clip_text = None;
            s.images.clear();
            s.precisions.clear();
            s.header_images.clear();
            s.header_text_len = None;
            s.turns = 0;
            s.last = None;
            s.last_short = false;
            s.last_sent = None;
            s.error_banner = None;
            s.duration = None;
            s.model = self.0.config.borrow().model.clone();
            s.follow = true;
            s.selected = Some(0);
            s.flash = None;
            s.history_id = None;
            s.title.clear();
            s.transcript.clear();
            s.history_open = false;
        }
        self.0.state.borrow_mut().selected = Some(self.0.config.borrow().default_action());
        self.0.w.history_area.set_visible(false);
        self.clear_conversation_view();
        self.move_input(false);
        self.set_typed("");
        self.clear_banners();
        if let Some(err) = &self.0.config_error {
            self.add_banner(banner(BannerKind::Error, "Réglages ignorés", err, None));
        }
        self.0.w.model_label.set_label(&model_name(&self.0.config.borrow().model));
        self.update_chips();
        self.update_actions();
    }

    fn clear_conversation_view(&self) {
        let c = &self.0.w.conversation;
        while let Some(child) = c.first_child() {
            c.remove(&child);
        }
        self.0.w.conv_scroller.set_visible(false);
    }

    /// Place le champ de saisie en haut (avant l'envoi) ou en bas, sous la conversation.
    fn move_input(&self, conversation: bool) {
        let w = &self.0.w;
        let target: &gtk::Box = if conversation { &w.followup } else { &w.top };
        if w.input_box.parent().as_ref() != Some(target.upcast_ref()) {
            if let Some(p) = w.input_box.parent().and_downcast::<gtk::Box>() {
                p.remove(&w.input_box);
            }
            target.append(&w.input_box);
        }
        w.followup.set_visible(conversation);
        w.asked.set_visible(conversation);
        w.input.grab_focus();
    }

    fn clear_banners(&self) {
        let b = &self.0.w.banners;
        while let Some(c) = b.first_child() {
            b.remove(&c);
        }
        b.set_visible(false);
    }

    fn add_banner(&self, widget: gtk::Box) {
        self.0.w.banners.append(&widget);
        self.0.w.banners.set_visible(true);
    }

    fn load_clipboard(&self) {
        let generation = self.0.state.borrow().generation;
        let this = self.clone();
        glib::spawn_future_local(async move {
            let result = clipboard::read().await;
            if this.0.state.borrow().generation != generation {
                return;
            }
            match result {
                Ok(clipboard::Context::Image { image, width, height, thumbnail }) => {
                    this.add_image(image, &thumbnail, (width, height));
                }
                Ok(clipboard::Context::Text(t)) => this.0.state.borrow_mut().clip_text = Some(t),
                Ok(clipboard::Context::Empty) => this.add_banner(banner(
                    BannerKind::Info,
                    "Pas d'image dans le presse-papier",
                    "Fais une capture, ou tape ta question.",
                    None,
                )),
                Err(e) => this.add_banner(banner(BannerKind::Error, "Presse-papier illisible", &e, None)),
            }
            this.update_chips();
            this.update_actions();
            let queued = {
                let mut s = this.0.state.borrow_mut();
                s.clip_loading = false;
                s.queued.take()
            };
            if let Some((action, typed)) = queued {
                this.run(action, typed);
            }
        });
    }

    // ------------------------------------------------------------------ contexte (F8)

    fn add_image(&self, image: Image, thumbnail: &[u8], size: (u32, u32)) {
        let fingerprint = clipboard::fingerprint(thumbnail);
        let mut s = self.0.state.borrow_mut();
        if s.images.iter().any(|a| a.fingerprint == fingerprint) {
            drop(s);
            self.flash("Image déjà jointe");
            return;
        }
        if s.images.len() >= MAX_IMAGES {
            drop(s);
            self.flash(&format!("{MAX_IMAGES} images au maximum"));
            return;
        }
        let texture = gdk::Texture::from_bytes(&glib::Bytes::from(thumbnail)).ok();
        s.images.push(Attachment { image, texture, fingerprint, size, thumb_bytes: thumbnail.to_vec() });
        drop(s);
        self.clear_banners();
    }

    /// Ajoute une image venue d'ailleurs (glisser-déposer) après l'avoir préparée.
    fn add_image_bytes(&self, bytes: Vec<u8>) {
        let generation = self.0.state.borrow().generation;
        let this = self.clone();
        glib::spawn_future_local(async move {
            let prepared = gio::spawn_blocking(move || clipboard::prepare_any(bytes)).await;
            if this.0.state.borrow().generation != generation {
                return;
            }
            match prepared {
                Ok(Ok(clipboard::Context::Image { image, width, height, thumbnail })) => {
                    this.add_image(image, &thumbnail, (width, height));
                    this.update_chips();
                    this.update_actions();
                }
                Ok(Err(e)) => this.flash(&format!("Image refusée : {e}")),
                _ => {}
            }
        });
    }

    fn clipboard_has_image(&self) -> bool {
        let formats = self.0.w.window.clipboard().formats();
        formats.contains_type(gdk::Texture::static_type())
            || formats.contain_mime_type("image/png")
            || formats.contain_mime_type("image/jpeg")
    }

    fn paste_image(&self) {
        let generation = self.0.state.borrow().generation;
        let this = self.clone();
        glib::spawn_future_local(async move {
            // Même lecture qu'à l'ouverture : la même capture est reconnue comme déjà jointe.
            if let Ok(clipboard::Context::Image { image, width, height, thumbnail }) = clipboard::read().await {
                if this.0.state.borrow().generation != generation {
                    return;
                }
                this.add_image(image, &thumbnail, (width, height));
                this.update_chips();
                this.update_actions();
            }
        });
    }

    fn on_drop(&self, value: &glib::Value) -> bool {
        if let Ok(files) = value.get::<gdk::FileList>() {
            for file in files.files() {
                let this = self.clone();
                glib::spawn_future_local(async move {
                    match file.load_bytes_future().await {
                        Ok((bytes, _)) => this.add_image_bytes(bytes.to_vec()),
                        Err(e) => this.flash(&format!("Fichier illisible : {e}")),
                    }
                });
            }
            return true;
        }
        if let Ok(texture) = value.get::<gdk::Texture>() {
            self.add_image_bytes(texture.save_to_png_bytes().to_vec());
            return true;
        }
        false
    }

    /// Retour arrière sur un champ vide : précision, puis image, puis texte copié.
    fn remove_last_context(&self) -> bool {
        let removed = {
            let mut s = self.0.state.borrow_mut();
            s.precisions.pop().is_some() || s.images.pop().is_some() || s.clip_text.take().is_some()
        };
        if removed {
            self.update_chips();
        }
        removed
    }

    /// Puces de contexte (composant CaptureChip) dans la barre du haut.
    fn update_chips(&self) {
        let chips = &self.0.w.chips;
        while let Some(c) = chips.first_child() {
            chips.remove(&c);
        }
        let s = self.0.state.borrow();
        let remove_button = |this: &Self, what: Box<dyn Fn(&mut State)>| {
            let b = gtk::Button::builder().valign(gtk::Align::Center).focusable(false).tooltip_text("Retirer").build();
            b.set_child(Some(&theme::icon("declic-fermer-symbolic", theme::Role::Dim)));
            b.add_css_class("flat");
            b.add_css_class("circular");
            b.add_css_class("chip-remove");
            let this = this.clone();
            b.connect_clicked(move |_| {
                what(&mut this.0.state.borrow_mut());
                this.update_chips();
                this.update_actions();
            });
            b
        };
        let chip = |leading: gtk::Widget, title: &str, sub: &str, remove: Option<Box<dyn Fn(&mut State)>>| {
            let c = gtk::Box::builder().spacing(12).valign(gtk::Align::Center).build();
            c.add_css_class("chip");
            c.append(&leading);
            let meta = gtk::Box::builder().orientation(gtk::Orientation::Vertical).valign(gtk::Align::Center).build();
            meta.append(&label(title, &["caption-heading"]));
            if !sub.is_empty() {
                let l = label(sub, &["caption", "dim-label"]);
                l.set_ellipsize(gtk::pango::EllipsizeMode::End);
                l.set_max_width_chars(22);
                meta.append(&l);
            }
            c.append(&meta);
            if let Some(r) = remove {
                c.append(&remove_button(self, r));
            }
            c
        };
        let images = s.header_images.iter().map(|a| (a, None)).chain(s.images.iter().enumerate().map(|(i, a)| (a, Some(i))));
        for (n, (a, pending)) in images.enumerate() {
            let thumb = gtk::Picture::builder()
                .content_fit(gtk::ContentFit::Cover)
                .can_shrink(true)
                .width_request(56)
                .height_request(34)
                .overflow(gtk::Overflow::Hidden)
                .build();
            thumb.set_paintable(a.texture.as_ref());
            thumb.add_css_class("thumb");
            let remove: Option<Box<dyn Fn(&mut State)>> = pending.map(|i| {
                Box::new(move |s: &mut State| {
                    if i < s.images.len() {
                        s.images.remove(i);
                    }
                }) as Box<dyn Fn(&mut State)>
            });
            if n == 0 {
                let mut sub = format!("{} × {}", a.size.0, a.size.1);
                if pending.is_some() && s.sent_fingerprints.contains(&a.fingerprint) {
                    sub.push_str(" · déjà envoyée");
                }
                chips.append(&chip(thumb.upcast(), "Capture jointe", &sub, remove));
            } else {
                // Images suivantes : miniature seule, pour laisser la place au champ.
                let c = gtk::Box::builder().spacing(4).valign(gtk::Align::Center).build();
                c.add_css_class("chip");
                c.append(&thumb);
                if let Some(r) = remove {
                    c.append(&remove_button(self, r));
                }
                chips.append(&c);
            }
        }
        if let Some(n) = s.header_text_len {
            chips.append(&chip(theme::icon("declic-texte-symbolic", theme::Role::Dim).upcast(), "Texte copié", &format!("{n} caractères"), None));
        }
        if let Some(t) = &s.clip_text {
            let icon = theme::icon("declic-texte-symbolic", theme::Role::Dim);
            chips.append(&chip(
                icon.upcast(),
                "Texte copié",
                &format!("{} caractères", t.chars().count()),
                Some(Box::new(|s| s.clip_text = None)),
            ));
        }
        for (i, p) in s.precisions.iter().enumerate() {
            let icon = theme::icon("declic-repondre-symbolic", theme::Role::Dim);
            chips.append(&chip(
                icon.upcast(),
                "Précision",
                p,
                Some(Box::new(move |s| {
                    if i < s.precisions.len() {
                        s.precisions.remove(i);
                    }
                })),
            ));
        }
        let any = chips.first_child().is_some();
        chips.set_visible(any);
        self.0.w.top_mark.set_visible(!any);
    }

    // ------------------------------------------------------------------ conversation

    /// Garantit une conversation vivante ; `first_model` impose un modèle si aucun tour n'a eu lieu.
    fn ensure_conversation(&self, first_model: Option<&str>) -> Rc<dyn Conversation> {
        let (existing, turns, model) = {
            let s = self.0.state.borrow();
            (s.conv.clone(), s.turns, first_model.map_or(s.model.clone(), str::to_owned))
        };
        if let Some(c) = &existing
            && c.is_alive()
            && (turns > 0 || c.model() == model)
        {
            return c.clone();
        }
        if let Some(c) = existing {
            c.close();
        }
        if turns > 0 {
            self.flash("Claude Code s'est arrêté : nouvelle conversation");
        }
        self.start_conversation(&model, None)
    }

    /// Ouvre une conversation (reprise d'un jeton de l'historique si donné).
    fn start_conversation(&self, model: &str, resume: Option<&str>) -> Rc<dyn Conversation> {
        let conv_id = {
            let mut s = self.0.state.borrow_mut();
            s.conv_id += 1;
            s.conv_id
        };
        let this = self.clone();
        let system = self.0.config.borrow().system_prompt();
        let conv = self.0.provider.borrow().start(
            &system,
            model,
            resume,
            Rc::new(move |event| this.on_event(conv_id, event)),
        );
        self.0.state.borrow_mut().conv = Some(conv.clone());
        conv
    }

    fn close_conversation(&self) {
        let conv = {
            let mut s = self.0.state.borrow_mut();
            s.busy = false;
            s.conv_id += 1;
            s.conv.take()
        };
        if let Some(c) = conv {
            c.close();
        }
    }

    /// Envoie un message : action rapide (ou aucune) + texte tapé + contexte en attente.
    fn run(&self, action: Option<usize>, typed: String) {
        {
            let mut s = self.0.state.borrow_mut();
            if s.busy {
                drop(s);
                self.flash("Réponse en cours : Échap pour l'arrêter");
                return;
            }
            if s.clip_loading {
                s.queued = Some((action, typed));
                return;
            }
        }
        let action = action.map(|i| self.0.config.borrow().actions[i].clone());
        let (text, images, first) = {
            let s = self.0.state.borrow();
            let first = s.turns == 0;
            let parts = prompt::Parts {
                clipboard_text: s.clip_text.as_deref(),
                action_prompt: action.as_ref().map_or("", |a| a.prompt.as_str()),
                precisions: &s.precisions,
                typed: &typed,
                has_image: !s.images.is_empty(),
            };
            let no_context = s.images.is_empty() && s.clip_text.is_none() && s.precisions.is_empty() && typed.trim().is_empty();
            if (first && no_context) || (!first && parts.is_empty()) {
                drop(s);
                if first {
                    self.clear_banners();
                    self.add_banner(banner(
                        BannerKind::Info,
                        "Rien à envoyer",
                        "Fais une capture, ou tape ta question.",
                        None,
                    ));
                    self.update_actions();
                }
                return;
            }
            let images: Vec<(Image, u64)> = s.images.iter().map(|a| (a.image.clone(), a.fingerprint)).collect();
            (prompt::compose(&parts), images, first)
        };
        let short = action.as_ref().is_some_and(|a| a.short);

        // Ce qui a été demandé : dans la barre du haut au premier tour, en bulle ensuite.
        let asked = {
            let s = self.0.state.borrow();
            let mut pieces: Vec<String> = Vec::new();
            if let Some(a) = &action
                && !(first && a.prompt.is_empty() && (!typed.trim().is_empty() || !s.precisions.is_empty()))
            {
                pieces.push(a.name.clone());
            }
            pieces.extend(s.precisions.iter().cloned());
            if !typed.trim().is_empty() {
                pieces.push(typed.trim().to_owned());
            }
            pieces.join(" · ")
        };
        self.clear_banners();
        {
            let mut s = self.0.state.borrow_mut();
            s.pending_asked = asked.clone();
            if first {
                s.title = asked.clone();
                s.title_from_answer = typed.trim().is_empty() && s.precisions.is_empty();
            }
        }
        if first {
            self.0.w.asked.set_label(&asked);
        } else {
            let bubble = gtk::Label::builder().label(&asked).wrap(true).xalign(0.0).selectable(true).halign(gtk::Align::End).build();
            bubble.add_css_class("user-turn");
            self.0.w.conversation.append(&bubble);
        }

        let conv = self.ensure_conversation(if first { action.as_ref().and_then(|a| a.model.as_deref()) } else { None });
        let message = Message { text, images: images.iter().map(|(i, _)| i.clone()).collect() };
        {
            let mut s = self.0.state.borrow_mut();
            s.sent_fingerprints.extend(images.iter().map(|(_, f)| *f));
            let sent_images = std::mem::take(&mut s.images);
            if first {
                s.header_images = sent_images;
                s.header_text_len = s.clip_text.as_ref().map(|t| t.chars().count());
            }
            s.clip_text = None;
            s.precisions.clear();
            s.turns += 1;
            s.last_sent = Some(Sent { message: message.clone(), short });
        }
        self.0.w.conv_scroller.set_visible(true);
        self.move_input(true);
        self.set_typed("");
        self.update_chips();
        self.start_turn(&conv, message, short);
    }

    /// Ajoute la zone de réponse et envoie le message.
    fn start_turn(&self, conv: &Rc<dyn Conversation>, message: Message, short: bool) {
        let response = ResponseView::new(short);
        let prev = self.0.state.borrow_mut().last.replace(response.clone());
        if let Some(prev) = prev {
            prev.set_shortcuts_active(false);
        }
        self.0.w.conversation.append(&response.widget());
        {
            let mut s = self.0.state.borrow_mut();
            s.busy = true;
            s.follow = true;
            s.last_short = short;
            s.error_banner = None;
            s.sent_at = Some(Instant::now());
            s.first_at = None;
            s.duration = None;
        }
        self.update_actions();
        conv.send(message);
    }

    /// « Réessayer » : renvoie le dernier message à la place de la réponse en erreur.
    fn retry(&self) {
        let (sent, error, last) = {
            let mut s = self.0.state.borrow_mut();
            (s.last_sent.clone(), s.error_banner.take(), s.last.take())
        };
        let Some(sent) = sent else { return };
        for w in [error, last.map(|r| r.widget().upcast())].into_iter().flatten() {
            self.0.w.conversation.remove(&w);
        }
        let conv = self.ensure_conversation(None);
        self.start_turn(&conv, sent.message, sent.short);
    }

    fn on_event(&self, conv_id: u64, event: Event) {
        if self.0.state.borrow().conv_id != conv_id {
            return;
        }
        let last = self.0.state.borrow().last.clone();
        match event {
            Event::Text(t) => {
                {
                    let mut s = self.0.state.borrow_mut();
                    if s.first_at.is_none() {
                        s.first_at = Some(Instant::now());
                    }
                }
                if let Some(r) = last {
                    r.append(&t);
                }
            }
            Event::TurnDone => {
                self.end_turn(last.as_ref());
                let answer = last.as_ref().map(|r| r.text()).unwrap_or_default();
                {
                    let mut s = self.0.state.borrow_mut();
                    let asked = std::mem::take(&mut s.pending_asked);
                    let short = s.last_short;
                    if s.transcript.is_empty() && s.title_from_answer {
                        s.title = summary_title(&answer);
                    }
                    s.transcript.push(Turn { asked, answer: answer.clone(), short });
                }
                self.save_history();
                if prompt::asks_question(&answer) {
                    self.0.w.conversation.append(&banner(
                        BannerKind::Info,
                        "Claude demande une précision",
                        &last_line(&answer),
                        None,
                    ));
                }
                self.update_actions();
            }
            Event::Interrupted => {
                self.end_turn(last.as_ref());
                self.flash("Arrêté");
            }
            Event::Error(e) => {
                self.end_turn(last.as_ref());
                self.show_error(&e);
            }
            Event::Closed => {
                let mut s = self.0.state.borrow_mut();
                s.conv = None;
                s.busy = false;
            }
        }
    }

    fn show_error(&self, e: &ErrorText) {
        // Une réponse vide n'a rien à montrer : le bandeau prend sa place.
        let empty = self.0.state.borrow().last.as_ref().is_some_and(|r| r.is_empty());
        if empty && let Some(r) = self.0.state.borrow_mut().last.take() {
            self.0.w.conversation.remove(&r.widget());
        }
        let this = self.clone();
        let b = banner(BannerKind::Error, &e.title, &e.detail, Some(("Réessayer", Box::new(move || this.retry()))));
        self.0.w.conversation.append(&b);
        self.0.state.borrow_mut().error_banner = Some(b.upcast());
        self.update_actions();
    }

    /// Fin d'un tour : mesure la durée, remet le champ au premier plan.
    fn end_turn(&self, last: Option<&ResponseView>) {
        if let Some(r) = last {
            r.finish();
        }
        {
            let mut s = self.0.state.borrow_mut();
            s.busy = false;
            s.duration = s.sent_at.map(|t| t.elapsed().as_secs_f64());
        }
        self.update_actions();
        self.0.w.input.grab_focus();
    }

    fn interrupt(&self) {
        let conv = self.0.state.borrow().conv.clone();
        if let Some(c) = conv {
            c.interrupt();
        }
    }

    // ------------------------------------------------------------------ historique (F17)

    /// Enregistre la conversation en cours (après chaque réponse).
    fn save_history(&self) {
        if !self.0.config.borrow().history {
            return;
        }
        let record = {
            let s = self.0.state.borrow();
            if s.transcript.is_empty() {
                return;
            }
            history::Record {
                id: s.history_id,
                title: if s.title.is_empty() { "Conversation".into() } else { s.title.clone() },
                model: s.model.clone(),
                access: self.0.provider.borrow().access().into(),
                resume: s.conv.as_ref().and_then(|c| c.resume_token()),
                thumbnail: s.header_images.first().map(|a| a.thumb_bytes.clone()),
                turns: s.transcript.clone(),
            }
        };
        match history::with(|h| h.save(&record)) {
            Some(Ok((id, pruned))) => {
                self.0.state.borrow_mut().history_id = Some(id);
                for (access, token) in pruned {
                    claude::forget(&access, &token);
                }
            }
            Some(Err(e)) => eprintln!("declic : historique non enregistré ({e})"),
            None => {}
        }
    }

    /// Ctrl+H : liste des conversations à la place des actions rapides.
    pub fn open_history(&self) {
        if self.0.state.borrow().busy {
            self.flash("Réponse en cours : Échap pour l'arrêter");
            return;
        }
        if !self.0.w.window.is_visible() {
            self.reset();
            self.present(None);
        }
        let items = history::with(|h| h.list()).and_then(|r| r.ok()).unwrap_or_default();
        let list = &self.0.w.history_list;
        while let Some(c) = list.first_child() {
            list.remove(&c);
        }
        let now = history::now_ts();
        for item in &items {
            let row_box = gtk::Box::builder().spacing(12).build();
            row_box.add_css_class("action-row");
            let thumb = gtk::Picture::builder()
                .content_fit(gtk::ContentFit::Cover)
                .can_shrink(true)
                .width_request(56)
                .height_request(34)
                .overflow(gtk::Overflow::Hidden)
                .build();
            thumb.add_css_class("thumb");
            match item.thumbnail.as_ref().and_then(|b| gdk::Texture::from_bytes(&glib::Bytes::from(b)).ok()) {
                Some(t) => thumb.set_paintable(Some(&t)),
                None => thumb.set_visible(false),
            }
            row_box.append(&thumb);
            let text = gtk::Box::builder().orientation(gtk::Orientation::Vertical).hexpand(true).valign(gtk::Align::Center).build();
            let title = label(&item.title, &["action-title"]);
            title.set_ellipsize(gtk::pango::EllipsizeMode::End);
            text.append(&title);
            let exchanges = if item.turns > 1 { format!(" · {} échanges", item.turns) } else { String::new() };
            text.append(&label(&format!("{}{exchanges}", history::format_date(item.updated_at, now)), &["caption", "dim-label"]));
            row_box.append(&text);
            list.append(&gtk::ListBoxRow::builder().child(&row_box).focusable(false).build());
        }
        let empty = items.is_empty();
        {
            let mut s = self.0.state.borrow_mut();
            s.history_items = items;
            s.history_selected = 0;
            s.history_open = true;
        }
        self.clear_banners();
        if empty {
            let detail = if self.0.config.borrow().history {
                "Les conversations apparaissent ici après la première réponse."
            } else {
                "L'historique est désactivé dans les Réglages (Ctrl+,)."
            };
            self.add_banner(banner(BannerKind::Info, "Aucune conversation pour l'instant", detail, None));
        }
        self.0.w.list_area.set_visible(false);
        self.0.w.conv_scroller.set_visible(false);
        self.0.w.followup.set_visible(false);
        self.0.w.history_area.set_visible(!empty);
        if let Some(row) = list.row_at_index(0) {
            list.select_row(Some(&row));
        }
        self.refresh_footer();
    }

    fn close_history(&self) {
        self.0.state.borrow_mut().history_open = false;
        self.0.w.history_area.set_visible(false);
        self.clear_banners();
        let turns = self.0.state.borrow().turns;
        self.0.w.conv_scroller.set_visible(turns > 0);
        self.0.w.followup.set_visible(turns > 0);
        self.update_actions();
    }

    fn move_history(&self, delta: i32) {
        let n = self.0.state.borrow().history_items.len();
        if n == 0 {
            return;
        }
        let i = {
            let mut s = self.0.state.borrow_mut();
            s.history_selected = (s.history_selected as i32 + delta).rem_euclid(n as i32) as usize;
            s.history_selected
        };
        if let Some(row) = self.0.w.history_list.row_at_index(i as i32) {
            self.0.w.history_list.select_row(Some(&row));
            row.grab_focus();
            self.0.w.input.grab_focus();
        }
    }

    fn delete_selected(&self) {
        let id = {
            let s = self.0.state.borrow();
            s.history_items.get(s.history_selected).map(|i| i.id)
        };
        let Some(id) = id else { return };
        if let Some(Ok(Some((access, token)))) = history::with(|h| h.delete(id)) {
            claude::forget(&access, &token);
        }
        if self.0.state.borrow().history_id == Some(id) {
            self.0.state.borrow_mut().history_id = None;
        }
        self.open_history();
        self.flash("Supprimée");
    }

    fn reopen_selected(&self) {
        let id = {
            let s = self.0.state.borrow();
            s.history_items.get(s.history_selected).map(|i| i.id)
        };
        if let Some(id) = id {
            self.reopen(id);
        }
    }

    /// Rouvre une conversation de l'historique et la reprend là où elle s'était arrêtée.
    fn reopen(&self, id: i64) {
        let Some(Ok(Some(record))) = history::with(|h| h.get(id)) else {
            self.flash("Conversation introuvable");
            return;
        };
        self.reset();
        {
            let mut s = self.0.state.borrow_mut();
            s.clip_loading = false;
            s.history_id = Some(id);
            s.title = record.title.clone();
            s.model = record.model.clone();
            s.turns = record.turns.len();
            s.transcript = record.turns.clone();
            if let Some(bytes) = &record.thumbnail {
                let texture = gdk::Texture::from_bytes(&glib::Bytes::from(bytes)).ok();
                let size = texture.as_ref().map_or((0, 0), |t| (t.width() as u32, t.height() as u32));
                s.header_images.push(Attachment {
                    image: Image { bytes: bytes.clone(), media_type: "image/png" },
                    texture,
                    fingerprint: clipboard::fingerprint(bytes),
                    size,
                    thumb_bytes: bytes.clone(),
                });
            }
        }
        self.0.w.asked.set_label(&record.title);
        self.0.w.model_label.set_label(&model_name(&record.model));
        let count = record.turns.len();
        for (i, turn) in record.turns.iter().enumerate() {
            if i > 0 {
                let bubble = gtk::Label::builder().label(&turn.asked).wrap(true).xalign(0.0).selectable(true).halign(gtk::Align::End).build();
                bubble.add_css_class("user-turn");
                self.0.w.conversation.append(&bubble);
            }
            let view = ResponseView::new(turn.short);
            view.append(&turn.answer);
            view.finish();
            view.set_shortcuts_active(i + 1 == count);
            self.0.w.conversation.append(&view.widget());
            if i + 1 == count {
                let mut s = self.0.state.borrow_mut();
                s.last = Some(view);
                s.last_short = turn.short;
            }
        }
        // Reprise avec le contexte si le jeton vient du mode d'accès actuel.
        let same_access = record.access == self.0.provider.borrow().access();
        let resume = record.resume.as_deref().filter(|_| same_access);
        self.start_conversation(&record.model, resume);
        if resume.is_none() {
            self.flash("Reprise sans le contexte : mode d'accès différent");
        }
        self.0.w.conv_scroller.set_visible(true);
        self.move_input(true);
        self.update_chips();
        self.update_actions();
        self.present(None);
    }

    // ------------------------------------------------------------------ autres commandes

    /// Ctrl+O (F18) : copie la capture (ou la question) et ouvre claude.ai pour continuer là-bas.
    fn open_in_claude_ai(&self) {
        let (image, text) = {
            let s = self.0.state.borrow();
            let image = s.images.first().or(s.header_images.first()).map(|a| a.image.bytes.clone());
            let typed = self.typed();
            let text = if !typed.trim().is_empty() { typed } else { s.title.clone() };
            (image, text)
        };
        let clipboard = self.0.w.window.clipboard();
        let copied = match image.and_then(|b| gdk::Texture::from_bytes(&glib::Bytes::from_owned(b)).ok()) {
            Some(texture) => {
                clipboard.set_texture(&texture);
                "Capture copiée : colle-la dans claude.ai (Ctrl+V)"
            }
            None if !text.trim().is_empty() => {
                clipboard.set_text(&text);
                "Question copiée : colle-la dans claude.ai (Ctrl+V)"
            }
            None => "Rien à copier",
        };
        if gio::AppInfo::launch_default_for_uri("https://claude.ai/new", None::<&gio::AppLaunchContext>).is_err() {
            self.flash("Impossible d'ouvrir le navigateur");
            return;
        }
        self.flash(copied);
        // Laisse le temps de lire le message, puis libère l'écran pour le navigateur.
        let this = self.clone();
        glib::timeout_add_local_once(Duration::from_millis(1200), move || {
            if !this.0.state.borrow().busy {
                this.hide();
            }
        });
    }

    /// Ctrl+, : fenêtre Réglages.
    pub fn show_settings(&self) {
        let this = self.clone();
        let config = self.0.config.borrow().clone();
        let win = &self.0.w.window;
        let parent: Option<gtk::Widget> = win.is_visible().then(|| win.clone().upcast());
        crate::settings::show(parent.as_ref(), config, Rc::new(move || this.reload_config()));
    }

    /// Relit les réglages après un changement dans la fenêtre Réglages.
    pub fn reload_config(&self) {
        let (new, error) = config::load();
        if let Some(e) = error {
            self.flash(&format!("Réglages : {e}"));
            return;
        }
        let access_changed = new.access != self.0.config.borrow().access || new.history != self.0.config.borrow().history;
        if access_changed {
            *self.0.provider.borrow_mut() = claude::provider_for(&new);
        }
        let idle = self.0.state.borrow().turns == 0;
        if idle {
            self.0.state.borrow_mut().model = new.model.clone();
            self.0.w.model_label.set_label(&model_name(&new.model));
        }
        *self.0.config.borrow_mut() = new;
        if idle && self.0.w.window.is_visible() && self.0.config.borrow().prewarm {
            // Conversation préparée avec les nouveaux réglages (modèle, langue, mode d'accès).
            if let Some(c) = self.0.state.borrow_mut().conv.take() {
                c.close();
            }
            self.ensure_conversation(None);
        }
        self.refresh_footer();
    }

    /// F5 : outil de capture de GNOME, puis menu avec la capture.
    pub fn capture_then_open(&self, activation_token: Option<String>) {
        if self.0.w.window.is_visible() {
            self.hide();
        }
        let this = self.clone();
        glib::spawn_future_local(async move {
            match crate::shortcut::take_screenshot().await {
                Ok(Some(path)) => match std::fs::read(&path) {
                    Ok(bytes) => this.open_with_image(bytes, activation_token),
                    Err(e) => eprintln!("declic : capture illisible ({e})"),
                },
                Ok(None) => {}
                Err(e) => eprintln!("declic : capture impossible ({e})"),
            }
        });
    }

    /// Ouvre le menu avec cette image comme contexte (au lieu du presse-papier).
    fn open_with_image(&self, bytes: Vec<u8>, activation_token: Option<String>) {
        self.reset();
        self.0.state.borrow_mut().clip_loading = false;
        self.present(activation_token);
        self.add_image_bytes(bytes);
        if self.0.config.borrow().prewarm {
            self.ensure_conversation(None);
        }
    }

    // ------------------------------------------------------------------ tests

    pub fn debug_send(&self) {
        self.activate();
    }

    pub fn debug_type(&self, text: &str) {
        self.set_typed(text);
    }

    pub fn debug_key(&self, name: &str) {
        if let Some((key, mods)) = gtk::accelerator_parse(name) {
            self.on_key(key, mods);
        }
    }

    pub fn debug_error(&self) {
        self.move_input(true);
        self.0.w.conv_scroller.set_visible(true);
        self.0.w.asked.set_label("Pourquoi ce test échoue ?");
        self.0.state.borrow_mut().turns = 1;
        self.show_error(&claude::stream_json::explain_error("Invalid API key · Please run /login", None));
    }

    /// Enregistre la fenêtre en PNG, fond compris (vérification visuelle sans capture d'écran).
    pub fn debug_snapshot(&self, path: &str) {
        let win = &self.0.w.window;
        let (w, h) = (win.width() as f64, win.height() as f64);
        let paintable = gtk::WidgetPaintable::new(Some(win));
        let snapshot = gtk::Snapshot::new();
        paintable.snapshot(&snapshot, w, h);
        if let (Some(node), Some(renderer)) = (snapshot.to_node(), win.renderer()) {
            let _ = renderer.render_texture(&node, None).save_to_png(path);
            eprintln!("declic : capture {path} ({w}×{h})");
        }
    }

    // ------------------------------------------------------------------ modèle

    fn cycle_model(&self) {
        if self.0.state.borrow().turns > 0 {
            self.flash("Le modèle se choisit avant la première question");
            return;
        }
        let model = {
            let mut s = self.0.state.borrow_mut();
            let i = MODELS.iter().position(|m| *m == s.model).map_or(0, |i| (i + 1) % MODELS.len());
            s.model = MODELS[i].to_owned();
            s.model.clone()
        };
        self.0.w.model_label.set_label(&model_name(&model));
        if self.0.config.borrow().prewarm {
            self.ensure_conversation(None);
        }
        self.refresh_footer();
    }
}

/// Hauteur maximale de la conversation : la fenêtre s'agrandit vers le bas jusqu'à 70 % de
/// l'écran (charte), puis défile.
fn max_conversation_height() -> i32 {
    let height = gdk::Display::default()
        .and_then(|d| d.monitors().item(0))
        .and_then(|m| m.downcast::<gdk::Monitor>().ok())
        .map_or(900, |m| m.geometry().height());
    ((height as f64 * 0.70) as i32 - 190).max(240)
}

#[cfg(test)]
mod tests {
    use super::{inline_code_markup, last_line};

    #[test]
    fn inline_code() {
        assert_eq!(inline_code_markup("Lance `claude login` <ici>"), "Lance <tt>claude login</tt> &lt;ici&gt;");
    }

    #[test]
    fn titles_from_answers() {
        assert_eq!(super::summary_title("**B. Réseau** (couche 3).\n\nDétail"), "B. Réseau (couche 3).");
        assert!(super::summary_title(&"x".repeat(200)).ends_with('…'));
    }

    #[test]
    fn question_line() {
        assert_eq!(last_line("Il manque une info.\n\n**Python 2 ou 3 ?**\n"), "Python 2 ou 3 ?");
    }
}
