//! Mode A : la CLI officielle `claude -p`, connectée par `claude login` (abonnement).
//!
//! Un processus par conversation : chaque message est une ligne JSON écrite sur l'entrée
//! standard (`--input-format stream-json`), images en base64, sans outil. Le processus garde
//! le contexte entre les tours (F15) et émet un `result` à la fin de chacun. Échap envoie une
//! requête de contrôle `interrupt` : le tour s'arrête, la conversation continue (F9).
//! La CLI tourne dans un dossier vide pour ne lire aucun projet.
//!
//! Règles : on ne lance que le binaire officiel, on ne touche jamais à son jeton OAuth,
//! pas de `--bare` (il exige une clé API).
use std::cell::{Cell, RefCell};
use std::ffi::OsStr;
use std::path::PathBuf;
use std::rc::Rc;

use base64::Engine;
use futures_channel::mpsc;
use futures_util::StreamExt;
use gtk4::gio::{self, prelude::*};
use gtk4::glib;

use super::stream_json::{ErrorText, Line, explain_error, parse_line};
use super::{Conversation, Event, EventSink, Message, Provider};

pub struct ClaudeCli {
    configured_path: Option<String>,
    /// Garder les sessions sur disque (historique activé) pour pouvoir les reprendre.
    persist: bool,
}

impl ClaudeCli {
    pub fn new(configured_path: Option<String>, persist: bool) -> Self {
        Self { configured_path, persist }
    }

    fn binary(&self) -> Option<PathBuf> {
        find_binary(self.configured_path.as_deref())
    }
}

/// Le démon lancé à l'ouverture de session n'a pas forcément `~/.local/bin` dans son PATH.
pub fn find_binary(configured: Option<&str>) -> Option<PathBuf> {
    {
        if let Some(p) = configured {
            return Some(PathBuf::from(p));
        }
        if let Some(p) = glib::find_program_in_path("claude") {
            return Some(p);
        }
        let home = glib::home_dir();
        [".local/bin/claude", ".claude/local/claude"]
            .iter()
            .map(|p| home.join(p))
            .find(|p| p.is_file())
    }
}

/// Dossier de travail vide, propre à Déclic.
fn empty_workdir() -> PathBuf {
    let dir = glib::user_runtime_dir().join("declic").join("cwd");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Dossier où Claude Code range les sessions lancées depuis `empty_workdir()`.
fn sessions_dir() -> PathBuf {
    let config = std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| glib::home_dir().join(".claude"));
    // Claude Code nomme le dossier d'après le répertoire de travail, « / » remplacés par « - ».
    let encoded: String = empty_workdir().to_string_lossy().chars().map(|c| if c == '/' || c == '.' { '-' } else { c }).collect();
    config.join("projects").join(encoded)
}

/// Un identifiant de session : uniquement hexadécimal et tirets (jamais un chemin).
fn valid_session_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// Supprime la session enregistrée par Claude Code pour une conversation effacée de l'historique.
pub fn forget_session(id: &str) {
    if valid_session_id(id) {
        let _ = std::fs::remove_file(sessions_dir().join(format!("{id}.jsonl")));
    }
}

pub fn build_args(system_prompt: &str, model: &str, persist: bool, resume: Option<&str>) -> Vec<String> {
    let mut args: Vec<String> = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--include-partial-messages",
        "--model",
        model,
        "--tools",
        "",
        "--system-prompt",
        system_prompt,
        "--strict-mcp-config",
        "--disable-slash-commands",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    if !persist {
        args.push("--no-session-persistence".into());
    }
    if let Some(id) = resume.filter(|id| valid_session_id(id)) {
        args.push("--resume".into());
        args.push(id.into());
    }
    args
}

/// Une ligne JSON par message : images d'abord, puis le texte.
pub fn message_line(m: &Message) -> String {
    let mut content: Vec<serde_json::Value> = m
        .images
        .iter()
        .map(|img| {
            serde_json::json!({
                "type": "image",
                "source": {
                    "type": "base64",
                    "media_type": img.media_type,
                    "data": base64::engine::general_purpose::STANDARD.encode(&img.bytes),
                }
            })
        })
        .collect();
    content.push(serde_json::json!({ "type": "text", "text": m.text }));
    let line = serde_json::json!({ "type": "user", "message": { "role": "user", "content": content } });
    format!("{line}\n")
}

pub fn interrupt_line(id: u64) -> String {
    let line = serde_json::json!({
        "type": "control_request",
        "request_id": format!("declic_{id}"),
        "request": { "subtype": "interrupt" },
    });
    format!("{line}\n")
}

struct TurnState {
    in_turn: Cell<bool>,
    got_text: Cell<bool>,
    interrupting: Cell<bool>,
    rate_limited: RefCell<Option<String>>,
}

struct CliConversation {
    model: String,
    process: Option<gio::Subprocess>,
    writer: RefCell<Option<mpsc::UnboundedSender<String>>>,
    alive: Rc<Cell<bool>>,
    turn: Rc<TurnState>,
    on_event: EventSink,
    interrupts: Cell<u64>,
    session_id: Rc<RefCell<Option<String>>>,
}

