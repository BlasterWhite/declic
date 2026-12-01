"""Tests du parseur stream-json (lignes réelles de `claude -p`, abrégées)."""
import json
import unittest

from poc import StreamState, parse_event

SID = "8acae748-3b70-4600-ac10-5eb7a6c09931"


def ev(**kw):
    return json.dumps({"session_id": SID, **kw})


class ParseEventTest(unittest.TestCase):
    def test_text_deltas_and_session(self):
        s = StreamState()
        lines = [
            ev(type="system", subtype="init", tools=[]),
            ev(type="stream_event", event={"type": "content_block_start", "index": 0,
                                           "content_block": {"type": "text", "text": ""}}),
            ev(type="stream_event", event={"type": "content_block_delta", "index": 0,
                                           "delta": {"type": "text_delta", "text": "B. "}}),
            ev(type="stream_event", event={"type": "content_block_delta", "index": 0,
                                           "delta": {"type": "text_delta", "text": "Réseau"}}),
            ev(type="assistant", message={"content": [{"type": "text", "text": "B. Réseau"}]}),
            ev(type="result", subtype="success", is_error=False, result="B. Réseau",
               duration_api_ms=900),
        ]
        out = [f for f in (parse_event(l, s) for l in lines) if f]
        self.assertEqual(out, ["B. ", "Réseau"])  # le message `assistant` complet n'est pas ré-affiché
        self.assertEqual(s.session_id, SID)
        self.assertEqual(s.result["duration_api_ms"], 900)

    def test_tool_use_counted(self):
        s = StreamState()
        parse_event(ev(type="stream_event", event={"type": "content_block_start", "index": 0,
                                                   "content_block": {"type": "tool_use", "name": "Read"}}), s)
        self.assertEqual(s.tool_uses, 1)

    def test_rate_limit(self):
        s = StreamState()
        parse_event(ev(type="rate_limit_event", rate_limit_info={"status": "allowed"}), s)
        self.assertIsNone(s.rate_limited)
        parse_event(ev(type="rate_limit_event", rate_limit_info={"status": "rejected"}), s)
        self.assertEqual(s.rate_limited, "rejected")

    def test_garbage_ignored(self):
        s = StreamState()
        self.assertIsNone(parse_event("", s))
        self.assertIsNone(parse_event("not json", s))


if __name__ == "__main__":
    unittest.main()
