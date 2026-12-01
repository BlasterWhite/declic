//! Rejoue les réponses enregistrées fragment par fragment et compare trois stratégies
//! d'analyse Markdown pendant le streaming (sans GTK) :
//!
//! - `reparse-mdast` : tout le texte reçu est ré-analysé à chaque fragment avec la crate
//!   `markdown` (ce que fait `gtk4cmark::MarkdownView::set_markdown`) ;
//! - `reparse-pulldown` : idem avec `pulldown-cmark` ;
//! - `mdstream+mdast` : `mdstream` découpe le flux ; seuls les blocs nouvellement figés
//!   (une fois) et le bloc en cours sont analysés.
//!
//! Vérifie aussi que le découpage de `mdstream` donne la même structure que l'analyse
//! du document entier.
//!
//! Usage : cargo run --release --bin replay [-- filtre] [--verbose]
mod corpus;

use std::time::{Duration, Instant};

use markdown::{ParseOptions, mdast::Node};
use mdstream::{MdStream, Options};

fn mdast(s: &str) -> Node {
    markdown::to_mdast(s, &math_gfm()).expect("markdown gfm ne doit pas échouer")
}

fn math_gfm() -> ParseOptions {
    let mut o = ParseOptions::gfm();
    o.constructs.math_flow = true;
    o.constructs.math_text = true;
    o
}

fn pulldown_count(s: &str) -> usize {
    use pulldown_cmark::{Options as O, Parser};
    let opts = O::ENABLE_TABLES | O::ENABLE_STRIKETHROUGH | O::ENABLE_TASKLISTS | O::ENABLE_MATH;
    Parser::new_ext(s, opts).count()
}

#[derive(Default)]
struct Stats(Vec<Duration>);

impl Stats {
    fn push(&mut self, d: Duration) {
        self.0.push(d);
    }
    fn summary(&self) -> String {
        let mut v = self.0.clone();
        v.sort();
        let total: Duration = v.iter().sum();
        let p = |q: f64| v[((v.len() as f64 - 1.0) * q).round() as usize].as_secs_f64() * 1e6;
        format!(
            "moy {:>7.1} µs  p99 {:>7.1} µs  max {:>7.1} µs  total {:>7.2} ms",
            total.as_secs_f64() * 1e6 / v.len() as f64,
            p(0.99),
            p(1.0),
            total.as_secs_f64() * 1e3
        )
    }
}

fn top_level_kinds(node: &Node) -> Vec<String> {
    node.children()
        .map(|c| {
            c.iter()
                .filter(|n| !matches!(n, Node::Definition(_)))
                .map(|n| match n {
                    Node::List(l) => format!("List(ordered={},start={:?})", l.ordered, l.start),
                    Node::Heading(h) => format!("Heading({})", h.depth),
                    other => format!("{other:?}").split('(').next().unwrap().to_owned(),
                })
                .collect()
        })
        .unwrap_or_default()
}

struct MdstreamCheck {
    blocks: usize,
    kinds: Vec<String>,
    raw_matches_input: bool,
    structure_matches: bool,
    full_structure: Vec<String>,
    split_structure: Vec<String>,
    pending_display_changed: usize,
    updates: usize,
    resets: usize,
}

