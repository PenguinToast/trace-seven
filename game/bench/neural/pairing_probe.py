"""Pair similarly rated registrations on half of self-play, without changing the roster.

From game/ run python -IB bench/neural/pairing_probe.py. Only E449 training
receipts supply the ratings. Test them on the two other E449 seeds and
the two E465 unmodified learners on their original schedules. The alternative
pairings have no measured outcomes.
"""
from collections import Counter
from hashlib import sha256
import json
import math
from pathlib import Path
from statistics import fmean, pstdev
import sys


SIDES = ('corp', 'runner')
POOL = ('standard',) * 161 + ('open',) * 269 + ('starter', 'boosted')
ARCHIVES = {
    'window-a': '7728908430f0a269ebe82cb68037735efb06ca19e9015dcd96ec5646f0e65361',
    'window-b': 'af10f16e45204fa516b2e9c4e96998ae162732f91b6d9e43829a1c7d48b3a620',
}
CONTROLS = {
    'mix-a': '98487c07587e782af7a0095625cc9fed4b1154989d398a538468776dac55d771',
    'mix-b': '2b2f73fa79e17b4336571405345d2bd4b36d177129392c3ebf75e5311557a797',
}
RATINGS_SHA = '726a91c6930f13277b8c8a20b584cdb5cb6c1c3bfa8ced65542a074d8dcc4d1c'


def require(condition, message):
    if not condition:
        raise ValueError(message)


def encode(doc, *, sort=False):
    return json.dumps(doc, ensure_ascii=False, separators=(',', ':'), sort_keys=sort, allow_nan=False).encode()


def fit(rows):
    """Shrink each identity's win fraction towards its own seat mean by 20 games."""
    wins, counts, totals = Counter(), Counter(), Counter()
    sides = {}
    for corp, runner, winner in rows:
        require(winner in SIDES, 'Expected a completed game')
        totals[winner] += 1
        for side, name in zip(SIDES, (corp, runner)):
            require(sides.setdefault(name, side) == side, 'Identity in both seats')
            counts[name] += 1
            wins[name] += int(winner == side)
    n = totals.total()
    require(n and min(totals[s] for s in SIDES) > 0, 'Incomplete winner coverage')
    # Store millionths. Sorting and ties then have the same meaning on every worker.
    return {k: round(1e6 * (wins[k] + 20 * totals[sides[k]] / n) / (counts[k] + 20))
            for k in sorted(counts)}


def ranked_slots(seed, pairs, ratings):
    """Rank both sides of the same random half within each format, excluding lessons."""
    require(len(pairs) == len(POOL) and all(
        len(pair) == 2 and all(deck['side'] == side and deck['format'] == fmt
                               and (i >= 430 or deck['identity'] in ratings)
                               for deck, side in zip(pair, SIDES))
        for i, (fmt, pair) in enumerate(zip(POOL, pairs))), 'Changed registration pool or unknown identity')

    def tie(i, role):
        return sha256(f'{seed}/pair/{role}/{i}'.encode()).digest()

    # Odd pool sizes. Choose which one rounds up without inspecting either deck.
    extra = tie(0, 'odd')[0] % 2
    for pool, slots in enumerate((range(161), range(161, 430))):
        count = len(slots) // 2 + int(extra == pool)
        use = sorted(slots, key=lambda i: tie(i, 'subset'))[:count]

        def order(side):
            return sorted(use, key=lambda i: (ratings[pairs[i][side]['identity']], tie(i, side)))

        yield order(0), order(1)


def signature(deck):
    return deck['identity'], tuple(sorted(deck['cards'].items()))


def pairings(ranks, pairs, reserved):
    """Preserve a complete assignment throughout. Never create a repeated matchup."""
    decks = [(signature(c), signature(r)) for c, r in pairs]
    source = list(range(len(pairs)))
    for corps, runners in ranks:
        # The available Runner indices stay in weak-to-strong insertion order.
        # Store their current destinations, including any earlier swaps.
        remaining = {j: j for j in runners}
        for i in corps:
            old = source[i]
            for j, other in remaining.items():
                if i == other:
                    break  # Keep the current opponent if none earlier is eligible.
                a = decks[i][0], decks[j][1]
                b = decks[other][0], decks[old][1]
                if a == b or a in reserved or b in reserved:
                    continue
                source[i], source[other] = j, old
                remaining[old] = other
                reserved.update((a, b))
                break
            del remaining[source[i]]
    return [[corp, pairs[source[i]][1]] for i, (corp, _) in enumerate(pairs)]


