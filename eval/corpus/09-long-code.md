Ce fichier teste `parse_event(ligne, état)`, qui lit une à une les lignes JSON émises par `claude -p` en mode `stream-json`. La fonction renvoie le texte à afficher, le cas échéant, et met à jour un `StreamState`. `poc.py` n'est pas fourni : son comportement est donc déduit des tests.

## Explication

**Préparation**
- `from poc import StreamState, parse_event` importe le code testé.
- `SID` est un identifiant de session fixe.
- `ev(**kw)` fabrique une ligne JSON contenant ce `session_id` et les champs passés en argument. Une clé `session_id` dans `kw` remplace la valeur par défaut.

**`test_text_deltas_and_session`** simule une réponse complète :

| Événement | Rôle | Sortie attendue |
|---|---|---|
| `system` / `init` | début de session | rien |
| `content_block_start` (texte vide) | ouverture d'un bloc | rien de visible |
| deux `text_delta` | fragments en streaming | `"B. "`, `"Réseau"` |
| `assistant` | message complet | rien, pour éviter un doublon |
| `result` | bilan final | rien, mais stocké dans `s.result` |

L'expression `(parse_event(l, s) for l in lines)` traite les lignes dans l'ordre avec le même état. Le filtre `if f` écarte `None`, mais aussi `""` : le test ne distingue donc pas ces deux retours.

**Autres tests**
- `test_tool_use_counted` : l'ouverture d'un bloc `tool_use` porte le compteur à 1. Il ne vérifie ni le cumul ni la valeur renvoyée.
- `test_rate_limit` : `allowed` laisse `rate_limited` à `None`, tandis que `rejected` y enregistre le statut.
- `test_garbage_ignored` : une ligne vide ou non JSON renvoie `None` sans exception. Il ne vérifie pas que l'état reste intact.

## Tests manquants

À placer dans `test_poc_extra.py`. Certaines attentes sont des **choix de comportement que je suppose**. Un échec peut donc révéler un bug ou une attente différente de votre conception.

```python
"""Tests complémentaires du parseur stream-json."""
import json
import unittest

from poc import StreamState, parse_event

SID = "8acae748-3b70-4600-ac10-5eb7a6c09931"


def ev(**kw):
    return json.dumps({"session_id": SID, **kw})


def stream(event):
    return ev(type="stream_event", event=event)


def delta(payload):
    return stream({"type": "content_block_delta", "index": 0, "delta": payload})


def tool_start(index, name):
    return stream({"type": "content_block_start", "index": index,
                   "content_block": {"type": "tool_use", "name": name}})


class ParseEventExtraTest(unittest.TestCase):
    def assert_untouched(self, s):
        self.assertIsNone(s.session_id)
        self.assertIsNone(s.result)
        self.assertIsNone(s.rate_limited)
        self.assertEqual(s.tool_uses, 0)

    def test_initial_state(self):
        self.assert_untouched(StreamState())

    def test_garbage_leaves_state_untouched(self):
        for line in ("", "   \n", "not json", '{"type": "result"'):
            with self.subTest(line=line):
                s = StreamState()
                self.assertIsNone(parse_event(line, s))
                self.assert_untouched(s)

    # Hypothèse : un JSON valide qui n'est pas un objet est ignoré
    def test_non_object_json_ignored(self):
        for line in ("null", "42", '"texte"', "[]", '[{"type": "result"}]'):
            with self.subTest(line=line):
                s = StreamState()
                self.assertIsNone(parse_event(line, s))
                self.assert_untouched(s)

    def test_unknown_event_ignored(self):
        s = StreamState()
        self.assertIsNone(parse_event(ev(type="futur_type"), s))
        self.assertIsNone(s.result)
        self.assertEqual(s.tool_uses, 0)

    def test_trailing_newline_accepted(self):
        s = StreamState()
        line = delta({"type": "text_delta", "text": "ok"}) + "\r\n"
        self.assertEqual(parse_event(line, s), "ok")

    def test_text_whitespace_preserved(self):
        s = StreamState()
        line = delta({"type": "text_delta", "text": "  a\n\n"})
        self.assertEqual(parse_event(line, s), "  a\n\n")

    def test_non_text_deltas_not_displayed(self):
        payloads = (
            {"type": "input_json_delta", "partial_json": '{"file":'},
            {"type": "thinking_delta", "thinking": "secret"},
            {"type": "signature_delta", "signature": "abc"},
        )
        for payload in payloads:
            with self.subTest(kind=payload["type"]):
                self.assertIsNone(parse_event(delta(payload), StreamState()))

    def test_multiple_tool_uses_accumulate(self):
        s = StreamState()
        self.assertIsNone(parse_event(tool_start(0, "Read"), s))
        self.assertIsNone(parse_event(tool_start(1, "Bash"), s))
        self.assertEqual(s.tool_uses, 2)

    # Hypothèse : le message complet ne recompte pas l'outil déjà streamé
    def test_tool_use_not_counted_twice(self):
        s = StreamState()
        parse_event(tool_start(0, "Read"), s)
        parse_event(ev(type="assistant", message={"content": [
            {"type": "tool_use", "name": "Read"}]}), s)
        self.assertEqual(s.tool_uses, 1)

    def test_error_result_is_kept(self):
        s = StreamState()
        line = ev(type="result", subtype="error_during_execution", is_error=True)
        self.assertIsNone(parse_event(line, s))
        self.assertIsNotNone(s.result)
        self.assertTrue(s.result["is_error"])

    # Hypothèse : un événement sans session_id n'efface pas l'identifiant connu
    def test_missing_session_id_does_not_erase_it(self):
        s = StreamState()
        parse_event(ev(type="system", subtype="init"), s)
        parse_event(json.dumps({"type": "system", "subtype": "status"}), s)
        self.assertEqual(s.session_id, SID)

    # Hypothèse : un simple avertissement de quota n'est pas un blocage
    def test_rate_limit_warning_is_not_a_block(self):
        s = StreamState()
        parse_event(ev(type="rate_limit_event",
                       rate_limit_info={"status": "allowed_warning"}), s)
        self.assertIsNone(s.rate_limited)

    # Hypothèse : un événement incomplet est ignoré sans exception
    def test_incomplete_events_do_not_crash(self):
        lines = (
            ev(type="stream_event"),
            stream({}),
            stream({"type": "content_block_start"}),
            stream({"type": "content_block_delta"}),
            ev(type="rate_limit_event"),
        )
        for line in lines:
            with self.subTest(line=line):
                s = StreamState()
                self.assertIsNone(parse_event(line, s))
                self.assertEqual(s.tool_uses, 0)
                self.assertIsNone(s.rate_limited)


if __name__ == "__main__":
    unittest.main()
```

Je n'ai pas exécuté ces tests. Pour lancer les deux fichiers, depuis le dossier du projet :

```bash
python -m unittest -v test_poc_extra
python -m unittest discover -v
```

Avec `poc.py`, je pourrais vérifier les hypothèses et ajouter des cas propres à son implémentation. Deux comportements restent à définir avant de les tester : un `rejected` suivi d'un `allowed` doit-il lever le blocage ? Faut-il insérer un séparateur entre deux blocs de texte, par exemple avant et après un appel d'outil ?
