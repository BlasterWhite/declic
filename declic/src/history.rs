//! Historique local des conversations (F17) : `~/.local/share/declic/historique.sqlite3`.
//!
//! Chaque conversation garde son titre (ce qui a été demandé), une miniature de la capture,
//! les tours (question, réponse en Markdown) et le jeton de reprise du fournisseur (identifiant
//! de session de Claude Code, ou messages de l'API) pour la reprendre là où elle s'était
//! arrêtée. Rien ne quitte l'ordinateur ; tout s'efface en un clic (Réglages).
use std::path::PathBuf;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

/// Nombre de conversations gardées (cahier des charges).
pub const KEEP: usize = 50;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Turn {
    /// Ce que l'utilisateur a demandé (affiché tel quel).
    pub asked: String,
    /// Réponse de Claude, en Markdown.
    pub answer: String,
    #[serde(default)]
    pub short: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Record {
    pub id: Option<i64>,
    pub title: String,
    pub model: String,
    /// Mode d'accès qui a produit la conversation (« cli » ou « api ») : le jeton de reprise en dépend.
    pub access: String,
    pub resume: Option<String>,
    pub thumbnail: Option<Vec<u8>>,
    pub turns: Vec<Turn>,
}

#[derive(Debug, Clone)]
pub struct Summary {
    pub id: i64,
    pub title: String,
    pub updated_at: i64,
    pub thumbnail: Option<Vec<u8>>,
    pub turns: usize,
}

pub struct History {
    db: Connection,
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

pub fn default_path() -> PathBuf {
    gtk4::glib::user_data_dir().join("declic").join("historique.sqlite3")
}

impl History {
    pub fn open(path: &std::path::Path) -> rusqlite::Result<Self> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        Self::with_connection(Connection::open(path)?)
    }

    #[cfg(test)]
    pub fn in_memory() -> rusqlite::Result<Self> {
        Self::with_connection(Connection::open_in_memory()?)
    }

    fn with_connection(db: Connection) -> rusqlite::Result<Self> {
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS conversations (
                id INTEGER PRIMARY KEY,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL,
                title TEXT NOT NULL,
                model TEXT NOT NULL,
                access TEXT NOT NULL,
                resume TEXT,
                thumbnail BLOB,
                turns TEXT NOT NULL
            );",
        )?;
        Ok(Self { db })
    }

    /// Enregistre (ou met à jour) une conversation ; renvoie son identifiant et les jetons
    /// de reprise des conversations trop anciennes, supprimées pour n'en garder que `KEEP`.
    pub fn save(&self, rec: &Record) -> rusqlite::Result<(i64, Vec<(String, String)>)> {
        let turns = serde_json::to_string(&rec.turns).unwrap_or_else(|_| "[]".into());
        let id = match rec.id {
            Some(id) => {
                self.db.execute(
                    "UPDATE conversations SET updated_at=?1, title=?2, model=?3, access=?4, resume=?5, thumbnail=?6, turns=?7 WHERE id=?8",
                    params![now(), rec.title, rec.model, rec.access, rec.resume, rec.thumbnail, turns, id],
                )?;
                id
            }
            None => {
                self.db.execute(
                    "INSERT INTO conversations (created_at, updated_at, title, model, access, resume, thumbnail, turns)
                     VALUES (?1, ?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![now(), rec.title, rec.model, rec.access, rec.resume, rec.thumbnail, turns],
                )?;
                self.db.last_insert_rowid()
            }
        };
        Ok((id, self.prune(KEEP)?))
    }

    /// Supprime tout sauf les `keep` plus récentes ; renvoie (mode, jeton) de celles supprimées.
    fn prune(&self, keep: usize) -> rusqlite::Result<Vec<(String, String)>> {
        let mut stmt = self.db.prepare(
            "SELECT id, access, resume FROM conversations ORDER BY updated_at DESC, id DESC LIMIT -1 OFFSET ?1",
        )?;
        let old: Vec<(i64, String, Option<String>)> =
            stmt.query_map([keep as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
        for (id, _, _) in &old {
            self.db.execute("DELETE FROM conversations WHERE id=?1", [id])?;
        }
        Ok(old.into_iter().filter_map(|(_, a, r)| r.map(|r| (a, r))).collect())
    }

    pub fn list(&self) -> rusqlite::Result<Vec<Summary>> {
        let mut stmt = self.db.prepare(
            "SELECT id, title, updated_at, thumbnail, turns FROM conversations ORDER BY updated_at DESC, id DESC LIMIT ?1",
        )?;
        stmt.query_map([KEEP as i64], |r| {
            let turns: String = r.get(4)?;
            Ok(Summary {
                id: r.get(0)?,
                title: r.get(1)?,
                updated_at: r.get(2)?,
                thumbnail: r.get(3)?,
                turns: serde_json::from_str::<Vec<Turn>>(&turns).map_or(0, |t| t.len()),
            })
        })?
        .collect()
    }

    pub fn get(&self, id: i64) -> rusqlite::Result<Option<Record>> {
        self.db
            .query_row(
                "SELECT id, title, model, access, resume, thumbnail, turns FROM conversations WHERE id=?1",
                [id],
                |r| {
                    let turns: String = r.get(6)?;
                    Ok(Record {
                        id: Some(r.get(0)?),
                        title: r.get(1)?,
                        model: r.get(2)?,
                        access: r.get(3)?,
                        resume: r.get(4)?,
                        thumbnail: r.get(5)?,
                        turns: serde_json::from_str(&turns).unwrap_or_default(),
                    })
                },
            )
            .optional()
    }

    /// Supprime une conversation ; renvoie son (mode, jeton) de reprise s'il y en avait un.
    pub fn delete(&self, id: i64) -> rusqlite::Result<Option<(String, String)>> {
        let resume: Option<(String, Option<String>)> = self
            .db
            .query_row("SELECT access, resume FROM conversations WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        self.db.execute("DELETE FROM conversations WHERE id=?1", [id])?;
        Ok(resume.and_then(|(a, r)| r.map(|r| (a, r))))
    }

    /// Efface tout ; renvoie les (mode, jeton) de reprise pour nettoyer les sessions.
    pub fn clear(&self) -> rusqlite::Result<Vec<(String, String)>> {
        let removed = self.prune(0)?;
        self.db.execute_batch("VACUUM;")?;
        Ok(removed)
    }
}

/// Date lisible pour la liste : « aujourd'hui 15:42 », « hier 09:10 », « 3 déc. ».
pub fn format_date(timestamp: i64, now_ts: i64) -> String {
    use gtk4::glib::DateTime;
    let (Ok(t), Ok(n)) = (DateTime::from_unix_local(timestamp), DateTime::from_unix_local(now_ts)) else {
        return String::new();
    };
    let day = |d: &DateTime| (d.year(), d.day_of_year());
    let hm = t.format("%H:%M").map(|s| s.to_string()).unwrap_or_default();
    if day(&t) == day(&n) {
        format!("aujourd'hui {hm}")
    } else if n.add_days(-1).is_ok_and(|y| day(&y) == day(&t)) {
        format!("hier {hm}")
    } else {
        const MONTHS: [&str; 12] =
            ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
        let mut s = format!("{} {}", t.day_of_month(), MONTHS[(t.month() - 1).clamp(0, 11) as usize]);
        if t.year() != n.year() {
            s.push_str(&format!(" {}", t.year()));
        }
        s
    }
}

pub fn now_ts() -> i64 {
    now()
}

thread_local! {
    static DB: std::cell::RefCell<Option<History>> = const { std::cell::RefCell::new(None) };
}

/// Accès à l'historique (ouvert au premier usage) ; `None` si la base est inaccessible.
pub fn with<R>(f: impl FnOnce(&History) -> R) -> Option<R> {
    DB.with(|db| {
        if db.borrow().is_none() {
            match History::open(&default_path()) {
                Ok(h) => *db.borrow_mut() = Some(h),
                Err(e) => eprintln!("declic : historique inaccessible ({e})"),
            }
        }
        db.borrow().as_ref().map(f)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(title: &str, resume: &str) -> Record {
        Record {
            id: None,
            title: title.into(),
            model: "sonnet".into(),
            access: "cli".into(),
            resume: Some(resume.into()),
            thumbnail: Some(vec![1, 2, 3]),
            turns: vec![Turn { asked: "Répondre".into(), answer: "**B. Réseau**".into(), short: false }],
        }
    }

    #[test]
    fn save_update_get() {
        let h = History::in_memory().unwrap();
        let (id, pruned) = h.save(&record("Pourquoi ?", "s1")).unwrap();
        assert!(pruned.is_empty());
        let mut r = h.get(id).unwrap().unwrap();
        assert_eq!(r.title, "Pourquoi ?");
        assert_eq!(r.turns.len(), 1);
        r.turns.push(Turn { asked: "et en Python ?".into(), answer: "…".into(), short: false });
        assert_eq!(h.save(&r).unwrap().0, id, "même conversation mise à jour");
        let list = h.list().unwrap();
        assert_eq!((list.len(), list[0].turns), (1, 2));
    }

    #[test]
    fn keeps_only_latest_and_reports_sessions() {
        let h = History::in_memory().unwrap();
        let mut pruned = Vec::new();
        for i in 0..KEEP + 3 {
            pruned.extend(h.save(&record(&format!("c{i}"), &format!("s{i}"))).unwrap().1);
        }
        assert_eq!(h.list().unwrap().len(), KEEP);
        assert_eq!(pruned.len(), 3);
        assert!(pruned.iter().all(|(a, _)| a == "cli"));
    }

    #[test]
    fn delete_and_clear() {
        let h = History::in_memory().unwrap();
        let (id, _) = h.save(&record("a", "s-a")).unwrap();
        h.save(&record("b", "s-b")).unwrap();
        assert_eq!(h.delete(id).unwrap(), Some(("cli".into(), "s-a".into())));
        assert_eq!(h.clear().unwrap(), vec![("cli".into(), "s-b".into())]);
        assert!(h.list().unwrap().is_empty());
    }

    #[test]
    fn dates() {
        let now = 1_796_140_000; // 1er déc. 2026, après-midi
        assert!(format_date(now - 60, now).starts_with("aujourd'hui"));
        assert!(format_date(now - 86_400, now).starts_with("hier"));
        assert!(format_date(now - 20 * 86_400, now).ends_with("nov."));
    }
}
