"""Prepare the unrezzed ice holdout from earlier public deck panels.
Run in game/ with Python 3.10+ passing tour, sequence, attrition and
pressure directories. Redirect stdout to a file for nrdbTour.ts play.
Pass this first panel as a fifth argument to select the confirmation panel.
Pass both panels to select a broader set of historical deck strategies.
Pass all three panels to prepare additional Adam matches.
Pass all four to test layered defenses across the archive's strategy groups.
Pass all five to draw a fresh strategy panel with the same overlap limit.
Pass all six to contrast lists with and without effects on next-turn scoring.
Pass all seven to sample decks with different remote defenses and scoring speeds.
"""

from collections import Counter
import hashlib
import json
from pathlib import Path
import subprocess
import sys

if not 5 <= len(sys.argv) <= 12:
    raise SystemExit("Pass TOUR SEQUENCE ATTRITION PRESSURE and earlier panels in order: ICE CONFIRM WINDOW ADAM LAYERS STRATEGY NEXT")
tour, seq, attrition, pressure = map(Path, sys.argv[1:5])
panels = list(map(Path, sys.argv[5:]))
broad = len(panels) >= 2
adam = len(panels) == 3
prefix, per_cell = (
    ('ice-panel-v1-', 15),
    ('ice-confirm-v1-', 10),
    ('window-v1-', 3),
    ('window-adam-v1-', 5),
    ('layers-v1-', 2),
    ('strategy-v1-', 4),
    ('next-v1-', 300),
    ('remote-v1-', 256),
)[len(panels)]
sides = ("corp", "runner")
kit = 'rielle_kit_peddler_transhuman'


def rows(p):
    with p.open(encoding='utf8') as f:
        yield from map(json.loads, f)


def digest(s):
    return hashlib.sha256(s.encode()).hexdigest()


