"""Synthetic private trace joins. No network or production fixtures."""
from contextlib import redirect_stdout
from io import StringIO
import json
import unittest
from unittest.mock import patch
from urllib.parse import parse_qs, urlsplit

import socket_recovery as report
from test_socket_recovery import MATCH, START, trace


OTHER = "X" * 24
USER = "1" * 64


def event(i, at, **fields):
    return trace(at, f"{i:032x}", **fields)


def board(i, at, peer="a", revision=5, operation="move", phase="waiting", **fields):
    return event(i, at, socket_id=peer * 20, match_id=MATCH, match_revision=revision,
                 operation=operation, phase=phase, **fields)


def stale(i, at, peer="a", actual=5, request=4, op="move", **fields):
    return event(i, at, socket_id=peer * 20, user_id=USER, match_id=MATCH,
                 requested_branch=0, requested_revision=request, match_branch=0, match_revision=actual,
                 operation=op, outcome="rejected", rejection="stale_board", **fields)


def reconnect(i, at, old, new, phase="board", game=MATCH, revision=5, state="playing"):
    return event(i, at, previous_socket=old * 20, socket_id=new * 20, phase=phase, board_state=state,
                 match_id=game, ack_revision=revision, elapsed_ms=100)


def impact(pages, end=60, through=600, now=800):
    with patch.object(report, "fetch", lambda name, *_: {"traces": pages.get(name, [])}):
        return report.summarize(START, START + end, START + through, START + now, impact=True)["impact"]


