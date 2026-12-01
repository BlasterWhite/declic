//! Charte graphique (`design-system/`) : jetons de couleur, icônes, logo et coloration du code.
//!
//! Les jetons de `design-system/tokens.json` deviennent des variables CSS (`--dc-*`) et
//! remplacent les couleurs d'Adwaita (accent violet de la marque, fonds). Le fournisseur CSS
//! des jetons est remplacé quand GNOME passe du thème clair au sombre ; `style.css` n'utilise
//! que ces variables.
use std::cell::RefCell;
use std::path::PathBuf;

use gtk4::prelude::*;
use gtk4::{self as gtk, gdk, glib};
use libadwaita as adw;

/// Jetons de couleur : (nom, clair, sombre), recopiés de design-system/tokens.json.
const COLORS: &[(&str, &str, &str)] = &[
    ("brand-purple", "#813d9c", "#813d9c"),
    ("brand-magenta", "#e0408d", "#e0408d"),
    ("brand-pink", "#ff9fd0", "#ff9fd0"),
    ("brand-cyan", "#33c7de", "#33c7de"),
    ("window-bg", "#fafafb", "#222226"),
    ("view-bg", "#ffffff", "#1d1d20"),
    ("card-bg", "#ffffff", "#2e2e32"),
    ("popover-bg", "#ffffff", "#36363a"),
    ("button-bg", "#e8e8ea", "#3a3a3e"),
    ("row-hover", "#ededef", "#303034"),
    ("fg", "#333337", "#ffffff"),
    ("fg-dim", "#6b6b70", "#a8a8ad"),
    ("border", "#d9d9dc", "#434347"),
    ("accent-bg", "#813d9c", "#813d9c"),
    ("accent-fg", "#ffffff", "#ffffff"),
    ("accent", "#813d9c", "#dc8add"),
    ("accent-tint", "#f3e8f7", "#3b2547"),
    ("spark", "#e0408d", "#ff9fd0"),
    ("link", "#1c7186", "#5ee0f0"),
    ("info-bg", "#e0f5f8", "#15373d"),
    ("code-bg", "#f2f2f4", "#18181b"),
    ("code-keyword", "#8a2fa3", "#dc8add"),
    ("code-string", "#1b6e3c", "#8ff0a4"),
    ("success", "#1b8553", "#78e9ab"),
    ("warning", "#9c6e03", "#ffc252"),
    ("error", "#c01c28", "#ff938c"),
    ("error-bg", "#fde5e6", "#4a1c20"),
];

const SHADOW_WINDOW: (&str, &str) = (
    "0 1px 3px rgba(0,0,0,0.12), 0 12px 32px rgba(0,0,0,0.18)",
    "0 1px 3px rgba(0,0,0,0.4), 0 12px 32px rgba(0,0,0,0.55)",
);
const SHADOW_CARD: (&str, &str) = (
    "0 0 0 1px rgba(0,0,6,0.04), 0 1px 3px 1px rgba(0,0,6,0.08)",
    "0 0 0 1px rgba(0,0,6,0.1), 0 1px 3px 1px rgba(0,0,6,0.22)",
);

fn color(name: &str, dark: bool) -> &'static str {
    COLORS
        .iter()
        .find(|(n, _, _)| *n == name)
        .map(|(_, l, d)| if dark { *d } else { *l })
        .unwrap_or_else(|| panic!("jeton inconnu : {name}"))
}

