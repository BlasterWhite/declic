//! Bloc de code rendu par Déclic (et non par gtk4cmark) : hauteur complète, thème
//! clair/sombre du système, bouton Copier avec son raccourci Alt+N (F13).
use gtk4 as gtk;
use libadwaita as adw;
use sourceview5::prelude::*;

#[derive(Clone)]
pub struct CodeBlock {
    pub root: gtk::Box,
    view: sourceview5::View,
    lang_label: gtk::Label,
    shortcut_label: gtk::Label,
    lang: std::rc::Rc<std::cell::RefCell<Option<String>>>,
}

/// Sépare la ligne d'ouverture (```` ```lang ````) du code ; la clôture est facultative
/// (bloc encore en cours d'écriture).
pub fn parse_fence(raw: &str) -> (Option<String>, String) {
    let raw = raw.trim_start_matches('\n');
    let (first, rest) = raw.split_once('\n').unwrap_or((raw, ""));
    let indent = first.len() - first.trim_start().len();
    let first = first.trim_start();
    let fence_char = first.chars().next().unwrap_or('`');
    let fence_len = first.chars().take_while(|&c| c == fence_char).count();
    let info = first[fence_len..].trim();
    let lang = info.split_whitespace().next().filter(|s| !s.is_empty()).map(str::to_lowercase);

    let mut lines: Vec<&str> = rest.split('\n').collect();
    // Retire la clôture (même caractère, au moins aussi longue) et ce qui suit.
    if let Some(pos) = lines.iter().position(|l| {
        let t = l.trim();
        t.len() >= fence_len && t.chars().all(|c| c == fence_char)
    }) {
        lines.truncate(pos);
    }
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }
    let code = lines
        .iter()
        .map(|l| {
            // Retire l'indentation de la ligne d'ouverture (blocs dans une liste).
            let strip = l.len() - l.trim_start_matches(' ').len();
            &l[strip.min(indent)..]
        })
        .collect::<Vec<_>>()
        .join("\n");
    (lang, code)
}

fn language_id(lang: &str) -> &str {
    match lang {
        "py" | "python3" => "python",
        "sh" | "bash" | "zsh" | "shell" | "console" | "shell-session" => "sh",
        "rs" => "rust",
        "js" | "javascript" | "node" => "js",
        "ts" => "typescript",
        "c++" | "cxx" => "cpp",
        "yml" => "yaml",
        "md" => "markdown",
        "ps1" | "powershell" => "powershell",
        "dockerfile" => "dockerfile",
        other => other,
    }
}

fn apply_scheme(buffer: &sourceview5::Buffer) {
    // Thème « declic » / « declic-dark » généré depuis les jetons (theme.rs).
    let scheme = sourceview5::StyleSchemeManager::default().scheme(crate::theme::code_scheme_name());
    buffer.set_style_scheme(scheme.as_ref());
}

impl CodeBlock {
    pub fn new(index: usize) -> Self {
        let buffer = sourceview5::Buffer::new(None);
        buffer.set_highlight_syntax(true);
        apply_scheme(&buffer);
        {
            let buffer = buffer.downgrade();
            adw::StyleManager::default().connect_dark_notify(move |_| {
                if let Some(b) = buffer.upgrade() {
                    apply_scheme(&b);
                }
            });
        }
        let view = sourceview5::View::builder()
            .buffer(&buffer)
            .editable(false)
            .cursor_visible(false)
            .monospace(true)
            .wrap_mode(gtk::WrapMode::None)
            .top_margin(8)
            .bottom_margin(8)
            .left_margin(12)
            .right_margin(12)
            .build();
        view.add_css_class("code-view");
        // Défilement horizontal seulement : le bloc s'affiche toujours en entier.
        let scroller = gtk::ScrolledWindow::builder()
            .child(&view)
            .hscrollbar_policy(gtk::PolicyType::Automatic)
            .vscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .build();

        let lang_label = gtk::Label::builder().xalign(0.0).hexpand(true).css_classes(["code-lang"]).build();
        let shortcut_label = gtk::Label::new(None);
        shortcut_label.add_css_class("keycap");
        let copy_content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        copy_content.append(&crate::theme::icon("declic-copier-symbolic", crate::theme::Role::Dim));
        copy_content.append(&gtk::Label::new(Some("Copier")));
        copy_content.append(&shortcut_label);
        let copy = gtk::Button::builder()
            .child(&copy_content)
            .css_classes(["flat", "code-copy"])
            .focus_on_click(false)
            .can_focus(false)
            .build();
        let header = gtk::Box::builder().css_classes(["code-header"]).build();
        header.append(&lang_label);
        header.append(&copy);

        let root = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .css_classes(["code-block"])
            .overflow(gtk::Overflow::Hidden)
            .build();
        root.append(&header);
        root.append(&scroller);

        let block = Self {
            root,
            view,
            lang_label,
            shortcut_label,
            lang: Default::default(),
        };
        block.set_index(index);
        let b = block.clone();
        copy.connect_clicked(move |btn| {
            btn.clipboard().set_text(&b.code());
            crate::window::notify_copied(btn, "Copié");
        });
        block
    }

    pub fn set_index(&self, index: usize) {
        let active = index < 9;
        self.shortcut_label.set_label(&if active { format!("Alt+{}", index + 1) } else { String::new() });
        self.shortcut_label.set_visible(active);
    }

    pub fn set_raw(&self, raw: &str) {
        let (lang, code) = parse_fence(raw);
        if *self.lang.borrow() != lang {
            self.lang_label.set_label(lang.as_deref().unwrap_or("code"));
            let buffer = self.buffer();
            let language = lang
                .as_deref()
                .and_then(|l| sourceview5::LanguageManager::default().language(language_id(l)));
            buffer.set_language(language.as_ref());
            *self.lang.borrow_mut() = lang;
        }
        if self.code() != code {
            self.buffer().set_text(&code);
        }
    }

    fn buffer(&self) -> sourceview5::Buffer {
        self.view.buffer().downcast().expect("buffer GtkSourceView")
    }

    pub fn code(&self) -> String {
        let b = self.view.buffer();
        b.text(&b.start_iter(), &b.end_iter(), true).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::parse_fence;

    #[test]
    fn closed_fence() {
        let (lang, code) = parse_fence("```python\nimport json\nprint(1)\n```\n");
        assert_eq!(lang.as_deref(), Some("python"));
        assert_eq!(code, "import json\nprint(1)");
    }

    #[test]
    fn open_fence_while_streaming() {
        assert_eq!(parse_fence("```bash\ncd /home"), (Some("bash".into()), "cd /home".into()));
        assert_eq!(parse_fence("```"), (None, String::new()));
        assert_eq!(parse_fence("```rust"), (Some("rust".into()), String::new()));
    }

    #[test]
    fn tildes_info_and_inner_backticks() {
        let (lang, code) = parse_fence("~~~~ SQL title=x\nSELECT '```';\n~~~~");
        assert_eq!(lang.as_deref(), Some("sql"));
        assert_eq!(code, "SELECT '```';");
    }

    #[test]
    fn indented_fence() {
        let (_, code) = parse_fence("   ```sh\n   ls -l\n     two\n   ```");
        assert_eq!(code, "ls -l\n  two");
    }
}
