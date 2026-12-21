"""Read absolute training rounds after E983, including the E978/E985 boundary.

Use table(start, rounds) from a new study, pin the output and expanded
workloads before training. No evaluation openings or saved checkpoints.
"""
import json
from pathlib import Path
import subprocess

import credit_registration as old
import tempo_registration as tempo

FIRST = tempo.START + tempo.ROUNDS
BOUNDARY = old.START + old.ROUNDS


def _new(start, count):
    script = Path(__file__).with_name('offline') / 'diverse_rotation.ts'
    run = subprocess.run(['bun', '--no-env-file', '--no-install', script, '--start', str(start),
                          '--count', str(count)], capture_output=True, check=True)
    info = json.loads(run.stderr)
    if (info['start'] != start or info['count'] != count or info['distinct'] != 430*(start + count - BOUNDARY)
            or info['corp'] + info['runner'] + info['both'] != 430*count):
        raise ValueError('Changed registration slice')
    return json.loads(run.stdout)


def table(start, rounds, *, generate=False):
    """Keep only the requested rows and reindex their referenced decks in first-use order."""
    if (FIRST != 1632 or BOUNDARY != 1832 or tempo.START != old.START
            or type(start) is not int or type(rounds) is not int or start < FIRST or rounds < 1):
        raise ValueError('Expected a positive unused slice after E983')
    end = start + rounds
    decks, ids, rows = [], {}, []

    def append(data, offset, count):
        def index(i):
            if type(i) is not int or not 0 <= i < len(data['decks']):
                raise ValueError('Unknown registration index')
            if i not in local:
                deck = data['decks'][i]
                key = json.dumps(deck, separators=(',', ':'), ensure_ascii=False)
                if key not in ids:
                    ids[key] = len(decks)
                    decks.append(deck)
                local[i] = ids[key]
            return local[i]

        local = {}
        for row in data['registrations'][offset:offset+count]:
            if len(row) != 432:
                raise ValueError('Incomplete round')
            rows.append([[index(c), index(r)] for c, r in row])

    if start < BOUNDARY:
        append(json.loads(old.table(generate=generate)), start-old.START, min(end, BOUNDARY)-start)
    if end > BOUNDARY:
        first = max(start, BOUNDARY)
        append(_new(first, end-first), 0, end-first)
    if len(rows) != rounds:
        raise ValueError('Missing rounds')
    return json.dumps(dict(decks=decks, registrations=rows), separators=(',', ':'),
                      ensure_ascii=False).encode()+b'\n'
