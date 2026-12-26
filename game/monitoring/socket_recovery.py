"""Run on the mini. Only aggregate counts and UTC windows leave this process."""

import argparse
from collections import Counter, defaultdict
from datetime import datetime, timezone
import http.client
import json
import re
import sys
import time
from urllib.parse import urlencode


LIMIT = 500
PRE_ROLL = 90  # A browser can reconnect before the old server notices a lost socket.
FOLLOW_UP = 120
DELIVERY_GRACE = 90
BURST_GAP = 90
SECOND = 10**9
PLAY = {"move", "rewind", "answer"}
REASONS = set("""normal restart session policy retry abnormal other hello_timeout
                 heartbeat_timeout rate_limit capacity backpressure protocol""".split())
STATES = set("playing finished spectating away unconfirmed unavailable pre_hello".split())
FIELDS = {
    "ws.close": "socket_id close_reason board_state match_id pending_count hidden ack_age_ms ack_revision page_exit",
    "ws.reconnect": "socket_id previous_socket phase board_state match_id ack_revision elapsed_ms",
    "ws.board": "socket_id match_id operation phase match_revision ack_revision elapsed_ms hidden page_exit",
    "ws.command": ("operation outcome rejection error_type write_result delivery_failure "
                   "match_id user_id socket_id match_revision match_branch requested_revision requested_branch"),
    "browser.error": "match_id source route error_type frame1.module frame1.line frame1.column",
    "game.job": "error_type",
}


def fetch(name, start, end):
    fields = ", ".join("span." + key for key in FIELDS[name].split())
    condition = " && status = error" if name == "game.job" else ""
    query = (f'{{ resource.service.name = "trace7" && name = "{name}" '
             f'&& span.trace7.synthetic = nil{condition} }} | select({fields})')
    params = urlencode(dict(q=query, start=start, end=end, limit=LIMIT))
    # Fixed cluster address, no proxy, redirect following, credentials or listener.
    conn = http.client.HTTPConnection("10.43.182.154", 3200, timeout=15)
    try:
        conn.request("GET", "/api/search?" + params, headers={"Accept": "application/json"})
        reply = conn.getresponse()
        if reply.status != 200:
            raise ValueError()
        maximum = 4 * 1024 * 1024
        body = reply.read(maximum + 1)
        if len(body) > maximum:
            raise ValueError()
        return json.loads(body)
    finally:
        conn.close()


def records(name, start, end):
    """Half-open windows, including across recursively split Tempo search pages."""
    result = fetch(name, start, end)
    traces = result.get("traces", [])
    metrics = result.get("metrics", {})
    if result.get("error") or not isinstance(traces, list) or not ("traces" in result or "metrics" in result):
        raise ValueError()
    if (len(traces) >= LIMIT or "partial" in str(result.get("status", "")).lower()
            or int(metrics.get("completedJobs", 0)) < int(metrics.get("totalJobs", 0))):
        if end - start <= 1:
            raise ValueError()
        mid = (start + end) // 2
        yield from records(name, start, mid)
        yield from records(name, mid, end)
        return
    seen = set()
    for trace in traces:
        # One span of each selected name per trace. A linked browser report
        # shares its command's trace but has its own timestamp.
        sets = trace.get("spanSets") or [trace.get("spanSet", {})]
        spans = [s for group in sets for s in group.get("spans", [])]
        span = spans[0] if spans else {}
        at = int(span.get("startTimeUnixNano") or trace["startTimeUnixNano"])
        trace_id = trace.get("traceID")
        if not start * SECOND <= at < end * SECOND or trace_id in seen:
            continue
        if trace_id:
            seen.add(trace_id)
        attrs = {}
        for item in span.get("attributes", []):
            key = item["key"].removeprefix("span.")
            value = item["value"]
            if key in FIELDS[name].split():
                attrs[key] = value.get("stringValue", value.get("intValue"))
        yield at, valid(trace_id, "[0-9a-f]{32}"), attrs


def search(name, start, end):
    for at, _, attrs in records(name, start, end):
        yield at // SECOND, attrs


def valid(value, pattern):
    return value if isinstance(value, str) and re.fullmatch(pattern, value) else None


def socket_id(value):
    return valid(value, "[0-9a-f]{20}")


def number(value):
    return int(value) if re.fullmatch("[0-9]{1,19}", str(value)) else None


def match_id(event):
    return valid(event.get("match_id"), "[A-Za-z0-9_-]{24}")


