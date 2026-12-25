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
REASONS = set("""normal restart session policy retry abnormal other hello_timeout
                 heartbeat_timeout rate_limit capacity backpressure protocol""".split())
STATES = set("playing finished spectating away unconfirmed unavailable pre_hello".split())
FIELDS = {
    "ws.close": "socket_id close_reason board_state match_id pending_count hidden ack_age_ms ack_revision page_exit",
    "ws.reconnect": "socket_id previous_socket phase match_id ack_revision elapsed_ms",
}


def fetch(name, start, end):
    fields = ", ".join("span." + key for key in FIELDS[name].split())
    query = (f'{{ resource.service.name = "trace7" && name = "{name}" '
             f'&& span.trace7.synthetic = nil }} | select({fields})')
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


def search(name, start, end):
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
        yield from search(name, start, mid)
        yield from search(name, mid, end)
        return
    seen = set()
    for trace in traces:
        # Each selected root is its own trace. Older Tempo also returns spanSet.
        sets = trace.get("spanSets") or [trace.get("spanSet", {})]
        spans = [s for group in sets for s in group.get("spans", [])]
        span = spans[0] if spans else {}
        at = int(span.get("startTimeUnixNano") or trace["startTimeUnixNano"]) // 10**9
        trace_id = trace.get("traceID")
        if not start <= at < end or trace_id in seen:
            continue
        if trace_id:
            seen.add(trace_id)
        attrs = {}
        for item in span.get("attributes", []):
            key = item["key"].removeprefix("span.")
            value = item["value"]
            if key in FIELDS[name].split():
                attrs[key] = value.get("stringValue", value.get("intValue"))
        yield at, attrs


def valid(value, pattern):
    return value if isinstance(value, str) and re.fullmatch(pattern, value) else None


def socket_id(value):
    return valid(value, "[0-9a-f]{20}")


def number(value):
    return int(value) if re.fullmatch("[0-9]{1,19}", str(value)) else None


def outcome(close, links, mature):
    match = valid(close.get("match_id"), "[A-Za-z0-9_-]{24}")
    peer = socket_id(close.get("socket_id"))
    if not peer or not match:
        return "unknown", None
    seen = set()
    while peer in links:
        # A socket has one successor in this tab. Never guess across forks.
        if peer in seen or len(links[peer]) != 1:
            return "unknown", None
        seen.add(peer)
        peer, phases = next(iter(links[peer].items()))
        if not peer or peer in seen:
            return "unknown", None
        for event in phases:
            if event.get("phase") == "hello":
                continue
            board = valid(event.get("match_id"), "[A-Za-z0-9_-]{24}")
            if event.get("phase") != "board" or not board or number(event.get("ack_revision")) is None:
                return "unknown", None
            if board == match:
                before = number(close.get("ack_revision"))
                if before is not None and number(event.get("ack_revision")) < before:
                    return "unknown", None
                # The browser times the full interruption, even across retries.
                return "same_board", number(event.get("elapsed_ms"))
            # A later interruption after switching games is a separate episode.
            return ("reconnected_only" if mature else "unknown"), None
    if not mature:
        return "unknown", None
    return ("reconnected_only" if seen else "no_link"), None


def utc(seconds):
    return datetime.fromtimestamp(seconds, timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def summarize(start, end, through, now):
    if not 0 < start < end <= through <= now or through - start > 86400:
        raise ValueError()
    closes = {}
    for at, attrs in search("ws.close", start, end):
        key = socket_id(attrs.get("socket_id")) or object()
        closes.setdefault(key, (at, attrs))
    links = defaultdict(lambda: defaultdict(list))
    skipped = 0
    if any(c.get("board_state") == "playing" for _, c in closes.values()):
        for _, event in search("ws.reconnect", start - PRE_ROLL, through):
            old = socket_id(event.get("previous_socket"))
            if old:
                links[old][socket_id(event.get("socket_id"))].append(event)
            else:
                skipped += 1
    states = Counter()
    groups = defaultdict(Counter)
    for at, close in closes.values():
        state = close.get("board_state")
        states[state if state in STATES else "unknown"] += 1
        if state != "playing":
            continue
        reason = close.get("close_reason")
        leaving = number(close.get("page_exit")) == 1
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
    return {
        "start": utc(start), "end": utc(end), "observed_until": utc(through),
        "closes_by_state": states, "unlinked_reconnect_spans": skipped,
        "playing": [dict(minute=minute, reason=reason, page_exit=leaving, **counts)
                    for (minute, reason, leaving), counts in sorted(groups.items())],
    }


def timestamp(value):
    return int(datetime.strptime(value, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=timezone.utc).timestamp())


def main():
    args = argparse.ArgumentParser(description="Trace Seven recovery counts for UTC times YYYY-MM-DDTHH:MM:SSZ")
    args.add_argument("start", type=timestamp)
    args.add_argument("end", type=timestamp)
    args.add_argument("--through", type=timestamp, help="follow reconnects until this time (default up to 1h after end)")
    window = args.parse_args()
    now = int(time.time())
    through = window.through if window.through is not None else min(now, window.end + 3600, window.start + 86400)
    try:
        summary = summarize(window.start, window.end, through, now)
    except (OSError, http.client.HTTPException, ValueError, TypeError, KeyError, AttributeError):
        sys.exit("No report. Check the UTC range (up to one day), Tempo availability and search completeness.")
    print(json.dumps(summary, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
