#!/usr/bin/env python3
"""Jalon 0 — preuve de concept Déclic.

Lit l'image (ou le texte) du presse-papier, appelle `claude -p` avec la consigne
par défaut, affiche la réponse en direct dans le terminal et mesure la latence.

Uniquement la bibliothèque standard ; dépend de `wl-paste`, `magick` et `claude`.

Exemples :
    ./poc.py                       # presse-papier, Sonnet, image inline
    ./poc.py -m haiku --court      # réponse très courte (F23)
    ./poc.py -i capture.png -p "en Rust"
    ./poc.py --image-via read      # image passée par l'outil Read (mode du cahier des charges)
    ./poc.py --no-lean             # démarrage Claude Code complet, pour comparer
"""
from __future__ import annotations

import argparse
import base64
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass, field
from pathlib import Path

MAX_SIDE = 1568
HERE = Path(__file__).resolve().parent
LATENCY_LOG = HERE / "latence.tsv"

DEFAULT_PROMPT = """\
Tu reçois une capture d'écran (et parfois du texte en plus) prise par un développeur / étudiant ingénieur.
Identifie d'abord ce que montre la capture, puis réponds selon le cas :

- QUESTION (quiz, exercice, question écrite) : donne la réponse d'abord, puis une explication courte du raisonnement.
  Pour un QCM, cite la lettre et le texte de l'option.
- ERREUR (stack trace, message de compilation, log, boîte de dialogue) : donne la cause probable en une phrase,
  puis le correctif concret (commande ou code), puis comment vérifier.
- CODE (sans erreur visible) : explique ce qu'il fait, signale les bugs évidents.
- TEXTE / DOCUMENT : résume en 3 points maximum.
- INTERFACE (réglages, application) : explique quoi faire, étape par étape.
- AUTRE : décris brièvement et demande ce que l'utilisateur veut.

Règles :
- Première ligne = la réponse ou la cause, sans préambule.
- Si le texte de la capture est illisible ou coupé, dis-le et demande une capture plus large.
- S'il manque une info indispensable (langage, version, OS), pose UNE question au lieu de deviner.
- Réponds dans la langue de la capture, sauf réglage contraire.
- Contexte machine : Linux Fedora, shell bash/zsh.
"""

SHORT_PROMPT = "Réponds en une ligne maximum, sans explication (ex. « B. Réseau »)."


class PocError(Exception):
    pass


# --------------------------------------------------------------------------- presse-papier

@dataclass
class Context:
    image: Path | None = None
    media_type: str | None = None
    text: str | None = None


def read_clipboard(workdir: Path) -> Context:
    if not shutil.which("wl-paste"):
        raise PocError("wl-paste introuvable (paquet wl-clipboard).")
    types = subprocess.run(["wl-paste", "--list-types"], capture_output=True, text=True)
    if types.returncode != 0:
        raise PocError("Presse-papier vide.")
    available = types.stdout.split()
    for mime in ("image/png", "image/jpeg"):
        if mime in available:
            data = subprocess.run(["wl-paste", "--type", mime], capture_output=True).stdout
            raw = workdir / ("clip.png" if mime == "image/png" else "clip.jpg")
            raw.write_bytes(data)
            return Context(image=raw, media_type=mime)
    for mime in ("text/plain;charset=utf-8", "text/plain"):
        if mime in available:  # F3 : texte sans image -> le texte devient le contexte
            text = subprocess.run(["wl-paste", "--type", mime, "--no-newline"],
                                  capture_output=True, text=True).stdout
            if text.strip():
                return Context(text=text)
    raise PocError("Ni image ni texte dans le presse-papier.")


def prepare_image(src: Path, workdir: Path) -> tuple[Path, str]:
    """Redimensionne à MAX_SIDE px sur le plus grand côté (sans agrandir), sortie PNG."""
    out = workdir / f"cap-{int(time.time())}.png"
    subprocess.run(["magick", str(src), "-resize", f"{MAX_SIDE}x{MAX_SIDE}>", str(out)],
                   check=True)
    return out, "image/png"


# --------------------------------------------------------------------------- flux stream-json

@dataclass
class StreamState:
    session_id: str | None = None
    text: list[str] = field(default_factory=list)
    tool_uses: int = 0
    result: dict | None = None
    rate_limited: str | None = None


