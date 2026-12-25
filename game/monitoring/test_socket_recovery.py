"""Synthetic Tempo responses only. Never contact the mini in tests."""
import json
import unittest
from unittest.mock import patch
from urllib.parse import parse_qs, urlsplit

import socket_recovery as report


MATCH = "M" * 24
START = 1_800_000_000


def trace(at, key, **attrs):
    attributes = [
        {"key": "span." + k, "value": {"intValue" if isinstance(v, int) else "stringValue": str(v)}}
        for k, v in attrs.items()
    ]
    return {"traceID": key, "startTimeUnixNano": str((START + at) * 10**9),
            "spanSets": [{"spans": [{"attributes": attributes}]}]}


def close(peer, at=0, reason="abnormal", state="playing", match=MATCH):
    return trace(at, peer, socket_id=peer * 20, close_reason=reason, board_state=state,
                 match_id=match, pending_count=1)


def link(old, new, phase="hello", at=2, **attrs):
    return trace(at, old + new + phase, previous_socket=old * 20, socket_id=new * 20,
                 phase=phase, **attrs)


def summarize(closes, links, until=600, now=800):
    pages = {"ws.close": closes, "ws.reconnect": links}
    with patch.object(report, "fetch", lambda name, start, end: {"traces": pages[name]}):
        return report.summarize(START, START + 60, START + until, START + now)


class RecoveryTests(unittest.TestCase):
    def test_overlapping_releases_duplicate_delivery_and_early_browser_reconnect(self):
        closed = close("a", reason="restart")
        board = link("a", "b", "board", -35, match_id=MATCH, ack_revision=0, elapsed_ms=1800)
        board["spanSet"] = board.pop("spanSets")[0]
        board["rootTraceName"] = "private"
        with patch.object(report.http.client, "HTTPConnection") as connection:
            response = connection.return_value.getresponse.return_value
            response.status = 200
            response.read.side_effect = [json.dumps({"traces": [t, t]}).encode() for t in (closed, board)]
            data = report.summarize(START, START + 60, START + 600, START + 800)
            for call in connection.return_value.request.call_args_list:
                method, path = call.args
                self.assertEqual((method, urlsplit(path).path), ("GET", "/api/search"))
                params = parse_qs(urlsplit(path).query)
                query, = params["q"]
                self.assertIn('resource.service.name = "trace7"', query)
                self.assertIn("span.trace7.synthetic = nil", query)
                self.assertIn("select(", query)
                self.assertNotIn("service.version", query)
                self.assertEqual(int(params["limit"][0]), report.LIMIT)
            self.assertEqual(int(params["start"][0]), START - report.PRE_ROLL)
        self.assertEqual(data["playing"], [dict(minute=report.utc(START), reason="restart", page_exit=False,
                                                same_board=1, within_10s=1, with_pending=1)])
        for private in (MATCH, "private", "a" * 20, "b" * 20):
            self.assertNotIn(private, json.dumps(data))

    def test_recovery_through_second_socket_and_late_return(self):
        links = [link("b", "c", "board", 300, match_id=MATCH, ack_revision=9, elapsed_ms=300000),
                 link("a", "b", elapsed_ms=1200),
                 link("d", "e", "board", 360, match_id=MATCH, ack_revision=11, elapsed_ms=359000)]
        closes = [close("a"), close("d")]
        self.assertEqual(summarize(closes, links, until=200)["playing"][0]["reconnected_only"], 1)
        row, = summarize(closes, links)["playing"]
        self.assertEqual((row["same_board"], row["over_10s"]), (2, 2))
        self.assertNotIn("within_10s", row)

    def test_recovery_requires_a_current_board_and_stops_at_a_different_game(self):
        closes = [trace(0, peer, socket_id=peer * 20, close_reason="abnormal", board_state="playing",
                        match_id=MATCH, ack_revision=5, hidden=hidden, ack_age_ms=age)
                  for peer, hidden, age in [("a", 1, 200), ("c", 0, 5000), ("f", 0, 65000)]]
        links = [link("a", "b", "board", match_id=MATCH, ack_revision=4),
                 link("c", "d", "board", match_id="Z" * 24, ack_revision=7),
                 link("d", "e", "board", match_id=MATCH, ack_revision=7)]
        row, = summarize(closes, links)["playing"]
        self.assertEqual((row["hidden"], row["recent_visible"]), (1, 1))
        self.assertEqual((row["unknown"], row["no_link"], row["reconnected_only"]), (1, 1, 1))
        self.assertNotIn("same_board", row)

    def test_page_exit_is_distinct_from_visibility_or_missing_followup(self):
        leave = trace(0, "a", socket_id="a" * 20, close_reason="abnormal", board_state="playing",
                      match_id=MATCH, page_exit=1, hidden=1)
        other, exit_row = summarize([leave, close("b")], [])["playing"]
        self.assertFalse(other["page_exit"])
        self.assertTrue(exit_row["page_exit"])
        self.assertEqual(exit_row["no_link"], 1)

    def test_insufficient_time_or_incomplete_evidence_is_unknown(self):
        closes = [close("a"), close("b"), close("c"), close("d"), close("e", match=""),
                  close("f", state="finished"), close("1", state="private"), close("2")]
        links = [link("a", "3"), link("b", "4", "board", match_id="X" * 24, ack_revision=3),
                 link("c", "5", "board", match_id=MATCH), link("d", "6", "board", ack_revision=4),
                 link("7", "8", "board", match_id=MATCH, ack_revision=9)]
        data = summarize(closes, links)
        self.assertEqual(data["closes_by_state"], {"playing": 6, "finished": 1, "unknown": 1})
        row, = data["playing"]
        self.assertEqual((row["reconnected_only"], row["no_link"], row["unknown"]), (2, 1, 3))
        self.assertEqual(summarize(closes, links, until=200, now=200)["playing"][0]["unknown"], 6)

    def test_forks_cycles_and_invalid_labels_do_not_create_false_recoveries(self):
        closes = [close("a", reason="private"), close("c", reason="private")]
        links = [link("a", "b"), link("b", "a"), link("c", "d"),
                 link("c", "e", "board", match_id=MATCH, ack_revision=8)]
        row, = summarize(closes, links)["playing"]
        self.assertEqual((row["reason"], row["unknown"]), ("unknown", 2))

    def test_redirect_neither_followed_nor_printed(self):
        args = ["socket_recovery.py", report.utc(START), report.utc(START + 60)]
        with patch.object(report.http.client, "HTTPConnection") as connection, \
                patch.object(report.sys, "argv", args), patch.object(report.time, "time", return_value=START + 600):
            response = connection.return_value.getresponse.return_value
            response.status = 302
            response.reason = "private"
            with self.assertRaises(SystemExit) as failure:
                report.main()
            self.assertNotIn("private", str(failure.exception))
            connection.assert_called_once_with("10.43.182.154", 3200, timeout=15)
            connection.return_value.request.assert_called_once()
            response.read.assert_not_called()

    def test_split_saturated_search_and_reject_incomplete_results(self):
        first, boundary = close("a"), close("b", at=30)
        with patch.object(report, "LIMIT", 2), patch.object(report, "fetch") as fetch:
            fetch.side_effect = [{"traces": [first, boundary]}, {"traces": [first]},
                                 {"traces": [boundary]}, {"metrics": {"totalJobs": 2, "completedJobs": 1}}]
            self.assertEqual(len(list(report.search("ws.close", START, START + 60))), 2)
            with self.assertRaises(ValueError):
                list(report.search("ws.close", START, START + 1))


if __name__ == "__main__":
    unittest.main()
