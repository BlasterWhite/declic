//! Affichage de la réponse en streaming (F11–F13).
//!
//! `mdstream` découpe le flux en blocs figés + un bloc en cours (et ferme provisoirement la
//! syntaxe inachevée de ce dernier). Chaque bloc a son widget : un `gtk4cmark::MarkdownView`,
//! ou un `CodeBlock` de Déclic pour le code. Seul le bloc en cours est mis à jour, d'où un
//! coût constant quelle que soit la longueur (voir eval/RESULTATS.md).
//!
//! Interface volontairement petite (`append`, `finish`) pour pouvoir remplacer
//! gtk4cmark par la future crate `declic-markdown`.
mod code_block;

use std::cell::RefCell;
use std::rc::Rc;

use gtk4 as gtk;
use gtk4::prelude::*;
use gtk4cmark::MarkdownView;
use mdstream::{BlockId, BlockKind, MdStream, Options};

use code_block::CodeBlock;

#[derive(Clone)]
enum BlockWidget {
    Markdown(MarkdownView),
    Code(CodeBlock),
}

impl BlockWidget {
    fn widget(&self) -> gtk::Widget {
        match self {
            Self::Markdown(v) => v.clone().upcast(),
            Self::Code(c) => c.root.clone().upcast(),
        }
    }
    fn is_code(&self) -> bool {
        matches!(self, Self::Code(_))
    }
    fn set_raw(&self, raw: &str) {
        match self {
            Self::Markdown(v) => v.set_markdown(raw),
            Self::Code(c) => c.set_raw(raw),
        }
    }
}

struct Inner {
    /// Conteneur : pastille (réponse courte), blocs, curseur de streaming.
    root: gtk::Box,
    /// Les blocs de la réponse, dans l'ordre.
    body: gtk::Box,
    /// Curseur rose (jeton `spark`) affiché pendant le streaming.
    caret: gtk::Box,
    short: bool,
    stream: MdStream,
    /// Widgets dans l'ordre d'affichage, avec l'id mdstream du bloc.
    blocks: Vec<(BlockId, BlockWidget)>,
    text: String,
    shortcuts_active: bool,
}

impl Inner {
    fn remove_all(&mut self) {
        for (_, b) in std::mem::take(&mut self.blocks) {
            self.body.remove(&b.widget());
        }
    }
}

#[derive(Clone)]
pub struct ResponseView(Rc<RefCell<Inner>>);

impl ResponseView {
    /// `short` : réponse très courte (F23), affichée en grand sous la pastille « Réponse courte ».
    pub fn new(short: bool) -> Self {
        let root = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).build();
        root.add_css_class("answer");
        if short {
            root.add_css_class("short-answer");
            let pill = gtk::Box::builder().spacing(4).halign(gtk::Align::Start).build();
            pill.add_css_class("pill");
            let spark = crate::theme::icon("declic-court-symbolic", crate::theme::Role::Spark);
            pill.append(&spark);
            pill.append(&gtk::Label::new(Some("Réponse courte")));
            root.append(&pill);
        }
        let body = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).build();
        root.append(&body);
        let caret = gtk::Box::builder().halign(gtk::Align::Start).width_request(8).height_request(18).build();
        caret.add_css_class("caret");
        root.append(&caret);
        Self(Rc::new(RefCell::new(Inner {
            root,
            body,
            caret,
            short,
            stream: MdStream::new(Options::default()),
            blocks: Vec::new(),
            text: String::new(),
            shortcuts_active: true,
        })))
    }

    pub fn widget(&self) -> gtk::Box {
        self.0.borrow().root.clone()
    }

    pub fn append(&self, fragment: &str) {
        let update = {
            let mut inner = self.0.borrow_mut();
            inner.text.push_str(fragment);
            inner.stream.append(fragment)
        };
        self.apply(update);
    }

    pub fn finish(&self) {
        let update = self.0.borrow_mut().stream.finalize();
        self.apply(update);
        self.0.borrow().caret.set_visible(false);
    }

    pub fn is_empty(&self) -> bool {
        self.0.borrow().text.is_empty()
    }

    /// Markdown complet de la réponse (Ctrl+C).
    pub fn text(&self) -> String {
        self.0.borrow().text.clone()
    }

    /// Code du bloc n (0 = premier), pour Alt+1, Alt+2…
    pub fn code_block(&self, n: usize) -> Option<String> {
        self.0
            .borrow()
            .blocks
            .iter()
            .filter_map(|(_, b)| match b {
                BlockWidget::Code(c) => Some(c),
                _ => None,
            })
            .nth(n)
            .map(CodeBlock::code)
    }

    fn apply(&self, update: mdstream::Update) {
        if update.reset {
            self.0.borrow_mut().remove_all();
        }
        for block in &update.committed {
            self.upsert(block.id, block.kind, &block.raw);
        }
        if let Some(p) = &update.pending {
            self.upsert(p.id, p.kind, p.display_or_raw());
        }
    }

    /// Met à jour le widget du bloc `id` (en le recréant si son type a changé) ou l'ajoute à la fin.
    fn upsert(&self, id: BlockId, kind: BlockKind, raw: &str) {
        let want_code = kind == BlockKind::CodeFence;
        let mut inner = self.0.borrow_mut();
        let pos = inner.blocks.iter().position(|(bid, _)| *bid == id);
        let existing = pos.map(|i| inner.blocks[i].1.clone());
        let widget = match existing {
            Some(w) if w.is_code() == want_code => w,
            other => {
                let code_index = inner.blocks[..pos.unwrap_or(inner.blocks.len())]
                    .iter()
                    .filter(|(_, b)| b.is_code())
                    .count();
                let new = if want_code {
                    BlockWidget::Code(CodeBlock::new(code_index))
                } else {
                    BlockWidget::Markdown(MarkdownView::default())
                };
                match (other, pos) {
                    (Some(old), Some(i)) => {
                        // Remplacement sur place : l'ordre d'affichage est conservé.
                        inner.body.insert_child_after(&new.widget(), Some(&old.widget()));
                        inner.body.remove(&old.widget());
                        inner.blocks[i].1 = new.clone();
                    }
                    _ => {
                        // Le premier bloc est la ligne de synthèse (F14, style `summary`).
                        if inner.blocks.is_empty() && !want_code && !inner.short {
                            new.widget().add_css_class("summary");
                        }
                        inner.body.append(&new.widget());
                        inner.blocks.push((id, new.clone()));
                    }
                }
                new
            }
        };
        drop(inner);
        widget.set_raw(raw);
        self.renumber_code_blocks();
    }

    /// Affiche ou masque les raccourcis Alt+N : seuls ceux de la dernière réponse sont actifs.
    pub fn set_shortcuts_active(&self, active: bool) {
        self.0.borrow_mut().shortcuts_active = active;
        self.renumber_code_blocks();
    }

    fn renumber_code_blocks(&self) {
        let inner = self.0.borrow();
        let active = inner.shortcuts_active;
        for (i, c) in inner
            .blocks
            .iter()
            .filter_map(|(_, b)| if let BlockWidget::Code(c) = b { Some(c) } else { None })
            .enumerate()
        {
            c.set_index(if active { i } else { usize::MAX });
        }
    }
}