def transform(raw, ratings):
    """Accept a complete policy_probe.ts workload before any smoke subsetting."""
    require(sha256(encode(ratings, sort=True)).hexdigest() == RATINGS_SHA, 'Changed E449 ratings')
    doc = json.loads(raw)
    require(set(doc) == {'rounds'} and doc['rounds'] and raw == encode(doc) + b'\n',
            'Expected canonical TypeScript schedule')
    label = doc['rounds'][0]['seed'].removesuffix('/0/0')
    reserved = {tuple(map(signature, p)) for row in doc['rounds'] for p in row['pairs'][:430]}
    for i, row in enumerate(doc['rounds']):
        pairs = row['pairs']
        require(set(row) == {'seed', 'games', 'pairs', 'parallel'} and row['seed'] == f'{label}/{i}/0'
                and row['games'] == len(pairs) and row['parallel'] == 128
                and len({k for p in pairs for d in p for k in (d['identity'], *d['cards'])}) == 613,
                'Changed schedule or incomplete coverage')
        ranks = list(ranked_slots(row['seed'], pairs, ratings))
        if i:
            row['pairs'] = pairings(ranks, pairs, reserved)
    return encode(doc) + b'\n'


def training(attempt, job, protocol, indices, *, plan, archives, control_only=False):
    """Read only authenticated workload and training members. No panel parsing or model loading."""
    import window_results as win

    name = job['name']
    path = attempt/(name+'.tar.gz')
    files, hashes = win.heads.read_archive(path, job, archives[name], extended=True, curve=True)
    win.commitments(job, files, hashes, json.loads(files['window.json']))
    for slot, seed in enumerate(plan.SEEDS[name]):
        if control_only and slot == plan.TREATMENT[name]:
            continue
        lane = f'lane{slot}'
        raw = files[lane+'-workload.json']
        rounds = win.base.schedule(raw, f'{name}-{0 if control_only else slot}', plan, protocol)
        rows = []
        for i in indices:
            key = f'{lane}/{i:04d}'
            marker = json.loads(files[key+'.ready.json'])['files']
            require(all(marker[s] == hashes[key+s] for s in ('.json', '.audit.json', '.choices.json'))
                    and json.loads(files[key+'.json']) == rounds[i], 'Changed training evidence')
            checks = json.loads(files[key+'.audit.json'])['checked']
            for j, ((corp, runner), audit) in enumerate(zip(rounds[i]['pairs'], checks, strict=True)):
                require(audit['deal'] == j and audit['winner'] in SIDES, 'Wrong audit or incomplete game')
                if j < 430:
                    rows.append((corp['identity'], runner['identity'], audit['winner']))
        yield seed, rows, raw


def contrast(ratings, base):
    def logit(p):
        return math.log(p / (1 - p))
    odds = {k: logit(v / 1e6) for k, v in ratings.items()}
    return lambda c, r: odds[c] - odds[r] - logit(base)


def calibration(rows, score, base):
    """Quintiles count games on the original pairings. Keep archive order to break ties."""
    data = sorted(((score(c, r), int(w == 'corp')) for c, r, w in rows), key=lambda item: item[0])
    size = len(rows) // 5
    require(size and size * 5 == len(rows), 'Unequal quintiles')
    bins = []
    for i in range(0, len(data), size):
        group = data[i:i+size]
        bins.append(dict(games=size, corp_wins=sum(w for _, w in group),
                         forecast=fmean(1/(1 + math.exp(-s)) for s, _ in group)))
    return dict(quintiles=bins, brier=fmean((1/(1 + math.exp(-s)) - w)**2 for s, w in data),
                constant_brier=fmean((base - w)**2 for _, w in data))