impl Conversation for CliConversation {
    fn send(&self, message: Message) {
        let sent = self.writer.borrow().as_ref().is_some_and(|w| w.unbounded_send(message_line(&message)).is_ok());
        if !sent || !self.alive.get() {
            let cb = self.on_event.clone();
            glib::idle_add_local_once(move || {
                cb(Event::Error(ErrorText::new("Claude Code ne répond pas", "Réessaie : une nouvelle conversation sera ouverte.")))
            });
            return;
        }
        self.turn.in_turn.set(true);
        self.turn.got_text.set(false);
        self.turn.interrupting.set(false);
    }

    fn interrupt(&self) {
        if !self.turn.in_turn.get() || self.turn.interrupting.get() {
            return;
        }
        self.turn.interrupting.set(true);
        self.interrupts.set(self.interrupts.get() + 1);
        if let Some(w) = self.writer.borrow().as_ref() {
            let _ = w.unbounded_send(interrupt_line(self.interrupts.get()));
        }
        // Filet de sécurité : sans fin de tour sous 3 s, on arrête le processus.
        let (alive, turn, process) = (self.alive.clone(), self.turn.clone(), self.process.clone());
        glib::timeout_add_local_once(std::time::Duration::from_secs(3), move || {
            if alive.get() && turn.in_turn.get() && turn.interrupting.get()
                && let Some(p) = process
            {
                p.send_signal(15);
            }
        });
    }

    fn close(&self) {
        // Fermer l'entrée standard termine la CLI ; SIGTERM si un tour est en cours.
        self.writer.borrow_mut().take();
        self.alive.set(false);
        if let Some(p) = &self.process {
            p.send_signal(15);
        }
    }

    fn is_alive(&self) -> bool {
        self.alive.get()
    }

    fn model(&self) -> &str {
        &self.model
    }

    fn resume_token(&self) -> Option<String> {
        self.session_id.borrow().clone()
    }
}