def replacement(peer, links):
    """Stop at the first board, including a different destination."""
    seen = set()
    while peer in links:
        # A socket has one successor in this tab. Never guess across forks.
        if peer in seen or len(links[peer]) != 1:
            return "unknown", None
        seen.add(peer)
        peer, phases = next(iter(links[peer].items()))
        if not peer or peer in seen:
            return "unknown", None
        boards = [e for e in phases if e.get("phase") != "hello"]
        if len(boards) > 1:
            return "unknown", None
        if boards:
            event = boards[0]
            if event.get("phase") != "board" or not match_id(event) or number(event.get("ack_revision")) is None:
                return "unknown", None
            return "reconnected_only", event
    return ("reconnected_only" if seen else "no_link"), None


def outcome(close, links, mature):
    match = match_id(close)
    peer = socket_id(close.get("socket_id"))
    if not peer or not match:
        return "unknown", None
    status, board = replacement(peer, links)
    if board and match_id(board) == match:
        before = number(close.get("ack_revision"))
        if before is not None and number(board.get("ack_revision")) < before:
            return "unknown", None
        # The browser times the full interruption, even across retries.
        return "same_board", number(board.get("elapsed_ms"))
    return (status if mature else "unknown"), None


def utc(seconds):
    return datetime.fromtimestamp(seconds, timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def receipt_band(ms):
    if ms <= 5000:
        return "within_5s"
    if ms <= 10000:
        return "over_5s_to_10s"
    return "over_10s_to_2m" if ms <= 120000 else "over_2m"


class Impact:
    """Private join keys never become output fields, examples or metric labels."""

    def __init__(self, start, end, through, now, links):
        self.start = start * SECOND
        self.end = end * SECOND
        self.mature = (min(through, now - DELIVERY_GRACE) - FOLLOW_UP) * SECOND
        self.links = links
        self.causes = defaultdict(Counter)
        self.unattributed = Counter()
        self.other = Counter()
        self.receipts = defaultdict(list)
        self.stale = defaultdict(list)
        self.boards = defaultdict(list)
        self.outcomes = defaultdict(set)
        self.summary = {
            "sampled": True, "follow_up_mature": self.end <= self.mature,
            "unattributed": self.unattributed, "other_observations": self.other,
            "stale_episodes": defaultdict(Counter), "committed_boards": Counter(),
            "refresh_signals": Counter(),
        }

    def count(self, cause, game, signature=None):
        if game:
            self.causes[cause][game, signature] += 1
        else:
            self.unattributed[cause] += 1

    def commands(self, start, end):
        # A promoted reply and its browser error share exactly one trace ID.
        # A boardDecodeFailure notice by itself can also be a read-only watch.
        parents = {}
        for at, key, event in records("ws.command", start - PRE_ROLL, end):
            if key:
                parents[key] = event
            if at < self.start:
                continue
            op, result = event.get("operation"), event.get("outcome")
            game, reason = match_id(event), event.get("rejection")
            if op == "boardDecodeFailure" and reason == "client_decode":
                self.other["verified_decode_notices"] += 1
                if game:
                    self.outcomes["decode_notice"].add(game)
            elif op not in PLAY:
                if result in ("error", "rejected", "disconnected"):
                    self.other["other_command_" + result] += 1
            elif result == "rejected" and reason == "stale_board":
                self.count("stale_board", game)
                peer = socket_id(event.get("socket_id"))
                user = valid(event.get("user_id"), "[0-9a-f]{64}")
                if game and (peer or user):
                    self.stale[game, peer, user].append((at, event))
                else:
                    self.other["stale_without_episode_key"] += 1
            elif event.get("write_result") == "committed" and number(event.get("delivery_failure")) == 1:
                self.count("committed_delivery_error", game, op)
            elif result == "error":
                self.count("server_error", game, (op, event.get("error_type")))
            elif result == "rejected":
                self.count("other_rejection", game, (op, reason))
            elif result == "disconnected":
                self.count("disconnected_command", game, op)
            elif event.get("write_result") == "replayed":
                self.other["receipt_replays"] += 1
            elif event.get("write_result") == "committed":
                # Ordinary successes deliberately carry no match or user.
                self.other["sampled_commits"] += 1
        for _, key, fault in records("browser.error", start, end):
            if fault.get("route") != "match":
                self.other["browser_outside_match"] += 1
                continue
            source, game = fault.get("source"), match_id(fault)
            parent = parents.get(key, {})
            cause = "match_browser_error"
            if (source in ("decode", "reply") and parent.get("operation") in PLAY
                    and parent.get("write_result") == "committed" and parent.get("outcome") == "ok"
                    and match_id(parent) in (None, game)):
                # Evidence about the reply, not a claim that a push was lost.
                cause = "committed_reply_error"
            # Group by a bounded private location, never by a timestamp,
            # client message, unverified match_lookup or code location in output.
            self.count(cause, game, (source, fault.get("error_type"), fault.get("frame1.module"),
                                     number(fault.get("frame1.line")), number(fault.get("frame1.column"))))
        self.other["background_job_errors"] = sum(1 for _ in records("game.job", start, end))

    def board_events(self, start, through):
        for at, _, event in records("ws.board", start - PRE_ROLL, through):
            game, peer = match_id(event), socket_id(event.get("socket_id"))
            op, phase = event.get("operation"), event.get("phase")
            rev, ack = number(event.get("match_revision")), number(event.get("ack_revision"))
            if not game or not peer or rev is None or (op not in PLAY and op != "watch") or phase not in (
                    "waiting", "closed", "left", "recovered", "current"):
                if self.start <= at < self.end:
                    self.unattributed["board"] += 1
                continue
            if phase in ("current", "recovered"):
                if ack is None or ack < rev or phase == "current" and op != "watch":
                    if self.start <= at < self.end:
                        self.unattributed["invalid_ack"] += 1
                    continue
                self.receipts[game, peer].append((at, ack))
            if op in PLAY:
                self.boards[game, peer, op, rev].append((at, event))
            elif self.start <= at < self.end:
                self.summary["refresh_signals"][phase] += 1

    def receipt_after(self, game, peer, rev, since):
        if not peer or rev is None:
            return None
        return min((at for at, ack in self.receipts[game, peer] if at >= since and ack >= rev), default=None)

    def recovery(self, counts, game, peer, rev, since, observed):
        """Only positive, same-tab evidence of a sufficiently recent revision."""
        status = "unknown"
        if peer and rev is not None:
            receipt = self.receipt_after(game, peer, rev, since)
            candidates = [(receipt, "same_socket")] if receipt is not None else []
            status, board = replacement(peer, self.links)
            if (board and match_id(board) == game and board.get("board_state") in ("playing", "finished")
                    and board["_at"] >= since and number(board["ack_revision"]) >= rev):
                candidates.append((board["_at"], "reconnected"))
            if candidates:
                at, kind = min(candidates)
                counts[receipt_band((at - since) // 10**6)] += 1
                return kind
        if status == "unknown":
            return "unknown"
        return "not_confirmed" if observed <= self.mature else "follow_up_pending"

    def committed(self):
        counts = self.summary["committed_boards"]
        for (game, peer, op, rev), events in self.boards.items():
            events.sort(key=lambda item: item[0])
            first, initial = events[0]
            if not self.start <= first < self.end:
                continue
            # A late ack may be the only event if the waiting trace was lost.
            self.count("committed_board", game, op)
            counts["observed"] += 1
            phases = {e["phase"] for _, e in events}
            for phase in ("waiting", "closed", "left"):
                counts[phase] += int(phase in phases)
            counts["hidden"] += int(number(initial.get("hidden")) == 1)
            counts["page_exit"] += int(any(number(e.get("page_exit")) == 1 for _, e in events))
            elapsed = number(initial.get("elapsed_ms"))
            if "left" in phases:
                # Navigation ends this observation, even if this tab later returns.
                status = "left_before_ack"
            elif elapsed is None:
                status = "unknown"
            else:
                status = self.recovery(counts, game, peer, rev, first - elapsed * 10**6, first)
            counts[status] += 1
            self.outcomes["commit_" + status].add(game)

    def bursts(self):
        for (game, peer, _), attempts in self.stale.items():
            attempts.sort(key=lambda item: item[0])
            episodes = []
            for at, event in attempts:
                position = tuple(number(event.get(k)) for k in
                                 ("requested_revision", "requested_branch", "match_revision", "match_branch"))
                repeat = False
                if episodes:
                    previous, prior = episodes[-1][-1]
                    # A confirmed refresh between attempts interrupts the
                    # streak, even if another stale command follows it.
                    receipt = self.receipt_after(game, peer, prior[2], previous)
                    repeat = (at - previous <= BURST_GAP * SECOND and prior[:2] == position[:2]
                              and None not in position[:2] and (receipt is None or receipt >= at))
                if not repeat:
                    episodes.append([])
                episodes[-1].append((at, position))
            for episode in episodes:
                last, position = episode[-1]
                if len(episode) == 1:
                    kind = "single"
                elif not peer:
                    kind = "reporter_only_repeat"
                elif any(None in pos for _, pos in episode):
                    kind = "unknown_position"
                elif len({pos for _, pos in episode}) == 1:
                    kind = "no_observed_progress"
                else:
                    kind = "server_changed"
                counts = self.summary["stale_episodes"][kind]
                counts["episodes"] += 1
                counts["attempts"] += len(episode)
                status = self.recovery(counts, game, peer, position[2], last, last)
                counts[status] += 1
                self.outcomes[kind + "_" + status].add(game)

    def report(self):
        self.committed()
        self.bursts()
        self.summary["games_with_signals"] = len({g for rows in self.causes.values() for g, _ in rows})
        self.summary["games_by_outcome"] = {status: len(games) for status, games in self.outcomes.items()}
        self.summary["by_signal"] = {
            cause: dict(events=sum(rows.values()), games=len({g for g, _ in rows}), game_causes=len(rows))
            for cause, rows in self.causes.items()
        }
        return self.summary


def summarize(start, end, through, now, impact=False):
    if not 0 < start < end <= through <= now or through - start > 86400:
        raise ValueError()
    closes = {}
    for at, attrs in search("ws.close", start, end):
        key = socket_id(attrs.get("socket_id")) or object()
        closes.setdefault(key, (at, attrs))
    links = defaultdict(lambda: defaultdict(list))
    skipped = 0
    if impact or any(c.get("board_state") == "playing" for _, c in closes.values()):
        for at, _, event in records("ws.reconnect", start - PRE_ROLL, through):
            old = socket_id(event.get("previous_socket"))
            if old:
                event["_at"] = at
                links[old][socket_id(event.get("socket_id"))].append(event)
            else:
                skipped += 1
    states = Counter()
    groups = defaultdict(Counter)
    observations = Impact(start, end, through, now, links) if impact else None
    for at, close in closes.values():
        state = close.get("board_state")
        states[state if state in STATES else "unknown"] += 1
        if state != "playing":
            continue
        reason = close.get("close_reason")
        leaving = number(close.get("page_exit")) == 1
        if observations and not leaving and reason in REASONS and reason not in ("normal", "restart"):
            observations.count("playing_interruption", match_id(close), reason)
        counts = groups[utc(at - at % 60), reason if reason in REASONS else "unknown", leaving]
        status, delay = outcome(close, links, at + FOLLOW_UP <= min(through, now - DELIVERY_GRACE))
        counts[status] += 1
        if delay is not None:
            counts["within_10s" if delay <= 10000 else "over_10s"] += 1
        if number(close.get("pending_count")):
            counts["with_pending"] += 1
        if number(close.get("hidden")) == 1:
            counts["hidden"] += 1
        elif number(close.get("hidden")) == 0:
            age = number(close.get("ack_age_ms"))
            if age is not None and age <= 60000:
                counts["recent_visible"] += 1
    result = {
        "start": utc(start), "end": utc(end), "observed_until": utc(through),
        "closes_by_state": states, "unlinked_reconnect_spans": skipped,
        "playing": [dict(minute=minute, reason=reason, page_exit=leaving, **counts)
                    for (minute, reason, leaving), counts in sorted(groups.items())],
    }
    if observations:
        observations.commands(start, end)
        observations.board_events(start, through)
        result["impact"] = observations.report()
    return result


def timestamp(value):
    return int(datetime.strptime(value, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=timezone.utc).timestamp())


def main():
    args = argparse.ArgumentParser(description="Trace Seven recovery counts for UTC times YYYY-MM-DDTHH:MM:SSZ")
    args.add_argument("start", type=timestamp)
    args.add_argument("end", type=timestamp)
    args.add_argument("--impact", action="store_true", help="group gameplay evidence privately by game and cause")
    args.add_argument("--through", type=timestamp, help="follow reconnects until this time (default up to 1h after end)")
    window = args.parse_args()
    now = int(time.time())
    through = window.through if window.through is not None else min(now, window.end + 3600, window.start + 86400)
    try:
        summary = summarize(window.start, window.end, through, now, window.impact)
    except (OSError, http.client.HTTPException, ValueError, TypeError, KeyError, AttributeError,
            OverflowError, RecursionError):
        sys.exit("No report. Check the UTC range (up to one day), Tempo availability and search completeness.")
    print(json.dumps(summary, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
