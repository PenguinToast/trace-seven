"""E932. Do policy advantages on one registered list survive another list and deal?

Compare two completed development grids with the next course's fresh grids.
The selector is a retrospective diagnostic, never an input to the player.
Run from the operator game directory with CUDA hidden, pinned Bun and -IB.
"""
import argparse
from dataclasses import dataclass
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular
from circuit_growth import estimate, report as growth
import circuit_panels as panels
from circuit_rule import LANES, MID, ROUNDS, require
from scorecard import FINAL, SIDES, TRANSFER, digest


@dataclass(frozen=True)
class Registration:
    identities: tuple
    lists: tuple


def index(games):
    result = {}
    for g in games:
        key = Registration(g.identities, g.lists)
        require(key not in result and not g.capped, 'Repeated registration or capped game')
        result[key] = g
    return result


def won(game, seat, rival, player='net'):
    return int(game.winners[(player, rival) if seat == 'corp' else (rival, player)] == seat)


def source_scores(left, right, seat):
    """Only earlier Medium, Guarded and Past outcomes enter a selection."""
    require(left.keys() == right.keys(), 'Different source registrations')
    return {k: sum(won(left[k], seat, r) - won(right[k], seat, r) for r in TRANSFER) for k in left}


def select(scores, target, seat, exact):
    """A signed preference in {-1, 0, 1}. Ties split equally."""
    side = SIDES.index(seat)
    enemy = 1-side
    eligible = {k: v for k, v in scores.items()
                if k.identities[enemy] != target.identities[enemy]
                and (exact or k.lists[side] != target.lists[side])}
    attribute = 'lists' if exact else 'identities'
    focus = getattr(target, attribute)[side]
    local = [v for k, v in eligible.items() if getattr(k, attribute)[side] == focus]
    require(local and len(eligible) > len(local), 'No separate source sample')
    def sign(n):
        return int(n > 0) - int(n < 0)
    return sign(sum(local)), sign(sum(eligible.values())), len(local)


def paired_grids(start, following, when):
    pairs = []
    for old, new in zip(start, following, strict=True):
        require(len(old) == len(new) == len(LANES) == 2, 'Missing policy pair')
        for source, target in zip(old, new, strict=True):
            require(source['sha'] == target['parent'] and source['rate'] == target['rate']
                    and (source['sha'] == target['sha']) == (when == 0),
                    'Changed learner or rate at boundary')
            require(source['games'].keys() == target['games'].keys() == old[0]['games'].keys(),
                    'Changed deck grid')
        pairs.append((old, new))
    require(len(pairs) == 2, 'Expected two independent grids')
    return pairs


def measure(pairs, seat, exact):
    votes, bridges = [], []
    for old, new in pairs:
        scores = source_scores(*(item['games'] for item in old), seat)
        vote = {k: select(scores, k, seat, exact) for k in scores}
        votes.append(vote)
        bridges.append([agent['games'] for agent in new])
    result = {}
    for name, rivals in [('transfer', TRANSFER), *((r, (r,)) for r in FINAL)]:
        local, global_, difference = [], [], []
        discordant = wins = control = 0
        for (a, b), vote in zip(bridges, votes, strict=True):
            chosen, standard = [], []
            for k, (prefer, overall, _) in vote.items():
                diff = 0
                for rival in rivals:
                    first, second = won(a[k], seat, rival), won(b[k], seat, rival)
                    diff += first-second
                    wins += first+second
                    discordant += abs(first-second)
                    base = won(a[k], seat, rival, 'hard')
                    require(base == won(b[k], seat, rival, 'hard'), 'Changed shared control')
                    control += base
                # Gain vs a fair coin over both complete policies, in half wins.
                chosen.append(prefer*diff)
                standard.append(overall*diff)
            local.append(chosen)
            global_.append(standard)
            difference.append([x-y for x, y in zip(chosen, standard, strict=True)])
        n = sum(map(len, votes))*len(rivals)
        result[name] = dict(openings=n, half_wins=wins, control=control, discordant=discordant,
                            local=estimate(local, 2*len(rivals)), global_choice=estimate(global_, 2*len(rivals)),
                            local_minus_global=estimate(difference, 2*len(rivals)))
    support = [v[2] for grid in votes for v in grid.values()]
    return dict(support=[min(support), max(support)], by_grid=[
        dict(left=sum(a > 0 for a, b, _ in g.values()), right=sum(a < 0 for a, b, _ in g.values()),
             ties=sum(a == 0 for a, b, _ in g.values()),
             different=sum(a != b for a, b, _ in g.values())) for g in votes], effects=result)


def read(field, age, pin):
    raw = regular(field.root/f'through-{age}.json').read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Unexpected published panel')
    report = json.loads(raw)
    ref = field.reference()
    require(ref == report['reference'] and field.plan.REFERENCE == report['linux_reference'],
            'Changed scorer reference')
    grids, checked = [], {}
    for name in field.rule.SEEDS:
        saved = report['panels'][name]
        points = {}
        for lane in LANES:
            for step in (0, age):
                key = saved[f'{lane}-{step}']['sha']
                require(digest(key), 'Invalid model identity')
                points[name, lane, step] = field.root/'weights'/(key+'.pt'), key
        controls, rows = panels.grid(name, points, ref, False, field)
        require(controls == report['controls'][name], 'Changed control identity')
        checked[name] = rows
        grids.append([dict(sha=rows[lane, age]['sha'], parent=rows[lane, 0]['sha'],
                           rate=field.rule.rate(name, i), games=index(rows[lane, age]['games']))
                      for i, lane in enumerate(LANES)])
    require(len({item['sha'] for g in grids for item in g}) == 4, 'Repeated evaluated weights')
    current = growth(checked, [age], report['mean_gpu_hours_per_learner'], rule=field.rule)[age]
    require(json.loads(json.dumps(current)) == report['growth'][str(age)], 'Changed paired outcomes')
    return grids, {value for row in report['controls'].values() for value in row.values()}


def report(course, age, source_pin, target_pin):
    require(course in ('relay', 'stride') and age in (0, MID, ROUNDS), 'Unknown handoff or age')
    first = panels.study(relay=course == 'stride')
    second = panels.study(relay=course == 'relay', stride=course == 'stride')
    require(first.plan.PAST_SHA == second.plan.PAST_SHA and first.rule.SEEDS.keys().isdisjoint(second.rule.SEEDS),
            'Rival or development seeds changed')
    prior, controls = read(first, ROUNDS, source_pin)
    target, fresh = read(second, age, target_pin)
    require(len(controls) == len(fresh) == 8 and controls.isdisjoint(fresh), 'Reused control panel')
    pairs = paired_grids(prior, target, age)
    return dict(course=course, age=age, prior=source_pin, current=target_pin,
                same_scorer=first.plan.REFERENCE == second.plan.REFERENCE,
                seats={seat: {mode: measure(pairs, seat, mode == 'list') for mode in ('identity', 'list')}
                       for seat in SIDES})


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('course', choices=('relay', 'stride'))
    parser.add_argument('age', type=int, choices=(0, MID, ROUNDS))
    parser.add_argument('source_pin')
    parser.add_argument('target_pin')
    print(json.dumps(report(**vars(parser.parse_args())), allow_nan=False))
