"""Prepare the unrezzed ice holdout from earlier public deck panels.
Run in game/ with Python 3.10+ passing tour, sequence, attrition and
pressure directories. Redirect stdout to a file for nrdbTour.ts play.
Pass this first panel as a fifth argument to select the confirmation panel.
"""

import hashlib
import json
from pathlib import Path
import subprocess
import sys

if len(sys.argv) not in (5, 6):
    raise SystemExit("Pass TOUR SEQUENCE ATTRITION PRESSURE [FIRST_PANEL.jsonl]")
tour, seq, attrition, pressure = map(Path, sys.argv[1:5])
first_panel = Path(sys.argv[5]) if len(sys.argv) == 6 else None
prefix = "ice-confirm-v1-" if first_panel else "ice-panel-v1-"
per_cell = 10 if first_panel else 15
sides = ("corp", "runner")
kit = 'rielle_kit_peddler_transhuman'


def rows(p):
    with p.open(encoding='utf8') as f:
        yield from map(json.loads, f)


def digest(s):
    return hashlib.sha256(s.encode()).hexdigest()


local, kinds = json.loads(
    subprocess.check_output(
        [
            "./with-bun",
            "bun",
            "-e",
            """
import { library } from './lists.ts'
import { cards } from './catalog.ts'
import { baseDesign } from './reboot.ts'
import worlds from './bench/historicalWorlds.json'
import classics from './bench/classicArchetypes.json'
import fixtures from './bench/rebootFixtures.json'
import extra from './bench/rebootExpansion.json'
console.log(JSON.stringify([
  Object.values({ ...library, ...worlds, ...classics, ...fixtures, ...extra }).map(d => ({
    side: d.side,
    cards: Object.fromEntries(Object.entries(d.cards).map(([k, v]) => [baseDesign(k), v])),
  })),
  Object.fromEntries(Object.values(cards).map(c =>
    [c.id, c.subtypes.includes('icebreaker') ? 'breaker' : c.type])),
]))
""",
        ]
    )
)

prior = set()
for directory, names in (
    (tour, "sample additional"),
    (seq, "dev dev-mn dev-rp families mn rp"),
    (attrition, "attrition dev-pu dev-other"),
    (pressure, "attrition"),
):
    for name in names.split():
        for g in rows(directory / (name + '.jsonl')):
            prior.update(g[s]['id'] for s in sides)
if first_panel:
    for g in rows(first_panel):
        prior.update(g[s]['id'] for s in sides)
decks = {}
pairs = set()
for p in sorted(tour.glob('pairs-*.jsonl')):
    for g in rows(p):
        ids = tuple(g[s]['id'] for s in sides)
        pairs.add(ids)
        for side in sides:
            decks[g[side]['id']] = g[side]
        if int(g['seed'][5:7], 16) < 0x50 or g['corp']['identity'] == 'jinteki_potential_unleashed':
            prior.update(ids)
meta = {d['id']: d for d in rows(tour / 'index.jsonl') if 'key' in d}
assert decks.keys() == meta.keys()
print('reserved', len(prior), 'plus', len(local), 'fixtures', file=sys.stderr)

# One bit for each copy, independent of the identity. Reject a shared
# count of at least 80% of the mean of the two deck sizes.
slots = {s: {} for s in sides}


def encode(d):
    bits = slots[d['side']]
    return sum(1 << bits.setdefault((t, i), len(bits)) for t, n in d['cards'].items() for i in range(n))


saved = {s: [] for s in sides}


def save(d):
    mask = encode(d)
    saved[d['side']].append((mask, mask.bit_count()))


for key in sorted(prior):
    save(decks[key])
for d in local:
    save(d)

corps = (
    'big-ice-oversight',
    'net-damage-ambush',
    'advanceable-ice',
    'nisei-remote',
    'glacier',
    'tag-and-bag',
    'fast-advance',
    'asset-spam',
)
runners = (
    'adam',
    'heap-breakers',
    'stealth',
    'virus-recursion',
    'siphon-recursion',
    'hq-multiaccess',
    'fixed-strength',
    'shaper-toolbox',
)
available = {tag: [] for tag in corps + runners}


def year(k):
    return int(decks[k]['date'][:4])


for k in sorted(meta.keys() - prior, key=lambda k: digest(prefix + meta[k]['key'])):
    d = decks[k]
    corp = d['side'] == 'corp'
    if sum(d['cards'].values()) > 55 or kit == d['identity']:
        continue
    target, floor = ('ice', 8) if corp else ('breaker', 3)
    if sum(n for t, n in d['cards'].items() if kinds[t] == target) < floor:
        continue
    # Every list plays once, even if it qualifies for multiple groups.
    tags = set(meta[k]['tags'])
    if d['identity'] == 'adam_compulsive_hacker':
        tags = {'adam'}
    for tag in tags & available.keys():
        available[tag].append(k)
print('eligible per tag', {k: len(v) for k, v in available.items()}, file=sys.stderr)
removed = set()


def candidates(tag, c=None):
    for k in available[tag]:
        if k in removed or (c and (abs(year(c) - year(k)) > 1 or (c, k) in pairs)):
            continue
        d = decks[k]
        mask = encode(d)
        size = mask.bit_count()
        if any((mask & ref).bit_count() * 5 >= 2 * (n + size) for ref, n in saved[d['side']]):
            removed.add(k)
        else:
            yield k


def game(ct, rt):
    for c in candidates(ct):
        r = next(candidates(rt, c), None)
        if not r:
            continue
        removed.update([c, r])
        save(decks[c])
        save(decks[r])
        seed = prefix + digest(c + r)[:20]
        return dict(seed=seed, corp=decks[c], runner=decks[r], corpTag=ct, runnerTag=rt)
    raise ValueError('Could not fill ' + ct + ', ' + rt)


games = [game(c, r) for n in range(per_cell) for c in corps for r in runners]
for g in sorted(games, key=lambda g: g['seed']):
    sys.stdout.buffer.write(json.dumps(g, separators=(',', ':')).encode() + b'\n')