def parse_event(line: str, state: StreamState) -> str | None:
    """Analyse une ligne stream-json ; renvoie le fragment de texte à afficher, s'il y en a."""
    line = line.strip()
    if not line:
        return None
    try:
        ev = json.loads(line)
    except json.JSONDecodeError:
        return None
    kind = ev.get("type")
    if state.session_id is None and ev.get("session_id"):
        state.session_id = ev["session_id"]
    if kind == "stream_event":
        inner = ev.get("event", {})
        if inner.get("type") == "content_block_start" and \
                inner.get("content_block", {}).get("type") == "tool_use":
            state.tool_uses += 1
        if inner.get("type") == "content_block_delta":
            delta = inner.get("delta", {})
            if delta.get("type") == "text_delta":
                state.text.append(delta["text"])
                return delta["text"]
    elif kind == "rate_limit_event":
        info = ev.get("rate_limit_info", {})
        if info.get("status") not in (None, "allowed", "allowed_warning"):
            state.rate_limited = info.get("status")
    elif kind == "result":
        state.result = ev
    return None


# --------------------------------------------------------------------------- appel claude

def build_command(args, ctx: Context, image: Path | None, system_prompt: str) -> tuple[list[str], str]:
    """Renvoie (argv, stdin)."""
    cmd = ["claude", "-p", "--output-format", "stream-json", "--verbose",
           "--include-partial-messages", "--model", args.model, "--no-session-persistence"]
    if args.lean:
        # Remplace la consigne système de Claude Code (plus courte = plus rapide),
        # pas de serveurs MCP ni de commandes slash.
        cmd += ["--system-prompt", system_prompt, "--strict-mcp-config",
                "--disable-slash-commands"]
    else:
        cmd += ["--append-system-prompt", system_prompt]

    user_text = args.precision or "Réponds."
    if ctx.text:
        user_text = f"Texte du presse-papier :\n```\n{ctx.text}\n```\n\n{user_text}"

    if image and args.image_via == "inline":
        cmd += ["--input-format", "stream-json", "--tools", ""]
        b64 = base64.b64encode(image.read_bytes()).decode()
        msg = {"type": "user", "message": {"role": "user", "content": [
            {"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": b64}},
            {"type": "text", "text": user_text},
        ]}}
        return cmd, json.dumps(msg) + "\n"
    if image:  # image_via == "read" : appel type du cahier des charges
        cmd += ["--tools", "Read", "--allowedTools", "Read"]
        return cmd + ["--", f"{user_text}\nCapture : {image}"], ""
    cmd += ["--tools", ""]
    return cmd + ["--", user_text], ""