/// Variables CSS du thème : jetons `--dc-*`, et couleurs d'Adwaita alignées sur la charte.
pub fn tokens_css(dark: bool) -> String {
    let mut css = String::from(":root {\n");
    for (name, light, dark_value) in COLORS {
        css.push_str(&format!("  --dc-{name}: {};\n", if dark { dark_value } else { light }));
    }
    let pick = |p: (&'static str, &'static str)| if dark { p.1 } else { p.0 };
    css.push_str(&format!("  --dc-shadow-window: {};\n", pick(SHADOW_WINDOW)));
    css.push_str(&format!("  --dc-shadow-card: {};\n", pick(SHADOW_CARD)));
    for (adw_var, token) in [
        ("window-bg-color", "window-bg"),
        ("window-fg-color", "fg"),
        ("view-bg-color", "view-bg"),
        ("view-fg-color", "fg"),
        ("card-bg-color", "card-bg"),
        ("card-fg-color", "fg"),
        ("popover-bg-color", "popover-bg"),
        ("popover-fg-color", "fg"),
        ("accent-bg-color", "accent-bg"),
        ("accent-fg-color", "accent-fg"),
        ("accent-color", "accent"),
        ("error-color", "error"),
        ("success-color", "success"),
        ("warning-color", "warning"),
    ] {
        css.push_str(&format!("  --{adw_var}: {};\n", color(token, dark)));
    }
    css.push_str("}\n");
    css
}

// ---------------------------------------------------------------------- icônes

/// Icônes symboliques de Déclic (dessins des maquettes), recolorées par GTK selon `color`.
const ICONS: &[(&str, &str)] = &[
    ("declic-repondre-symbolic", include_str!("../data/icons/declic-repondre-symbolic.svg")),
    ("declic-court-symbolic", include_str!("../data/icons/declic-court-symbolic.svg")),
    ("declic-corriger-symbolic", include_str!("../data/icons/declic-corriger-symbolic.svg")),
    ("declic-expliquer-symbolic", include_str!("../data/icons/declic-expliquer-symbolic.svg")),
    ("declic-texte-symbolic", include_str!("../data/icons/declic-texte-symbolic.svg")),
    ("declic-copier-symbolic", include_str!("../data/icons/declic-copier-symbolic.svg")),
    ("declic-fermer-symbolic", include_str!("../data/icons/declic-fermer-symbolic.svg")),
    ("declic-info-symbolic", include_str!("../data/icons/declic-info-symbolic.svg")),
    ("declic-erreur-symbolic", include_str!("../data/icons/declic-erreur-symbolic.svg")),
    ("fr.declic.Declic-symbolic", include_str!("../data/icons/fr.declic.Declic-symbolic.svg")),
];

const MARK_LIGHT: &str = include_str!("../data/icons/declic-mark.svg");
const MARK_DARK: &str = include_str!("../data/icons/declic-mark-dark.svg");

fn runtime_dir() -> PathBuf {
    glib::user_runtime_dir().join("declic")
}

/// Rôle de couleur d'une icône (charte : « une couleur = un rôle »).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Role {
    /// Icônes ordinaires (`fg-dim`).
    Dim,
    /// Action sélectionnée (`accent`).
    Accent,
    /// Réponse courte (`spark`).
    Spark,
    /// Information (`link`).
    Link,
    /// Erreur (`error`).
    Error,
}

fn role_token(role: Role) -> &'static str {
    match role {
        Role::Dim => "fg-dim",
        Role::Accent => "accent",
        Role::Spark => "spark",
        Role::Link => "link",
        Role::Error => "error",
    }
}

