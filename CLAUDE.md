# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

**Déclic** is a personal Linux desktop launcher. The user takes a screenshot, presses Super+C, and a keyboard-driven floating menu sends the clipboard image to Claude and streams the answer. `Cahier des charges.md` (French) is the spec and the source of truth. It uses requirement IDs F1–F23; refer to them in commits and code comments. When the code changes what the spec says, update the spec as well. Requirements, UI strings and code comments are in French.

Layout: `declic/` is the app (Cargo workspace member). `design-system/` (`CHARTE.md`, `tokens.json`, `composants.css`, `logos/`) and `maquettes/` (HTML + PNG of every menu state) are the visual reference: follow them for any UI change. The charter's voice rules apply to every UI string: tutoiement, short sentences, actions as infinitive verbs in sentence case, no exclamation marks, no emoji, no internal jargon (« fournisseur », « session »). `poc/` is the milestone 0 Python proof of concept. `eval/` is the Markdown renderer evaluation (excluded from the workspace, see `eval/RESULTATS.md`). `data/` holds the `.desktop` files and `scripts/install.sh` installs for the current user.

## Commands

**The dev machine has 7.4 GB of RAM: a full parallel build crashed it.** `.cargo/config.toml` limits cargo to 2 jobs and the profiles use `debug = "line-tables-only"`. Run every build, test, install or RPM build inside a memory-capped scope: `systemd-run --user --scope -q -p MemoryMax=4G -p MemorySwapMax=0 nice -n 10 <command>`. SQLite comes from the system (`sqlite-devel`), not compiled from the bundled C source.

```bash
cargo build -p declic                      # needs gtk4-devel gtksourceview5-devel libadwaita-devel
cargo test -p declic                       # unit tests (stream-json parser, fences, config, clipboard images)
cargo test -p declic stream_json           # tests of one module
cargo test -p declic -- closed_fence       # a single test
scripts/install.sh [--autostart|--uninstall]   # release build → ~/.local/bin/declic + .desktop + icons
scripts/rpm.sh                             # RPM in target/rpm/RPMS (reuses target/; --nodeps because Rust comes from rustup)
gh release create vX.Y.Z --target main --title "Déclic X.Y.Z" --notes-file notes.md   # release: bump the version in declic/Cargo.toml and packaging/declic.spec first; CI (.github/workflows/build.yml, Fedora 44 container) attaches the RPM, the stripped binary and SHA256SUMS, and fails if the tag doesn't match the Cargo version

declic daemon            # resident process (one per session, GtkApplication on D-Bus)
declic toggle | show     # open the menu; starts the daemon if it isn't running
declic capture | history | settings
declic quit
declic _type "texte"     # test commands: put text in the input,
declic _key "<Control>n" # press a key (GTK accelerator syntax: Escape, Tab, BackSpace, "<Control>v"…),
declic _send             # press Enter,
declic _snapshot f.png   # save the whole window as PNG (check rendering without a screenshot)
declic _error            # show the "not logged in" error banner (error state without breaking the CLI)
ADW_DEBUG_COLOR_SCHEME=prefer-light declic daemon   # force the light theme (most mockups are light)
```

To test a change: `scripts/install.sh`, then `declic daemon &`. Put an image in the clipboard with `wl-copy --type image/png < f.png`, then run `declic show; declic _send; sleep 8; declic _snapshot /tmp/x.png`. Follow-ups: `declic _type "…"; declic _send`. This replaces the user's clipboard, so save and restore it (text and image). `pgrep -f` matches its own wrapper shell, so use `pgrep -x declic`. A `cargo install` over the installed binary needs `declic quit` first.

Proof of concept and evaluation:

```bash
poc/poc.py [-i shot.png | -t "text"] [-m haiku] [-c] [--record out.jsonl]   # clipboard → claude -p → terminal; logs poc/latence.tsv
cd poc && python3 -m unittest -v test_poc
cd eval && cargo run --release --bin replay                                  # parse cost per fragment over eval/corpus
cd eval && cargo run --release --features gtk --bin gtk_view -- 09-long --mode mdstream --png captures/x.png --quit
```

## Architecture (`declic/src`)

