#!/usr/bin/env python3
"""Export legacy matches for the offline checks in rust/archive/README.md.

    python3 -B maintenance/export-replays.py --psql /path/to/psql /private/new-dir

Use a read-only account on an authorized snapshot. Connection settings come
from the executable or libpq environment. Set ARCHIVE_SNAPSHOT to the new
directory and MANIFEST to its "manifest" file. Add --audit for the native
rules replay test, which also needs the deal, seat roles and scenario setup.
This mode keeps the original match ID inside the private header to verify
the recorded wire scope. Manifest entries and progress use ordinals only.

Each batch reads headers and all retained branches in a single statement.
The inventory and separate batches do not share a long-lived transaction.
Use a stationary copy for a database-wide point in time. Even minimal files
contain private cards and decisions. Keep them local and delete after use.
Only a completed export has a manifest. Discard incomplete directories.
"""

import argparse
import base64
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time


def query(psql, sql):
    # Never log SQL, psql diagnostics or returned values. All three can
    # contain private data. One session avoids reconnecting for every page.
    psql.stdin.write(f"BEGIN READ ONLY;\n{sql};\nCOMMIT;\n\\echo .\n")
    psql.stdin.flush()
    for line in psql.stdout:
        if line == ".\n":
            return
        yield line.rstrip("\n")
    raise RuntimeError("interrupted query")


def key(value):
    # Inventory identifiers only travel in memory and on psql's stdin.
    if not re.fullmatch("[0-9a-f]+", value):
        raise ValueError("invalid inventory")
    return f"convert_from(decode('{value}', 'hex'), 'UTF8')"


def inventory(psql):
    ids = []
    while True:
        after = f"WHERE id > {key(ids[-1])}" if ids else ""
        page = list(query(psql, f"""
            SELECT encode(convert_to(id, 'UTF8'), 'hex') FROM public.matches
            {after} ORDER BY id LIMIT 256"""))
        ids.extend(page)
        if len(page) < 256:
            return ids


def seat(side):
    # The native Match decoder requires owner and name. Only preserve the
    # distinction between a human and AI. Omit deck names and account data.
    return f"""'{side}', json_build_object(
        'name', '{side}', 'owner', CASE WHEN {side}_ai THEN 'AI' ELSE '{side}' END,
        'account', false, 'deck', json_build_object(
            'side', '{side}', 'format', d#>'{{seats,{side},deck,format}}',
            'identity', d#>'{{seats,{side},deck,identity}}', 'cards', d#>'{{seats,{side},deck,cards}}'))"""


def batch(ids, audit):
    fields = "head winner replayExpired"
    extra = joins = projection = ""
    if audit:
        fields += (" seed at branch revision version level cardPoolVersion reason playbackOnly"
                   " lesson chapter setup mission fullGame campaign heist heistSeed puzzle")
        joins = """
          LEFT JOIN public.puzzle_snapshots ps ON ps.match_id=m.id
          LEFT JOIN public.puzzle_catalog pc ON pc.id=m.puzzle_id"""
        projection = """, m.c='AI' AS corp_ai, m.r='AI' AS runner_ai,
          coalesce(ps.definition,pc.definition) AS puzzle, ps.match_id IS NOT NULL AS community"""
        extra = f""",
          'id', id, 'room', CASE WHEN d->>'room' IS NOT NULL THEN 'room' END,
          'puzzleDefinition', puzzle, 'puzzleAuthor', CASE WHEN community THEN 'author' END,
          'seats', json_build_object({seat('corp')}, {seat('runner')})"""
    header = ", ".join(f"'{k}', d->'{k}'" for k in fields.split())
    # Keep original deck key order (json, not jsonb). Encode both variable
    # fields so neither user text nor arbitrary frame bytes can delimit rows.
    return f"""
        WITH selected AS MATERIALIZED (
          SELECT n, m.id, m.data::json AS d {projection}
          FROM unnest(ARRAY[{','.join(map(key, ids))}]) WITH ORDINALITY AS ids(id,n)
          JOIN public.matches m USING(id) {joins}
        ), metadata AS MATERIALIZED (
          SELECT n, id, json_build_object({header}{extra})::text AS h FROM selected
        )
        SELECT n, CASE WHEN s.rev IS NULL OR s.rev=0 THEN
                 replace(encode(convert_to(h,'UTF8'),'base64'),chr(10),'') END,
               s.rev, s.parent, coalesce(s.side,'-'),
               replace(encode(s.frame,'base64'),chr(10),'')
        FROM metadata m
        LEFT JOIN LATERAL (
          SELECT rev, parent, side, frame FROM public.steps
          WHERE id=m.id AND octet_length(frame)>0 ORDER BY rev OFFSET 0
        ) AS s ON TRUE
        ORDER BY n, s.rev"""


def write_batch(rows, directory, offset, count):
    row = next(rows, "").split("|")
    frames = 0
    for slot in range(1, count + 1):
        if row[0] != str(slot) or not row[1]:
            raise ValueError("missing match or opening")
        meta = json.loads(base64.b64decode(row[1], validate=True))
        ordinal = f"{offset + slot - 1:05}"
        if not row[2] and not (meta["head"] == -1 and meta.get("replayExpired") is True):
            raise ValueError("unexpected empty history")
        with (directory / f"{ordinal}.play").open("x", encoding="ascii") as out:
            print(json.dumps({k: v for k, v in meta.items() if v is not None}), file=out)
            while row[0] == str(slot):
                _, _, rev, parent, side, frame = row
                if rev:
                    if not frame or side not in ("-", "corp", "runner"):
                        raise ValueError("invalid step")
                    print(int(rev), int(parent), side, frame, sep="\t", file=out)
                    frames += 1
                row = next(rows, "").split("|")
    if row != [""]:
        raise ValueError("unexpected rows")
    return frames


def export(args):
    directory = args.directory.resolve()
    if any((parent / ".git").exists() for parent in directory.parents):
        raise ValueError("output inside checkout")
    os.umask(0o077)
    directory.mkdir(mode=0o700)
    with subprocess.Popen(
        [args.psql, "-XqAt", "-v", "ON_ERROR_STOP=1", "-F", "|", "-P", "pager=off"],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
        text=True, encoding="ascii",
    ) as psql:
        psql.stdin.write(
            "SET default_transaction_read_only=on;\nSET search_path=pg_catalog;\n"
            "SET statement_timeout='60s';\nSET lock_timeout='1s';\n"
            "SET max_parallel_workers_per_gather=0;\n"
        )
        ids = inventory(psql)
        frames = 0
        for offset in range(0, len(ids), 32):
            page = ids[offset:offset + 32]
            frames += write_batch(query(psql, batch(page, args.audit)), directory, offset, len(page))
            print(f"{offset + len(page)}/{len(ids)} entries, {frames} frames", flush=True)
            time.sleep(0.05)
        psql.stdin.close()
        if psql.wait() or not ids:
            raise RuntimeError("empty or incomplete export")
    with (directory / "manifest.tmp").open("x", encoding="ascii") as out:
        for i in range(len(ids)):
            print(f"{i:05}", file=out)
    (directory / "manifest.tmp").rename(directory / "manifest")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--psql", required=True, help="psql executable or compatible wrapper")
    parser.add_argument("--audit", action="store_true", help="include native rules audit headers")
    parser.add_argument("directory", type=Path, help="new directory outside any checkout")
    try:
        export(parser.parse_args())
    except Exception:
        sys.exit("Export failed. Check the new private path, read access and legacy schema.")