local, kinds, costly, short = json.loads(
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
  Object.keys(cards).filter(id => cards[id].type === 'ice' && cards[id].cost >= 5),
  Object.keys(cards).filter(id => cards[id].type === 'agenda' && cards[id].advancement <= 3),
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
for panel in panels:
    for g in rows(panel):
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
# count of at least 80% of the mean of the two deck sizes. The additional
# Adam set allows up to (but excluding) 90% for Runners only.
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
if broad:
    corps += (
        'forfeit', 'punitive', 'tag-advancement', 'mushin-traps',
        'next-ice', 'agenda-exchange', 'measured-response', 'current-denial',
        'net-damage-grinder', 'bioroid-efficiency', 'core-damage', 'archives-traps',
    )
    runners += (
        'prepaid-events', 'medium-dig', 'twinning', 'test-run-scavenge',
        'trojans', 'sneakdoor-hq', 'security-testing', 'pawnshop-cache',
        'rd-lock', 'deep-dive', 'sabotage', 'apocalypse',
    )
if adam:
    runners = ('adam',)
if len(panels) in (4, 5):
    # Use every historical strategy tag. Adam lists are assigned only
    # to the separate identity group below, which is absent here.
    corps, runners = (
        tuple(sorted({t for d in meta.values() if d['side'] == s for t in d['tags']} - {'adam'}))
        for s in sides
    )
interactions = len(panels) == 6
remotes = len(panels) == 7
features = {}
if interactions:
    # Freeze the print groups from e62020ca5 so later additions to card
    # hints cannot change the sample. Test presence, regardless of play.
    effects = {
        'dynamic': set("""
            blood_in_the_water chairman_hiro director_haas exchange_of_information
            freedom_of_information game_changer market_research medical_breakthrough
            psychographics shipment_from_vladisibirsk tennin_institute_the_secrets_within
            the_board victoria_jenkins
        """.split()),
        'alternate': set("""
            chakana citadel_sanctuary clot data_leak_reversal film_critic mad_dash
            noise_hacker_extraordinaire notoriety political_graffiti the_black_file
            the_price_of_freedom the_source traffic_jam
        """.split()),
    }
    corps = ('dynamic', 'other-corp')
    runners = ('alternate', 'other-runner')
if remotes:
    # Printed costs and requirements are proxies for strategy. Freeze the
    # steal and server taxes at 825164f3e for future reproductions.
    taxes = set("""
        bellona ben_musashi degree_mill fetal_ai ikawah_project magistrate_revontulet
        melies_city_luxury_line napd_contract napd_cordon obokata_protocol
        predictive_algorithm red_herrings ruhr_valley sds_drone_deployment strongbox utopia_fragment
    """.split())
    costly, short = set(costly), set(short)
    corps = tuple(style + tax for style in ('glacier', 'rush', 'other') for tax in ('-tax', ''))
    runners = ('runner',)

    def remote_group(deck, ice):
        if ice >= 16 and sum(deck[t] for t in deck.keys() & costly) >= 4:
            style = 'glacier'
        elif sum(deck[t] for t in deck.keys() & short) >= 4:
            style = 'rush'
        else:
            style = 'other'
        return style + ('-tax' if taxes.intersection(deck) else '')

available = {tag: [] for tag in corps + runners}


def year(k):
    return int(decks[k]['date'][:4])


for k in sorted(meta.keys() - prior, key=lambda k: digest(prefix + meta[k]['key'])):
    d = decks[k]
    corp = d['side'] == 'corp'
    if sum(d['cards'].values()) > 55 or kit == d['identity']:
        continue
    target, floor = ('ice', 8) if corp else ('breaker', 3)
    tools = sum(n for t, n in d['cards'].items() if kinds[t] == target)
    if tools < floor:
        continue
    # Every list plays once, even if it qualifies for multiple groups.
    tags = set(meta[k]['tags'])
    if interactions:
        effect, control = corps if corp else runners
        matches = effects[effect].intersection(d['cards'].keys() | {d['identity']})
        features[k] = matches or {d['identity']}
        tags = {effect if matches else control}
    if remotes:
        features[k] = tags | {d['identity']}
        tags = {remote_group(d['cards'], tools) if corp else 'runner'}
    if d['identity'] == 'adam_compulsive_hacker':
        tags = {'adam'}
    for tag in tags & available.keys():
        available[tag].append(k)
print('eligible per tag', {k: len(v) for k, v in available.items()}, file=sys.stderr)
removed = set()
compared = {}


if interactions or remotes:
    counts = Counter()
    supply = Counter((tag, t) for tag, group in available.items() for k in group for t in features[k])

    def priority(tag, k):
        # Balance target prints, identities or strategy labels within
        # each group. Break ties by rarity and stable hash order.
        return min((counts[tag, t], supply[tag, t]) for t in features[k])


def candidates(tag, c=None):
    options = (
        k for k in available[tag]
        if k not in removed and (c is None or (abs(year(c) - year(k)) <= 1 and (c, k) not in pairs))
    )
    if interactions or remotes:
        options = sorted(options, key=lambda k: priority(tag, k))
    for k in options:
        d = decks[k]
        mask = encode(d)
        size = mask.bit_count()
        # A deck can be considered for several cells. We only need
        # to compare decks on the same side added since the last pass.
        records = saved[d['side']]
        todo = records[compared[k]:] if k in compared else records
        compared[k] = len(records)
        limit = 9 if adam and d['side'] == 'runner' else 8
        if any((mask & ref).bit_count() * 20 >= limit * (n + size) for ref, n in todo):
            removed.add(k)
        else:
            yield k


def game(ct, rt):
    for c in candidates(ct):
        r = next(candidates(rt, c), None)
        if not r:
            continue
        if interactions or remotes:
            for tag, k in [(ct, c), (rt, r)]:
                counts.update((tag, t) for t in features[k])
        removed.update([c, r])
        save(decks[c])
        save(decks[r])
        seed = prefix + digest(c + r)[:20]
        runner_tag = min(meta[r]['tags'], key=lambda t: (supply[rt, t], t), default='other') if remotes else rt
        return dict(seed=seed, corp=decks[c], runner=decks[r], corpTag=ct, runnerTag=runner_tag)
    # The wider panels include rare packages. Keep their smaller cells
    # and do not reuse lists to make up the difference.
    if not broad:
        raise ValueError('Could not fill ' + ct + ', ' + rt)
    return None


games = [game(c, r) for n in range(per_cell) for c in corps for r in runners]
for g in sorted(filter(None, games), key=lambda g: g['seed']):
    sys.stdout.buffer.write(json.dumps(g, separators=(',', ':')).encode() + b'\n')