/// Les icônes de Déclic sont dessinées en traits : GTK remplirait leurs formes s'il les
/// recolorait comme des icônes symboliques. On les rend donc nous-mêmes, à la couleur du
/// jeton de leur rôle (au double de la taille : nettes en HiDPI).
fn icon_texture(svg: &str, role: Role, dark: bool) -> Option<gdk::Texture> {
    let svg = svg
        .replace("#2e3436", color(role_token(role), dark))
        .replace(r#"width="16" height="16""#, r#"width="32" height="32""#);
    gdk::Texture::from_bytes(&glib::Bytes::from_owned(svg.into_bytes())).ok()
}

struct IconEntry {
    image: glib::WeakRef<gtk::Image>,
    svg: &'static str,
    role: Role,
}

/// Icône en 16 px. Icône de Déclic : rendue à la couleur du rôle ; sinon icône d'Adwaita,
/// recolorée par GTK selon la propriété CSS `color`.
pub fn icon(name: &str, role: Role) -> gtk::Image {
    let img = match ICONS.iter().find(|(n, _)| *n == name) {
        Some((_, svg)) => {
            let img = gtk::Image::new();
            img.set_paintable(icon_texture(svg, role, adw::StyleManager::default().is_dark()).as_ref());
            ICON_REGISTRY.with(|r| r.borrow_mut().push(IconEntry { image: img.downgrade(), svg, role }));
            img
        }
        None => gtk::Image::from_icon_name(name),
    };
    img.set_pixel_size(16);
    img
}

/// Change le rôle (donc la couleur) d'une icône créée par `icon`.
pub fn set_icon_role(img: &gtk::Image, role: Role) {
    ICON_REGISTRY.with(|r| {
        let dark = adw::StyleManager::default().is_dark();
        for e in r.borrow_mut().iter_mut() {
            if e.image.upgrade().as_ref() == Some(img) && e.role != role {
                e.role = role;
                img.set_paintable(icon_texture(e.svg, role, dark).as_ref());
            }
        }
    });
}

thread_local! {
    static ICON_REGISTRY: RefCell<Vec<IconEntry>> = const { RefCell::new(Vec::new()) };
    static MARKS: RefCell<Vec<glib::WeakRef<gtk::Image>>> = const { RefCell::new(Vec::new()) };
    static TOKENS: RefCell<Option<gtk::CssProvider>> = const { RefCell::new(None) };
}

fn mark_texture(size: i32, dark: bool) -> Option<gdk::Texture> {
    // Rendu au double de la taille affichée : net sur les écrans HiDPI.
    let svg = if dark { MARK_DARK } else { MARK_LIGHT }
        .replace(r#"width="64" height="64""#, &format!(r#"width="{0}" height="{0}""#, size * 2));
    gdk::Texture::from_bytes(&glib::Bytes::from_owned(svg.into_bytes())).ok()
}

/// Marque de Déclic (coins de capture + étincelle), aux couleurs du thème courant.
pub fn mark(size: i32) -> gtk::Image {
    let img = gtk::Image::builder().pixel_size(size).valign(gtk::Align::Center).build();
    img.set_paintable(mark_texture(size, adw::StyleManager::default().is_dark()).as_ref());
    MARKS.with(|m| m.borrow_mut().push(img.downgrade()));
    img
}

// ---------------------------------------------------------------------- code

pub const CODE_SCHEME_LIGHT: &str = "declic";
pub const CODE_SCHEME_DARK: &str = "declic-dark";

/// Thème GtkSourceView aux couleurs de la charte : mots-clés violets, chaînes vertes,
/// commentaires atténués, tout le reste en couleur de texte.
fn code_scheme(dark: bool) -> String {
    let (id, parent) = if dark { (CODE_SCHEME_DARK, "Adwaita-dark") } else { (CODE_SCHEME_LIGHT, "Adwaita") };
    let fg = color("fg", dark);
    let mut xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <style-scheme id=\"{id}\" name=\"Déclic\" version=\"1.0\" parent-scheme=\"{parent}\">\n\
         <style name=\"text\" foreground=\"{fg}\" background=\"{bg}\"/>\n\
         <style name=\"current-line\" background=\"{bg}\"/>\n\
         <style name=\"selection\" background=\"{tint}\"/>\n",
        bg = color("code-bg", dark),
        tint = color("accent-tint", dark),
    );
    for (style, token) in [
        ("def:keyword", "code-keyword"),
        ("def:statement", "code-keyword"),
        ("def:preprocessor", "code-keyword"),
        ("def:builtin", "code-keyword"),
        ("def:string", "code-string"),
        ("def:special-char", "code-string"),
        ("def:character", "code-string"),
        ("def:comment", "fg-dim"),
        ("def:shebang", "fg-dim"),
        ("def:doc-comment-element", "fg-dim"),
    ] {
        xml.push_str(&format!("<style name=\"{style}\" foreground=\"{}\" bold=\"false\" italic=\"false\"/>\n", color(token, dark)));
    }
    for style in [
        "def:type", "def:number", "def:decimal", "def:floating-point", "def:base-n-integer", "def:boolean",
        "def:constant", "def:function", "def:identifier", "def:operator", "def:special-constant", "def:emphasis",
        "def:net-address", "def:link-destination", "def:variable",
    ] {
        xml.push_str(&format!("<style name=\"{style}\" foreground=\"{fg}\" bold=\"false\" italic=\"false\"/>\n"));
    }
    xml.push_str("</style-scheme>\n");
    xml
}

pub fn code_scheme_name() -> &'static str {
    if adw::StyleManager::default().is_dark() { CODE_SCHEME_DARK } else { CODE_SCHEME_LIGHT }
}