def coverage(raw, ratings, score):
    """Check the actual transformed schedules, including unchanged first round and fixed pairs."""
    def stats(blob):
        gaps, matchups, registrations = [], set(), [Counter(), Counter()]
        for row in json.loads(blob)['rounds']:
            for c, r in row['pairs'][:430]:
                pair = signature(c), signature(r)
                matchups.add(pair)
                for counts, deck in zip(registrations, pair):
                    counts[deck] += 1
                gaps.append(score(c['identity'], r['identity']))
        return registrations, dict(log_odds_sd=pstdev(gaps), distinct_pairs=len(matchups),
                                   outside_20_80=sum(abs(g) > math.log(4) for g in gaps))

    new = transform(raw, ratings)
    before, stock = stats(raw)
    after, paired = stats(new)
    require(before == after and stock['distinct_pairs'] <= paired['distinct_pairs'],
            'Changed deck frequencies or lost matchup diversity')
    moved = 0
    for i, (a, b) in enumerate(zip(json.loads(raw)['rounds'], json.loads(new)['rounds'], strict=True)):
        ranks = ranked_slots(a['seed'], a['pairs'], ratings)
        allowed = {j for slots, _ in ranks for j in slots} if i else set()
        unchanged = [j for j in range(432) if j not in allowed]
        require(a['seed'] == b['seed'] and all(a['pairs'][j] == b['pairs'][j] for j in unchanged)
                and [c for c, r in a['pairs']] == [c for c, r in b['pairs']]
                and Counter((POOL[j], encode(a['pairs'][j][1])) for j in allowed)
                == Counter((POOL[j], encode(b['pairs'][j][1])) for j in allowed), 'Invalid pairing')
        moved += sum(a['pairs'][j] != b['pairs'][j] for j in allowed)
    return dict(original=stock, candidate=paired, moved=moved, distinct_decks=list(map(len, before)),
                stock_sha256=sha256(raw).hexdigest(), candidate_sha256=sha256(new).hexdigest())


def replication(root, score, base):
    """Use only the ordinary E465 arm. The other arm shares its opening and changes credit."""
    import mix_results as mix
    spec = mix.protocol()
    attempt, = (root/spec.root).glob('attempt-*')
    jobs, _ = mix.heads.plan(attempt.parent, study=spec)
    require(mix.heads.receipts(attempt/'campaign.log', attempt, study=spec) == CONTROLS,
            'Changed E465 control archives')
    results = {}
    for job in jobs:
        (seed, rows, _), = training(attempt, job, spec, range(40), plan=mix.plan,
                                    archives=CONTROLS, control_only=True)
        require(len(rows) == 40*430 and seed not in results, 'Incomplete control schedule')
        results[seed] = {period: calibration(part, score, base) for period, part in (
            ('early', rows[:16*430]), ('late', rows[16*430:]),
            ('standard', [row for i, row in enumerate(rows) if i % 430 < 161]),
            ('open', [row for i, row in enumerate(rows) if i % 430 >= 161]))}
    return results


def report(root):
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import window_results as win
    import window_plan as plan
    spec = win.protocol()
    attempt, = (root/spec.root).glob('attempt-*')
    jobs, _ = win.heads.plan(attempt.parent, study=spec)
    require(win.heads.receipts(attempt/'campaign.log', attempt, study=spec) == ARCHIVES,
            'Changed E449 terminal archives')
    a, b = jobs
    sample = training(attempt, a, spec, range(16), plan=plan, archives=ARCHIVES)
    fit_rows = [r for _, rows, _ in sample for r in rows]
    ratings = fit(fit_rows)
    base = fmean(w == 'corp' for c, r, w in fit_rows)
    score = contrast(ratings, base)
    held, schedules, pooled = {}, {}, []
    for seed, rows, raw in training(attempt, b, spec, range(16, 40), plan=plan, archives=ARCHIVES):
        held[seed] = calibration(rows, score, base)
        pooled.extend(rows)
        schedules[seed] = coverage(raw, ratings, score)
    return dict(archives=ARCHIVES, fit_games=len(fit_rows), base=base, ratings=ratings,
                held_by_seed=held, pooled=calibration(pooled, score, base), schedules=schedules,
                controls=replication(root, score, base))


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural')), allow_nan=False))