- `main.rs`: a single-instance `adw::Application` with `HANDLES_COMMAND_LINE`. Other invocations forward their command (`toggle`, `quit`…) to the resident process over D-Bus; there is no custom IPC. `startup` builds the window once (hidden) and registers the shortcut, and `app.hold()` keeps the process alive.
- `shortcut.rs`: two shortcuts, `toggle` (Super+C) and `capture` (Super+Shift+C, F5: `take_screenshot()` opens GNOME's interactive capture through the Screenshot portal, then the menu opens with that file instead of the clipboard). Both go through the XDG GlobalShortcuts portal through `ashpd` (feature `async-io`, so no tokio). Outside Flatpak, `register_host_app` must succeed first: it needs `~/.local/share/applications/fr.declic.Declic.desktop` with an **absolute** `Exec`, otherwise the error is "App info not found" and then "An app id is required". On first registration GNOME shows a confirmation dialog, and `bind_shortcuts` waits for the answer. GNOME 50 ships portal version 1, which may not send an activation token. The fallback is a GNOME custom shortcut running `declic toggle`.
- `window.rs`: the menu and all keyboard handling (list in the module doc), laid out after `maquettes/`. Before sending: a top bar (context chips + multi-line `TextView` input), banners (empty clipboard…), the « Actions rapides » list (icon, name, description, keycaps; 5 rows visible), and a footer with keycaps whose content depends on the state (`refresh_footer`). After the first send, the top bar shows what was asked (first-turn chips stay, not removable), the conversation appears (follow-ups as `user-turn` bubbles, Claude's questions and errors as banners), and **the input moves to a bottom `followup` row with the mark** (`move_input`). Enter with an empty input means « Réessayer » after an error, or « Expliquer » after a short answer. Pending context is sent with the next message, then cleared. `State.generation` increments on every open and close, and `conv_id` on every new conversation; async results from an older one are dropped. Esc interrupts a running turn (the conversation continues); otherwise it hides the menu, which closes the conversation.
- History (F17), in `window.rs` + `history.rs`: after each `TurnDone` the conversation is saved (title = typed question, or the answer's summary line when nothing was typed; thumbnail; turns as Markdown; resume token). Ctrl+H swaps the action list for the history list (Enter reopens and resumes, Delete deletes, Esc goes back). `history.rs` is SQLite in `~/.local/share/declic/historique.sqlite3`, capped at 50; pruning and deletion return resume tokens so the CLI sessions are deleted too. Ctrl+O (F18) copies the capture (or the question) and opens claude.ai/new; it cannot copy both. Ctrl+, opens `settings.rs` (mockup 06, `adw::PreferencesDialog`): each change is written with `config::set_value` (`toml_edit`, comments kept) and applied by `DeclicWindow::reload_config` (config and provider are `RefCell`s). `tray.rs` (F22) is a `ksni` StatusNotifierItem in its own thread (needs the AppIndicator extension), commands sent back over `async-channel`.
- `actions.rs`: the action filter. Each typed word must be the prefix of a word in the action's name, ignoring case and accents. More than 40 characters, or several lines, counts as a question, not a filter. Enter runs the selected action; Tab turns the typed text into a précision.
- `clipboard.rs`: runs `wl-paste` through `gio::Subprocess`. `wl-clipboard-rs` needs the data-control protocol, which Mutter lacks, and the GDK clipboard needs focus. Images are decoded, resized to 1568 px and thumbnailed in `gio::spawn_blocking`.
- `claude/`: the provider abstraction (F19). `Provider::start(system_prompt, model, resume, on_event) -> Conversation`, then `Conversation::{send(Message), interrupt, close, resume_token}`. `resume_token` is opaque to the rest of the app (CLI: the session id; API: the messages JSON without images or thinking blocks) and is what the history stores; `Provider::access()` (« cli »/« api ») says which mode can use it, and `claude::forget` deletes a CLI session file (`~/.claude/projects/-run-user-1000-declic-cwd/<id>.jsonl`, id validated as hex+dashes). Each `send` ends with `TurnDone`, `Interrupted` or `Error`, and `Closed` means the process is gone. Nothing outside this module knows which mode is used. `cli.rs` (mode A) runs **one `claude -p --input-format stream-json` process per conversation**, from the empty `$XDG_RUNTIME_DIR/declic/cwd` with `--tools ""`. Every message is one JSON line on stdin (images in base64, then text), written by a single writer task (a `futures_channel::mpsc` queue) so writes never overlap. The CLI keeps the context between turns and emits a `result` after each turn, so follow-ups need no `--resume`. When history is on, sessions are kept on disk (no `--no-session-persistence`) so a conversation reopened from history starts with `--resume <id>`. Interruption is the `control_request` `{"subtype":"interrupt"}`: the CLI answers with a `result` and the conversation continues (SIGTERM after 3 s if it doesn't). With `prewarm` (the default), the process starts when the menu opens: nothing is sent before Enter, and the first word arrives in about 0.7 s instead of 1.1 s. The system prompt is fixed at start, so actions and the short answer put their instruction in the message itself (`prompt::compose`). `stream_json.rs` is the tested parser. `api.rs` (mode B) streams `POST /v1/messages` with `ureq` in a thread (no tokio; events come back over `async-channel`), `anthropic-version: 2026-10-21`, models `claude-{haiku,sonnet,opus}-5-5`, `output_config.effort: "low"` for speed, and `fallbacks: "default"` + beta `server-side-fallback-2026-07-01` on Sonnet/Opus 5.5. The conversation keeps the messages and appends each response's content blocks unchanged (thinking blocks included); on error or refusal the unanswered user message is popped so « Réessayer » resends it. The key lives in Secret Service via `secret-tool` (attributes `application fr.declic.Declic kind anthropic-api-key`), never in the config.
- `response/`: the streaming Markdown view behind `ResponseView { new(short), append, finish, text, code_block, set_shortcuts_active }` (one per turn; only the last turn's code blocks show and answer to Alt+N). The first block gets the `summary` style (F14); a short answer gets the « Réponse courte » pill and the large style; a pink `caret` shows while streaming. `mdstream` splits the stream into blocks. Each block gets a `gtk4cmark::MarkdownView`, except `CodeFence` blocks, which use Déclic's own `CodeBlock` (GtkSourceView: full height, light/dark scheme, Copy button, Alt+N). Only the block still being written is updated (about 1 ms whatever the length; see `eval/RESULTATS.md`). A block whose kind changes is replaced in place. Code fences inside list items stay with gtk4cmark (known limitation).
- `config.rs`: `~/.config/declic/config.toml` (F20): `access`, `model`, `shortcut`, `capture_shortcut`, `prewarm`, `language` (« capture »/« fr », F21: rewrites the language rule of the system prompt), `short_by_default`, `history`, `tray`, `claude_path`, `prompt` (empty means the spec's prompt) and `[[actions]]` (`name`, `prompt`, `description`, `icon`, `short`, optional `shortcut` in GTK syntax and `model`). Every key is optional and unknown keys are rejected. The file is created with comments if missing, and untouched files from earlier milestones are upgraded automatically (`TEMPLATE_V1`, `TEMPLATE_V2`). The `template_equals_defaults` test keeps the template in sync with `default_actions()`.
- `theme.rs`: the design system in code. `COLORS` copies `design-system/tokens.json` (keep them in sync). They become `--dc-*` CSS variables and override Adwaita's (purple accent…), and the provider is swapped when GNOME switches between light and dark. It also generates the GtkSourceView schemes `declic`/`declic-dark` from the `code-*` tokens. `style.css` uses only `--dc-*` variables. **Déclic's own icons (`data/icons/declic-*-symbolic.svg`, taken from the mockups) are drawn with strokes**, and GTK's symbolic recolouring fills their shapes. So `theme::icon(name, Role)` renders them as textures in the colour of their role's token, and `set_icon_role` recolours them (the selected action row turns purple). Adwaita icon names still go through GTK and CSS `color`. `theme::mark()` is the two-colour logo (light or dark version).
- `prompt.rs`: the default system prompt, `compose` (clipboard text, action instruction, précisions, typed text → message text) and `asks_question` (F16: the footer invites an answer when Claude ends with a question).

**GTK pitfall**: `.css_classes([...])` in a builder *replaces* a widget's default classes. On a window it removes `background`, which makes the window fully transparent. On a TextView/SourceView it removes `view`. Use `add_css_class` for those. Also, gtk4-rs `is_visible()` is `gtk_widget_is_visible`, which is false while the window is hidden. Use `get_visible()` for a widget's own flag. `_snapshot` captures the whole window, background included, so a missing background does show up in the PNG.

**Version pin**: `gtk4cmark` 0.0.4 requires `gtk4` 0.10 and `sourceview5` 0.10, so the whole app stays on gtk4 0.10 / libadwaita 0.8. Check `cargo tree -d` when adding GTK crates.

## Findings that shape the code

- **Inline image, not `Read`** (milestone 0): first word in about 1.1–1.6 s, against about 4.4 s when Claude reads a file with the `Read` tool. `--allowedTools` only auto-approves tools; `--tools` limits which tools exist.
- stream-json: `system/init` gives `session_id`, `stream_event`/`text_delta` carries the text, plus `rate_limit_event` and the final `result` (`is_error`). The complete `assistant` message repeats the deltas, so never show both.
- The "answer in the capture's language" rule is applied inconsistently (F21).
- The daemon may start without `~/.local/bin` in its PATH, so `ClaudeCli::binary()` also searches there.
- Idle memory: PSS about 79 MB (36 MB private); RSS is 126 MB because it counts shared GTK libraries.

## Rules that must not be broken (mode A)

- Only launch the official `claude` binary as logged in by `claude login`. **Never read, copy or reuse its OAuth token.**
- No `--bare` (it requires an API key), no automation of the claude.ai web UI, personal use only.
- Clear errors for: `claude` missing or not logged in, usage limit, empty clipboard, network down (`stream_json::explain_error`). Cancelling must stop the subprocess (SIGTERM).

## Milestones

0. Proof of concept (`poc/`): done, except testing real GNOME captures.
1. MVP: done (F1–F3, F6, F9–F14, F19, F23).
2. Context and follow-ups: done (F7, F8, F15, F16, F20). Untested in real use: drag-and-drop and mouse interaction.
3. Comfort features: done (F4, F5, F17, F18, F21, F22, API-key mode, settings window, RPM). Tested live: history, reopen with `--resume`, both shortcuts registered, tray icon registered. Not tested live: API mode with a real key, the F5 capture flow (needs a person to select a zone), Ctrl+O, the Settings dialog's rendering, tray menu clicks.