// ---------------------------------------------------------------------- installation

/// À appeler au démarrage : icônes, thèmes de code, CSS, et suivi du thème clair/sombre.
pub fn install(display: &gdk::Display) {
    let dir = runtime_dir();
    let icons = dir.join("icons").join("hicolor").join("scalable").join("actions");
    let _ = std::fs::create_dir_all(&icons);
    for (name, svg) in ICONS {
        let _ = std::fs::write(icons.join(format!("{name}.svg")), svg);
    }
    gtk::IconTheme::for_display(display).add_search_path(dir.join("icons"));

    let schemes = dir.join("styles");
    let _ = std::fs::create_dir_all(&schemes);
    let _ = std::fs::write(schemes.join("declic.xml"), code_scheme(false));
    let _ = std::fs::write(schemes.join("declic-dark.xml"), code_scheme(true));
    let manager = sourceview5::StyleSchemeManager::default();
    manager.append_search_path(&schemes.to_string_lossy());
    manager.force_rescan();

    let style = gtk::CssProvider::new();
    style.load_from_string(include_str!("style.css"));
    gtk::style_context_add_provider_for_display(display, &style, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);

    apply_tokens(display);
    let display = display.clone();
    adw::StyleManager::default().connect_dark_notify(move |_| apply_tokens(&display));
}

fn apply_tokens(display: &gdk::Display) {
    let dark = adw::StyleManager::default().is_dark();
    let provider = gtk::CssProvider::new();
    provider.load_from_string(&tokens_css(dark));
    // Les jetons passent avant la feuille de style (priorité plus haute que l'application).
    gtk::style_context_add_provider_for_display(display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
    TOKENS.with(|t| {
        if let Some(old) = t.borrow_mut().replace(provider) {
            gtk::style_context_remove_provider_for_display(display, &old);
        }
    });
    ICON_REGISTRY.with(|r| {
        r.borrow_mut().retain(|e| {
            let Some(img) = e.image.upgrade() else { return false };
            img.set_paintable(icon_texture(e.svg, e.role, dark).as_ref());
            true
        })
    });
    MARKS.with(|m| {
        m.borrow_mut().retain(|w| {
            let Some(img) = w.upgrade() else { return false };
            img.set_paintable(mark_texture(img.pixel_size(), dark).as_ref());
            true
        })
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_cover_both_themes() {
        let light = tokens_css(false);
        let dark = tokens_css(true);
        assert!(light.contains("--dc-fg: #333337;") && dark.contains("--dc-fg: #ffffff;"));
        assert!(light.contains("--accent-bg-color: #813d9c;"));
        assert!(dark.contains("--accent-color: #dc8add;"));
    }

    #[test]
    fn code_schemes_are_xml_with_parent() {
        let s = code_scheme(true);
        assert!(s.starts_with("<?xml") && s.contains("parent-scheme=\"Adwaita-dark\""));
        assert!(s.contains("def:keyword\" foreground=\"#dc8add\""));
        assert!(s.trim_end().ends_with("</style-scheme>"));
    }

    #[test]
    fn icons_are_symbolic_svgs() {
        for (name, svg) in ICONS {
            assert!(name.ends_with("-symbolic"), "{name}");
            assert!(svg.contains("viewBox=\"0 0 16 16\""), "{name}");
        }
        assert!(MARK_LIGHT.contains(r#"width="64" height="64""#), "la taille de la marque est remplacée au rendu");
        assert!(MARK_DARK.contains(r#"width="64" height="64""#));
    }
}