fn run_sample(s: &corpus::Sample, verbose: bool) -> MdstreamCheck {
    let full = s.full_text();

    // A. ré-analyse complète, crate `markdown` (gtk4cmark)
    let mut a = Stats::default();
    let mut buf = String::new();
    for f in &s.fragments {
        buf.push_str(&f.text);
        let t = Instant::now();
        std::hint::black_box(mdast(&buf));
        a.push(t.elapsed());
    }

    // B. ré-analyse complète, pulldown-cmark
    let mut b = Stats::default();
    buf.clear();
    for f in &s.fragments {
        buf.push_str(&f.text);
        let t = Instant::now();
        std::hint::black_box(pulldown_count(&buf));
        b.push(t.elapsed());
    }

    // C. mdstream + analyse des seuls blocs modifiés
    let mut c = Stats::default();
    let mut stream = MdStream::new(Options::default());
    let mut committed: Vec<mdstream::Block> = Vec::new();
    let mut pending_display_changed = 0;
    let mut updates = 0;
    let mut resets = 0;
    for f in &s.fragments {
        let t = Instant::now();
        let u = stream.append(&f.text);
        for blk in &u.committed {
            std::hint::black_box(mdast(&blk.raw));
        }
        if let Some(p) = &u.pending {
            std::hint::black_box(mdast(p.display_or_raw()));
        }
        c.push(t.elapsed());
        updates += 1;
        if u.reset {
            resets += 1;
            committed.clear();
        }
        if let Some(p) = &u.pending
            && p.display.as_deref().is_some_and(|d| d != p.raw)
        {
            pending_display_changed += 1;
        }
        committed.extend(u.committed);
    }
    let u = stream.finalize();
    if u.reset {
        committed.clear();
    }
    committed.extend(u.committed);
    if let Some(p) = u.pending {
        committed.push(p);
    }

    println!("── {} : {} fragments, {} octets", s.name, s.fragments.len(), full.len());
    println!("   reparse-mdast     {}", a.summary());
    println!("   reparse-pulldown  {}", b.summary());
    println!("   mdstream+mdast    {}", c.summary());

    let joined: String = committed.iter().map(|b| b.raw.as_str()).collect();
    if joined != full {
        let pos = joined.chars().zip(full.chars()).take_while(|(x, y)| x == y).count();
        let ctx = |t: &str| t.chars().skip(pos.saturating_sub(20)).take(50).collect::<String>();
        println!("   ≠ texte à {pos} (blocs {} / entrée {} car.) : blocs {:?} / entrée {:?}",
                 joined.chars().count(), full.chars().count(), ctx(&joined), ctx(&full));
    }
    let full_structure = top_level_kinds(&mdast(&full));
    let split_structure: Vec<String> =
        committed.iter().flat_map(|b| top_level_kinds(&mdast(&b.raw))).collect();
    if verbose {
        for blk in &committed {
            let first = blk.raw.lines().next().unwrap_or("");
            println!("     {:?} {:<10?} {:?}", blk.id, blk.kind, first.chars().take(60).collect::<String>());
        }
    }
    MdstreamCheck {
        blocks: committed.len(),
        kinds: committed.iter().map(|b| format!("{:?}", b.kind)).collect(),
        raw_matches_input: joined == full,
        structure_matches: full_structure == split_structure,
        full_structure,
        split_structure,
        pending_display_changed,
        updates,
        resets,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let verbose = args.iter().any(|a| a == "--verbose");
    let filter = args.iter().find(|a| !a.starts_with("--")).map(String::as_str);
    let samples = corpus::load(filter);
    assert!(!samples.is_empty(), "aucun échantillon");

    // Rythme d'arrivée réel des fragments : c'est le budget de rendu disponible.
    let mut gaps: Vec<f64> = samples
        .iter()
        .flat_map(|s| s.fragments.windows(2).map(|w| (w[1].t - w[0].t) * 1e3))
        .collect();
    gaps.sort_by(f64::total_cmp);
    let sizes: Vec<usize> = samples.iter().flat_map(|s| s.fragments.iter().map(|f| f.text.len())).collect();
    println!(
        "Fragments : {} au total, taille moyenne {:.0} octets ; intervalle médian {:.1} ms, p10 {:.1} ms\n",
        sizes.len(),
        sizes.iter().sum::<usize>() as f64 / sizes.len() as f64,
        gaps[gaps.len() / 2],
        gaps[gaps.len() / 10]
    );

    let mut problems = Vec::new();
    for s in &samples {
        let chk = run_sample(s, verbose);
        println!(
            "   mdstream : {} blocs [{}], {} mises à jour, {} reset, bloc en cours réparé {}×, texte identique : {}, structure identique : {}",
            chk.blocks,
            chk.kinds.join(" "),
            chk.updates,
            chk.resets,
            chk.pending_display_changed,
            chk.raw_matches_input,
            chk.structure_matches
        );
        if !chk.structure_matches {
            println!("     document entier : {:?}", chk.full_structure);
            println!("     bloc par bloc   : {:?}", chk.split_structure);
            problems.push(s.name.clone());
        }
    }

    // Pire cas : la réponse la plus longue répétée pour simuler une très longue réponse.
    if filter.is_none() {
        let longest = samples.iter().max_by_key(|s| s.full_text().len()).unwrap();
        for n in [4, 16] {
            println!();
            run_sample(&corpus::stretched(longest, n), false);
        }
    }

    println!();
    if problems.is_empty() {
        println!("Découpage mdstream : structure identique au document entier pour tous les échantillons.");
    } else {
        println!("Découpage mdstream : structure différente pour {problems:?}");
    }
}