class ImpactTests(unittest.TestCase):
    def test_browser_cause_grouping_and_exact_reply_links_without_exposing_private_keys(self):
        def browser(i, game=MATCH, route="match", line=17, source="decode"):
            return event(i, 30, source=source, route=route, match_id=game, error_type="TypeError",
                         **{"frame1.module": "a12b34c5d6e7", "frame1.line": line, "frame1.column": 9})

        commit = event(1, -1, operation="move", outcome="ok", write_result="committed", truncated=1)
        duplicate = browser(2)
        rows = impact({
            "ws.command": [
                commit,
                event(2, 29, operation="boardDecodeFailure", outcome="rejected", rejection="client_decode"),
                event(3, 29, operation="move", outcome="ok", write_result="replayed"),
                event(4, 29, operation="watch", outcome="rejected", rejection="table_unavailable"),
                event(5, 29, operation="answer", outcome="ok", write_result="committed"),
                event(7, 30, operation="move", outcome="ok", write_result="committed",
                      match_id=MATCH, delivery_failure=1),
                event(10, 31, operation="rewind", outcome="error", error_type="private", match_id=OTHER),
                event(11, 31, operation="move", outcome="rejected", rejection="private", match_lookup=OTHER),
            ],
            "browser.error": [browser(1), duplicate, duplicate, browser(3), browser(4, line=20),
                              browser(5, source="react"), browser(6, OTHER), browser(8, route="replay"),
                              browser(9, route="home"), browser(12, game="malformed")],
            "game.job": [event(20, 15, error_type="opponent")],
        })
        self.assertEqual(rows["games_with_signals"], 2)
        signals = rows["by_signal"]
        self.assertEqual(signals["committed_reply_error"], dict(events=1, games=1, game_causes=1))
        self.assertEqual(signals["match_browser_error"], dict(events=5, games=2, game_causes=4))
        self.assertEqual(signals["committed_delivery_error"]["games"], 1)
        self.assertEqual(signals["server_error"]["games"], 1)
        self.assertEqual(rows["unattributed"], dict(other_rejection=1, match_browser_error=1))
        self.assertEqual(rows["other_observations"], dict(
            verified_decode_notices=1, receipt_replays=1, other_command_rejected=1,
            sampled_commits=1, browser_outside_match=2, background_job_errors=1))
        self.assertFalse(rows["committed_boards"])
        for secret in [MATCH, OTHER, USER, "private", "a12b34c5d6e7", "malformed", commit["traceID"]]:
            self.assertNotIn(secret, json.dumps(rows))

    def test_stale_retries_group_both_commands_but_never_other_tabs_or_changed_requests(self):
        pages = {
            "ws.command": [
                stale(2, 8, op="rewind"), stale(1, 4), stale(2, 8, op="rewind"),
                stale(3, 9, "b"), stale(4, 10, "b"),
                stale(5, 11, "c"), stale(6, 12, "c", actual=6),
                stale(7, 16, "c", actual=7, request=6),
                stale(8, 20, ""), stale(9, 21, ""), stale(10, 102, "a"),
            ],
            "ws.board": [
                board(12, 7, "b", operation="watch", phase="current", ack_revision=5),
                board(13, 12, operation="watch", phase="current", ack_revision=6),
                board(14, 45, "b", operation="watch", phase="recovered", ack_revision=4),
                board(15, 64, "c", operation="watch", phase="recovered", ack_revision=6),
            ],
        }
        data = impact(pages, end=120)
        self.assertEqual(data["by_signal"]["stale_board"], dict(events=10, games=1, game_causes=1))
        episodes = data["stale_episodes"]
        self.assertEqual(episodes["no_observed_progress"],
                         dict(episodes=2, attempts=4, same_socket=1, within_5s=1, not_confirmed=1))
        self.assertEqual(episodes["server_changed"]["same_socket"], 1)
        self.assertEqual(episodes["single"]["not_confirmed"], 2)
        self.assertEqual(episodes["reporter_only_repeat"]["unknown"], 1)
        self.assertEqual(data["unattributed"]["invalid_ack"], 1)
        self.assertEqual(data["refresh_signals"], dict(current=2, recovered=1))
        self.assertFalse(data["committed_boards"])
        self.assertNotIn("a" * 20, json.dumps(data))
        self.assertNotIn(USER, json.dumps(data))

    def test_waiting_and_later_receipts_count_one_commit_even_across_restarts(self):
        pages = {
            "ws.board": [
                board(1, 10, elapsed_ms=5000), board(2, 14, phase="recovered", ack_revision=6, elapsed_ms=9000),
                board(3, 17, "a", 7, "answer", elapsed_ms=5000),
                board(4, 21, "a", 7, "answer", phase="closed", elapsed_ms=9000),
                board(5, 23, "b", 8, "rewind", phase="left", hidden=1, page_exit=1, elapsed_ms=200),
                board(6, 24, "b", 9, "watch", phase="current", ack_revision=9),
                board(7, -1, "d", elapsed_ms=5000),
                board(8, 15, "d", phase="recovered", ack_revision=5, elapsed_ms=21000),
                board(9, 60, "e", elapsed_ms=5000),
            ],
            "ws.reconnect": [reconnect(10, 300, "c", "d", revision=8, state="finished"),
                             reconnect(11, 20, "a", "c", "hello")],
        }
        early = impact(pages, through=100, now=100)
        self.assertFalse(early["follow_up_mature"])
        self.assertEqual(early["committed_boards"]["follow_up_pending"], 1)
        self.assertEqual(impact(pages, through=200, now=210)["committed_boards"]["follow_up_pending"], 1)
        self.assertEqual(impact(pages, through=200)["committed_boards"]["not_confirmed"], 1)
        late = impact(pages)
        self.assertTrue(late["follow_up_mature"])
        self.assertEqual(late["committed_boards"], dict(
            observed=3, waiting=2, closed=1, left=1, left_before_ack=1, hidden=1, page_exit=1,
            same_socket=1, over_5s_to_10s=1, reconnected=1, over_2m=1))
        self.assertEqual(late["by_signal"]["committed_board"]["events"], 3)

    def test_receipt_between_identical_requests_breaks_the_no_progress_streak(self):
        data = impact({
            "ws.command": [stale(1, 4), stale(2, 9)],
            "ws.board": [board(3, 5, operation="watch", phase="current", ack_revision=5)],
        })
        self.assertEqual(data["stale_episodes"], {"single": dict(
            episodes=2, attempts=2, same_socket=1, within_5s=1, not_confirmed=1)})

    def test_separate_stale_and_committed_observations_share_a_later_board_not_an_incident_count(self):
        pages = {
            "ws.command": [stale(1, 1), stale(2, 2), stale(3, 4, request=6, actual=7),
                           stale(4, 12, request=6, actual=7)],
            "ws.board": [board(5, 20, revision=8, elapsed_ms=5000),
                         board(6, 21, revision=9, elapsed_ms=5000)],
            "ws.reconnect": [reconnect(7, 30, "a", "b", revision=9)],
        }
        data = impact(pages)
        self.assertEqual(data["games_with_signals"], 1)
        self.assertEqual(data["by_signal"]["committed_board"], dict(games=1, game_causes=1, events=2))
        self.assertEqual(data["committed_boards"]["reconnected"], 2)
        self.assertEqual(data["stale_episodes"]["no_observed_progress"]["reconnected"], 2)
        self.assertEqual(data["games_by_outcome"], dict(commit_reconnected=1, no_observed_progress_reconnected=1))

    def test_reconnect_must_be_current_same_match_and_unambiguous(self):
        pages = {
            "ws.board": [board(i, 10, peer, elapsed_ms=5000) for i, peer in enumerate("abcdef", 1)],
            "ws.reconnect": [
                reconnect(21, 12, "a", "1", game=OTHER), reconnect(22, 15, "1", "2"),
                reconnect(23, 12, "b", "3", revision=4), reconnect(24, 12, "c", "4", state="spectating"),
                reconnect(25, 1, "d", "5"), reconnect(26, 10, "e", "6"),
                reconnect(27, 12, "e", "7"), reconnect(28, 15, "f", "8"),
            ],
            "ws.close": [
                event(30, 11, socket_id="a" * 20, match_id=MATCH, board_state="playing", close_reason="restart"),
                event(31, 11, socket_id="b" * 20, match_id=MATCH, board_state="playing", close_reason="normal"),
                event(32, 11, socket_id="f" * 20, match_id=MATCH, board_state="playing", close_reason="abnormal"),
                event(33, 12, socket_id="d" * 20, match_id=MATCH, board_state="playing",
                      close_reason="abnormal", page_exit=1),
            ],
        }
        data = impact(pages)
        self.assertEqual(data["by_signal"]["playing_interruption"]["events"], 1)
        outcomes = data["committed_boards"]
        self.assertEqual((outcomes["not_confirmed"], outcomes["unknown"], outcomes["reconnected"]), (4, 1, 1))
        self.assertEqual(outcomes["over_5s_to_10s"], 1)

    def test_cli_filters_synthetic_traffic_and_does_not_print_raw_search_data(self):
        args = ["socket_recovery.py", "--impact", report.utc(START), report.utc(START + 60)]
        with patch.object(report.http.client, "HTTPConnection") as connection, patch.object(report.sys, "argv", args), \
                patch.object(report.time, "time", return_value=START + 600), redirect_stdout(StringIO()) as output:
            response = connection.return_value.getresponse.return_value
            response.status = 200
            response.read.return_value = json.dumps({"traces": [stale(1, 1)]}).encode()
            report.main()
            data = output.getvalue()
            self.assertIn("impact", json.loads(data))
            for secret in [MATCH, USER, "a" * 20, f"{1:032x}"]:
                self.assertNotIn(secret, data)
            queries = [parse_qs(urlsplit(c.args[1]).query)["q"][0]
                       for c in connection.return_value.request.call_args_list]
            for name in report.FIELDS:
                query, = [q for q in queries if f'name = "{name}"' in q]
                self.assertIn("span.trace7.synthetic = nil", query)
                for forbidden in ("match_lookup", "message", "stacktrace", "resource.service.version"):
                    self.assertNotIn(forbidden, query)
            response.read.return_value = b'{"error":"private"}'
            with self.assertRaises(SystemExit) as failure:
                report.main()
            self.assertNotIn("private", str(failure.exception))


if __name__ == "__main__":
    unittest.main()
