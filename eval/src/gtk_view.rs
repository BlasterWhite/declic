//! Rejoue une réponse enregistrée dans une vraie fenêtre GTK4 avec `gtk4cmark`.
//!
//! Modes :
//! - `reparse`  (défaut) : un seul `MarkdownView`, `set_markdown(texte complet)` à chaque
//!   fragment — le « rendu provisoire » envisagé pour le MVP (gtk4cmark réutilise les widgets
//!   dont le type de bloc n'a pas changé) ;
//! - `rebuild` : un nouveau `MarkdownView` à chaque fragment (pire cas naïf) ;
//! - `mdstream` : `mdstream` découpe le flux, un `MarkdownView` par bloc figé (jamais
//!   retouché) et un seul pour le bloc en cours.
//!
//! Mesure la durée de chaque mise à jour et l'intervalle entre images (saccades), puis
//! peut enregistrer une capture PNG du rendu final.
//!
//! Usage :
//!   cargo run --release --features gtk --bin gtk_view -- 09-long [--mode reparse|rebuild|mdstream]
//!       [--speed 1.0] [--repeat N] [--png out.png] [--quit]
//! `--speed 0` envoie un fragment par itération de la boucle principale (stress).
mod corpus;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4::prelude::*;
use gtk4::glib;
use gtk4cmark::MarkdownView;
use mdstream::{BlockId, MdStream, Options};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    Reparse,
    Rebuild,
    Mdstream,
}

struct Args {
    filter: String,
    mode: Mode,
    speed: f64,
    repeat: usize,
    png: Option<String>,
    quit: bool,
}