def run(args) -> int:
    if not shutil.which("claude"):
        raise PocError("CLI `claude` introuvable : installer Claude Code puis `claude login`.")

    runtime = Path(os.environ.get("XDG_RUNTIME_DIR", tempfile.gettempdir())) / "declic"
    runtime.mkdir(mode=0o700, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=runtime) as tmp, \
            tempfile.TemporaryDirectory(prefix="declic-cwd-") as empty_cwd:
        tmp = Path(tmp)
        t0 = time.monotonic()
        if args.image:
            ctx = Context(image=Path(args.image))
        elif args.texte:
            ctx = Context(text=args.texte)
        else:
            ctx = read_clipboard(tmp)
        image = prepare_image(ctx.image, tmp)[0] if ctx.image else None
        t_ctx = time.monotonic()

        system_prompt = DEFAULT_PROMPT + (f"\n{SHORT_PROMPT}\n" if args.court else "")
        cmd, stdin = build_command(args, ctx, image, system_prompt)
        if args.debug:
            print("$", " ".join(c if len(c) < 80 else c[:77] + "..." for c in cmd), file=sys.stderr)

        src = f"image {image.name}" if image else f"texte ({len(ctx.text)} car.)"
        print(f"\033[2m[{src} · {args.model} · via {args.image_via if image else '-'}"
              f" · {'lean' if args.lean else 'complet'}]\033[0m", file=sys.stderr)

        t_spawn = time.monotonic()
        proc = subprocess.Popen(cmd, cwd=empty_cwd, stdin=subprocess.PIPE,
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        proc.stdin.write(stdin)
        proc.stdin.close()

        state = StreamState()
        t_first = None
        record = open(args.record, "w") if args.record else None
        try:
            for line in proc.stdout:
                if args.raw:
                    print(line.rstrip()[:300], file=sys.stderr)
                frag = parse_event(line, state)
                if frag:
                    if t_first is None:
                        t_first = time.monotonic()
                    if record:  # fragments réels, pour rejouer le flux (tests du rendu Markdown)
                        record.write(json.dumps({"t": round(time.monotonic() - t_first, 4),
                                                 "text": frag}, ensure_ascii=False) + "\n")
                    sys.stdout.write(frag)
                    sys.stdout.flush()
        except KeyboardInterrupt:  # annulation propre (F9)
            proc.terminate()
            proc.wait(5)
            print("\n[annulé]", file=sys.stderr)
            return 130
        proc.wait()
        if record:
            record.close()
        t_end = time.monotonic()
        print(flush=True)

        res = state.result or {}
        if proc.returncode != 0 or res.get("is_error") or not state.text:
            err = proc.stderr.read().strip()
            detail = res.get("result") or err or f"code de sortie {proc.returncode}"
            if state.rate_limited:
                detail = f"limite d'usage atteinte ({state.rate_limited}). {detail}"
            elif "login" in detail.lower() or "auth" in detail.lower():
                detail = f"CLI non connectée ? lancer `claude login`. ({detail})"
            raise PocError(detail)

        first = (t_first - t_spawn) if t_first else float("nan")
        line = (f"contexte {t_ctx - t0:.2f}s · 1er mot {first:.2f}s · total {t_end - t_spawn:.2f}s"
                f" · API {res.get('duration_api_ms', 0) / 1000:.2f}s"
                f" · outils {state.tool_uses} · session {state.session_id}")
        print(f"\033[2m[{line}]\033[0m", file=sys.stderr)

        if not args.no_log:
            new = not LATENCY_LOG.exists()
            with LATENCY_LOG.open("a") as f:
                if new:
                    f.write("date\tmodele\tvia\tlean\tsource\tcontexte_s\tpremier_mot_s\ttotal_s"
                            "\tapi_s\toutils\tnote\n")
                f.write("\t".join(map(str, [
                    time.strftime("%Y-%m-%d %H:%M:%S"), args.model,
                    args.image_via if image else "-", int(args.lean),
                    "image" if image else "texte", f"{t_ctx - t0:.2f}", f"{first:.2f}",
                    f"{t_end - t_spawn:.2f}", f"{res.get('duration_api_ms', 0) / 1000:.2f}",
                    state.tool_uses, args.note or ""])) + "\n")
    return 0


def main() -> int:
    p = argparse.ArgumentParser(description="Déclic — jalon 0 : capture → claude -p → terminal")
    p.add_argument("-m", "--model", default="sonnet", help="haiku, sonnet, opus (défaut : sonnet)")
    p.add_argument("-p", "--precision", help="précision ajoutée à la consigne (texte tapé)")
    p.add_argument("-i", "--image", help="utiliser ce fichier au lieu du presse-papier")
    p.add_argument("-t", "--texte", help="utiliser ce texte comme contexte au lieu du presse-papier")
    p.add_argument("--record", metavar="FICHIER.jsonl",
                   help="enregistrer les fragments de texte reçus (t, text) pour les rejouer")
    p.add_argument("-c", "--court", action="store_true", help="réponse très courte (F23)")
    p.add_argument("--image-via", choices=["inline", "read"], default="inline",
                   help="inline : bloc image base64 sur stdin (défaut) ; read : outil Read")
    p.add_argument("--no-lean", dest="lean", action="store_false",
                   help="garder la consigne système et la config complètes de Claude Code")
    p.add_argument("-n", "--note", help="note ajoutée à la ligne de latence.tsv")
    p.add_argument("--no-log", action="store_true", help="ne pas écrire dans latence.tsv")
    p.add_argument("--raw", action="store_true", help="afficher les événements JSON bruts")
    p.add_argument("--debug", action="store_true", help="afficher la commande lancée")
    args = p.parse_args()
    try:
        return run(args)
    except PocError as e:
        print(f"\033[31mErreur : {e}\033[0m", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
