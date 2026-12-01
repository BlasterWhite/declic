//! Chargement du corpus : réponses réelles de Claude enregistrées par `poc.py --record`.
use std::path::{Path, PathBuf};

#[derive(serde::Deserialize, Clone)]
pub struct Fragment {
    /// Secondes depuis le premier fragment.
    pub t: f64,
    pub text: String,
}

pub struct Sample {
    pub name: String,
    pub fragments: Vec<Fragment>,
}

impl Sample {
    pub fn full_text(&self) -> String {
        self.fragments.iter().map(|f| f.text.as_str()).collect()
    }
}

pub fn corpus_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus")
}

pub fn load(filter: Option<&str>) -> Vec<Sample> {
    let mut paths: Vec<_> = std::fs::read_dir(corpus_dir())
        .expect("dossier corpus/ introuvable")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .filter(|p| filter.is_none_or(|f| p.to_string_lossy().contains(f)))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|p| Sample {
            name: p.file_stem().unwrap().to_string_lossy().into_owned(),
            fragments: std::fs::read_to_string(&p)
                .unwrap()
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| serde_json::from_str(l).expect("ligne jsonl invalide"))
                .collect(),
        })
        .collect()
}

/// Version allongée d'un échantillon (texte répété), pour le pire cas des longues réponses.
pub fn stretched(s: &Sample, times: usize) -> Sample {
    // Chaque répétition commence après la fin de la précédente (rythme réel conservé).
    let duration = s.fragments.last().map_or(0.0, |f| f.t) + 0.04;
    let mut fragments = Vec::new();
    for i in 0..times {
        let offset = i as f64 * duration;
        if i > 0 {
            fragments.push(Fragment { t: offset, text: "\n\n".into() });
        }
        for f in &s.fragments {
            fragments.push(Fragment { t: f.t + offset, text: f.text.clone() });
        }
    }
    Sample { name: format!("{}×{times}", s.name), fragments }
}