fn parse_args() -> Args {
    let mut a = Args {
        filter: "09-long".into(),
        mode: Mode::Reparse,
        speed: 1.0,
        repeat: 1,
        png: None,
        quit: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(x) = it.next() {
        match x.as_str() {
            "--mode" => {
                a.mode = match it.next().as_deref() {
                    Some("rebuild") => Mode::Rebuild,
                    Some("mdstream") => Mode::Mdstream,
                    _ => Mode::Reparse,
                }
            }
            "--speed" => a.speed = it.next().and_then(|s| s.parse().ok()).unwrap_or(1.0),
            "--repeat" => a.repeat = it.next().and_then(|s| s.parse().ok()).unwrap_or(1),
            "--png" => a.png = it.next(),
            "--quit" => a.quit = true,
            other => a.filter = other.into(),
        }
    }
    a
}

/// État du rendu pendant le rejeu.
struct Renderer {
    mode: Mode,
    content: gtk4::Box,
    buffer: String,
    single: Option<MarkdownView>,
    stream: MdStream,
    pending: Option<(BlockId, MarkdownView)>,
    update_times: Vec<Duration>,
}

impl Renderer {
    fn new(mode: Mode, content: gtk4::Box) -> Self {
        Self {
            mode,
            content,
            buffer: String::new(),
            single: None,
            stream: MdStream::new(Options::default()),
            pending: None,
            update_times: Vec::new(),
        }
    }

    fn new_view(&self) -> MarkdownView {
        let v = MarkdownView::default();
        self.content.append(&v);
        v
    }

    fn push(&mut self, fragment: &str) {
        let t = Instant::now();
        match self.mode {
            Mode::Reparse => {
                self.buffer.push_str(fragment);
                if self.single.is_none() {
                    self.single = Some(self.new_view());
                }
                self.single.as_ref().unwrap().set_markdown(self.buffer.as_str());
            }
            Mode::Rebuild => {
                self.buffer.push_str(fragment);
                if let Some(old) = self.single.take() {
                    self.content.remove(&old);
                }
                let v = self.new_view();
                v.set_markdown(self.buffer.as_str());
                self.single = Some(v);
            }
            Mode::Mdstream => {
                let u = self.stream.append(fragment);
                self.apply(u);
            }
        }
        self.update_times.push(t.elapsed());
    }

    fn finish(&mut self) {
        if self.mode == Mode::Mdstream {
            let u = self.stream.finalize();
            self.apply(u);
        }
    }

    fn apply(&mut self, u: mdstream::Update) {
        if u.reset {
            while let Some(c) = self.content.first_child() {
                self.content.remove(&c);
            }
            self.pending = None;
        }
        for blk in u.committed {
            // Le bloc en cours devient figé : on garde son widget, avec le texte définitif.
            match self.pending.take() {
                Some((id, view)) if id == blk.id => view.set_markdown(blk.raw.as_str()),
                other => {
                    self.pending = other;
                    self.new_view().set_markdown(blk.raw.as_str());
                }
            }
        }
        if let Some(p) = u.pending {
            let view = match self.pending.take() {
                Some((id, v)) if id == p.id => v,
                _ => self.new_view(),
            };
            view.set_markdown(p.display_or_raw());
            self.pending = Some((p.id, view));
        }
    }
}

fn summarize(label: &str, v: &[Duration]) {
    if v.is_empty() {
        return;
    }
    let mut v = v.to_vec();
    v.sort();
    let ms = |d: Duration| d.as_secs_f64() * 1e3;
    let total: Duration = v.iter().sum();
    println!(
        "{label:<22} n={:<5} moy {:>6.2} ms  p50 {:>6.2}  p99 {:>6.2}  max {:>6.2}",
        v.len(),
        ms(total) / v.len() as f64,
        ms(v[v.len() / 2]),
        ms(v[((v.len() - 1) as f64 * 0.99) as usize]),
        ms(*v.last().unwrap())
    );
}

fn save_png(window: &gtk4::ApplicationWindow, widget: &gtk4::Box, path: &str) {
    let (w, h) = (widget.width() as f64, widget.height() as f64);
    let paintable = gtk4::WidgetPaintable::new(Some(widget));
    let snapshot = gtk4::Snapshot::new();
    paintable.snapshot(&snapshot, w, h);
    let Some(node) = snapshot.to_node() else {
        eprintln!("capture vide");
        return;
    };
    let renderer = window.renderer().expect("pas de renderer GSK");
    let texture = renderer.render_texture(&node, None);
    texture.save_to_png(path).expect("écriture PNG");
    println!("capture : {path} ({w}×{h})");
}

fn main() -> glib::ExitCode {
    let args = Rc::new(parse_args());
    let app = gtk4::Application::builder()
        .application_id("fr.declic.EvalMarkdown")
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();

    let a = args.clone();
    app.connect_activate(move |app| {
        let args = a.clone();
        let samples = corpus::load(Some(&args.filter));
        let sample = samples.first().expect("aucun échantillon ne correspond");
        let sample = if args.repeat > 1 { corpus::stretched(sample, args.repeat) } else {
            corpus::Sample { name: sample.name.clone(), fragments: sample.fragments.clone() }
        };
        println!(
            "{} : {} fragments, mode {:?}, vitesse {}",
            sample.name,
            sample.fragments.len(),
            args.mode,
            args.speed
        );

        let content = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(12)
            .margin_top(16)
            .margin_bottom(16)
            .margin_start(16)
            .margin_end(16)
            .build();
        let scroller = gtk4::ScrolledWindow::builder()
            .child(&content)
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .build();
        let window = gtk4::ApplicationWindow::builder()
            .application(app)
            .title(format!("Déclic — éval {:?} — {}", args.mode, sample.name))
            .default_width(720)
            .default_height(900)
            .child(&scroller)
            .build();
        window.present();

        // Intervalles entre images : une valeur > 16,7 ms (60 Hz) = image ratée.
        let frames: Rc<RefCell<Vec<Duration>>> = Rc::default();
        let last_frame: Rc<RefCell<Option<i64>>> = Rc::default();
        let streaming = Rc::new(RefCell::new(true));
        {
            let (frames, last_frame, streaming) = (frames.clone(), last_frame.clone(), streaming.clone());
            window.add_tick_callback(move |_, clock| {
                let now = clock.frame_time();
                if *streaming.borrow()
                    && let Some(prev) = last_frame.borrow().as_ref()
                {
                    frames.borrow_mut().push(Duration::from_micros((now - prev) as u64));
                }
                *last_frame.borrow_mut() = Some(now);
                glib::ControlFlow::Continue
            });
        }

        let renderer = Rc::new(RefCell::new(Renderer::new(args.mode, content.clone())));
        let fragments = Rc::new(sample.fragments);
        let index = Rc::new(RefCell::new(0usize));
        let start = Instant::now();

        let tick = {
            let (renderer, fragments, index) = (renderer.clone(), fragments.clone(), index.clone());
            let (window, content, args, frames, streaming) =
                (window.clone(), content.clone(), args.clone(), frames.clone(), streaming.clone());
            move || -> glib::ControlFlow {
                let elapsed = start.elapsed().as_secs_f64();
                let mut i = index.borrow_mut();
                // Envoie tous les fragments dont l'heure d'arrivée est passée.
                while *i < fragments.len()
                    && (args.speed == 0.0 || fragments[*i].t / args.speed <= elapsed)
                {
                    renderer.borrow_mut().push(&fragments[*i].text);
                    *i += 1;
                    if args.speed == 0.0 {
                        break;
                    }
                }
                if *i < fragments.len() {
                    return glib::ControlFlow::Continue;
                }
                renderer.borrow_mut().finish();
                *streaming.borrow_mut() = false;
                let r = renderer.borrow();
                summarize("mise à jour (ms)", &r.update_times);
                summarize("intervalle image (ms)", &frames.borrow());
                let missed = frames.borrow().iter().filter(|d| d.as_secs_f64() > 0.0175).count();
                println!(
                    "images ratées (>17,5 ms) : {missed} / {} ; widgets de premier niveau : {}",
                    frames.borrow().len(),
                    count_children(&content)
                );
                let (window, content, args) = (window.clone(), content.clone(), args.clone());
                // Laisse la mise en page se terminer avant la capture.
                glib::timeout_add_local_once(Duration::from_millis(400), move || {
                    if let Some(path) = &args.png {
                        save_png(&window, &content, path);
                    }
                    if args.quit {
                        window.close();
                    }
                });
                glib::ControlFlow::Break
            }
        };
        if args.speed == 0.0 {
            glib::idle_add_local(tick);
        } else {
            glib::timeout_add_local(Duration::from_millis(5), tick);
        }
    });
    app.run_with_args::<&str>(&[])
}

fn count_children(w: &impl IsA<gtk4::Widget>) -> usize {
    let mut n = 0;
    let mut c = w.first_child();
    while let Some(x) = c {
        n += 1;
        c = x.next_sibling();
    }
    n
}