impl Provider for ClaudeCli {
    fn access(&self) -> &'static str {
        "cli"
    }

    fn start(&self, system_prompt: &str, model: &str, resume: Option<&str>, on_event: EventSink) -> Rc<dyn Conversation> {
        let dead = |msg: ErrorText| -> Rc<dyn Conversation> {
            Rc::new(CliConversation {
                model: model.into(),
                process: None,
                writer: RefCell::new(None),
                alive: Rc::new(Cell::new(false)),
                turn: Rc::new(TurnState {
                    in_turn: Cell::new(false),
                    got_text: Cell::new(false),
                    interrupting: Cell::new(false),
                    rate_limited: RefCell::new(None),
                }),
                on_event: {
                    // Le message d'erreur s'affiche au premier envoi.
                    let cb = on_event.clone();
                    Rc::new(move |e| match e {
                        Event::Error(_) => cb(Event::Error(msg.clone())),
                        other => cb(other),
                    })
                },
                interrupts: Cell::new(0),
                session_id: Rc::new(RefCell::new(resume.map(str::to_owned))),
            })
        };
        let Some(binary) = self.binary() else {
            return dead(ErrorText::new("Claude Code est introuvable", "Installe Claude Code, puis lance `claude login` dans un terminal."));
        };

        let launcher = gio::SubprocessLauncher::new(
            gio::SubprocessFlags::STDIN_PIPE | gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_PIPE,
        );
        launcher.set_cwd(empty_workdir());
        let args = build_args(system_prompt, model, self.persist, resume);
        let session_id = Rc::new(RefCell::new(resume.map(str::to_owned)));
        let mut argv: Vec<&OsStr> = vec![binary.as_os_str()];
        argv.extend(args.iter().map(OsStr::new));
        let process = match launcher.spawn(&argv) {
            Ok(p) => p,
            Err(e) => {
                return dead(ErrorText::new("Impossible de lancer Claude Code", &format!("{} : {e}", binary.display())));
            }
        };

        let alive = Rc::new(Cell::new(true));
        let turn = Rc::new(TurnState {
            in_turn: Cell::new(false),
            got_text: Cell::new(false),
            interrupting: Cell::new(false),
            rate_limited: RefCell::new(None),
        });

        // Un seul rédacteur : les écritures sur stdin ne se chevauchent jamais.
        let (tx, mut rx) = mpsc::unbounded::<String>();
        let input = process.stdin_pipe().expect("stdin");
        glib::spawn_future_local(async move {
            while let Some(line) = rx.next().await {
                if input.write_all_future(line.into_bytes(), glib::Priority::DEFAULT).await.is_err() {
                    break;
                }
            }
            let _ = input.close_future(glib::Priority::DEFAULT).await;
        });

        let stderr_text = Rc::new(RefCell::new(String::new()));
        {
            let err = gio::DataInputStream::new(&process.stderr_pipe().expect("stderr"));
            let stderr_text = stderr_text.clone();
            glib::spawn_future_local(async move {
                while let Ok(Some(line)) = err.read_line_utf8_future(glib::Priority::DEFAULT).await {
                    let mut s = stderr_text.borrow_mut();
                    if s.len() < 8192 {
                        s.push_str(&line);
                        s.push('\n');
                    }
                }
            });
        }

        {
            let out = gio::DataInputStream::new(&process.stdout_pipe().expect("stdout"));
            let (process, alive, turn, on_event) = (process.clone(), alive.clone(), turn.clone(), on_event.clone());
            let session_id = session_id.clone();
            glib::spawn_future_local(async move {
                while let Ok(Some(line)) = out.read_line_utf8_future(glib::Priority::HIGH).await {
                    if !alive.get() {
                        continue;
                    }
                    match parse_line(&line) {
                        Line::Session(id) => *session_id.borrow_mut() = Some(id),
                        Line::Text(t) if turn.in_turn.get() && !turn.interrupting.get() => {
                            turn.got_text.set(true);
                            on_event(Event::Text(t));
                        }
                        Line::RateLimited(s) => *turn.rate_limited.borrow_mut() = Some(s),
                        Line::Result { is_error, text } if turn.in_turn.get() => {
                            turn.in_turn.set(false);
                            let rate_limited = turn.rate_limited.borrow_mut().take();
                            if turn.interrupting.replace(false) {
                                on_event(Event::Interrupted);
                            } else if is_error {
                                on_event(Event::Error(explain_error(
                                    text.as_deref().unwrap_or_default(),
                                    rate_limited.as_deref(),
                                )));
                            } else {
                                if !turn.got_text.get() {
                                    match text {
                                        Some(t) if !t.is_empty() => on_event(Event::Text(t)),
                                        _ => {
                                            on_event(Event::Error(ErrorText::new("Réponse vide", "Réessaie, ou reformule ta demande.")));
                                            continue;
                                        }
                                    }
                                }
                                on_event(Event::TurnDone);
                            }
                        }
                        _ => {}
                    }
                }
                let _ = process.wait_future().await;
                let was_alive = alive.replace(false);
                if !was_alive {
                    return; // fermée par Déclic
                }
                if turn.in_turn.replace(false) {
                    if turn.interrupting.get() {
                        on_event(Event::Interrupted);
                    } else {
                        glib::timeout_future(std::time::Duration::from_millis(50)).await;
                        let err = stderr_text.borrow().clone();
                        let detail = if err.trim().is_empty() {
                            format!("Claude Code s'est arrêté (code {})", process.exit_status())
                        } else {
                            err
                        };
                        on_event(Event::Error(explain_error(&detail, turn.rate_limited.borrow().as_deref())));
                    }
                }
                on_event(Event::Closed);
            });
        }

        Rc::new(CliConversation {
            model: model.into(),
            process: Some(process),
            writer: RefCell::new(Some(tx)),
            alive,
            turn,
            on_event,
            interrupts: Cell::new(0),
            session_id,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::claude::Image;

    #[test]
    fn args_without_tools_nor_bare() {
        let args = build_args("consigne", "sonnet", false, None);
        assert!(args.iter().any(|a| a == "--no-session-persistence"));
        let resumed = build_args("c", "haiku", true, Some("7813153a-01eb-495a-b116-61a789397707"));
        assert!(!resumed.iter().any(|a| a == "--no-session-persistence"));
        assert!(resumed.windows(2).any(|w| w[0] == "--resume" && w[1].starts_with("7813153a")));
        assert!(!build_args("c", "haiku", true, Some("../../etc/passwd")).iter().any(|a| a == "--resume"));
        assert!(args.windows(2).any(|w| w[0] == "--tools" && w[1].is_empty()));
        assert!(args.windows(2).any(|w| w[0] == "--system-prompt" && w[1] == "consigne"));
        assert!(args.windows(2).any(|w| w[0] == "--input-format" && w[1] == "stream-json"));
        assert!(!args.iter().any(|a| a == "--bare"));
    }

    #[test]
    fn message_has_images_then_text() {
        let img = |b: u8| Image { bytes: vec![b], media_type: "image/png" };
        let line = message_line(&Message { text: "Réponds.".into(), images: vec![img(1), img(2)] });
        assert!(line.ends_with('\n') && line.matches('\n').count() == 1);
        let v: serde_json::Value = serde_json::from_str(line.trim()).unwrap();
        let content = &v["message"]["content"];
        assert_eq!(content.as_array().unwrap().len(), 3);
        assert_eq!(content[0]["source"]["data"], "AQ==");
        assert_eq!(content[1]["source"]["data"], "Ag==");
        assert_eq!(content[2]["text"], "Réponds.");
    }

    #[test]
    fn interrupt_is_control_request() {
        let v: serde_json::Value = serde_json::from_str(interrupt_line(3).trim()).unwrap();
        assert_eq!(v["type"], "control_request");
        assert_eq!(v["request"]["subtype"], "interrupt");
        assert_eq!(v["request_id"], "declic_3");
    }
}
