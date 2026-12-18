"""How often did actual baseline attacks resemble the synthetic price probe?

Uses event_probe.py's development field, including games without an event
proposal or a run. The ledger does not record the menus of forgone attacks.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from controls import _lineup
from scorecard import TRANSFER


FIELD = (*TRANSFER, 'hard')
GROUPS = {'medium_guarded': ('medium', 'guarded'), 'transfer': TRANSFER, 'hard': ('hard',)}
BUDGETS = ('below_short', 'short', 'exact', 'spare', 'above_spare')

# curriculum.ts equipment. Each of the three guards has one printed stop.
# (cost per pump, gain per pump, upfront cost to break one subroutine).
# Mākler's refund comes later. Marjanah's discount is applied below.
BARRIER = {'marjanah': (1, 1, 2), 'cleaver': (2, 1, 1), 'makler': (2, 2, 2)}
PAIRS = {'palisade': BARRIER, 'ping': BARRIER, 'flyswatter': {'buzzsaw': (3, 1, 1), 'cats_cradle': (1, 1, 1)}}


def nominal(guard, breakers, prior_success):
    """Minimum bank price over *only* the exercised print pairs."""
    prices = []
    for piece in breakers:
        name = piece['id']
        terms = PAIRS.get(guard['id'], {}).get(name)
        if terms:
            pump, gain, fee = terms
            gap = max(0, guard['strength'] - piece['strength'])
            if name == 'marjanah' and prior_success:
                fee -= 1
            prices.append(pump * ((gap + gain - 1) // gain) + fee)
    return min(prices, default=None)


def attacks(ledger, prints):
    """Classify in receipt order. A success on this run cannot fund itself."""
    successes = set()
    for run in ledger:
        turn = run['turn']
        prior = turn in successes
        if run['success']:
            successes.add(turn)
        if run['kind'] != 'basic':
            continue
        b = run['before']
        if (b['turn'] != turn or b['server'] != run['server'] or b['move'] != 'run'
                or b['direct'] != run['server']):
            raise ValueError('Snapshot does not match the basic run')
        if b['clicks'] < 2:
            continue
        yield 'basic_2plus', None, run
        if b['ice'] != 1 or len(b['rezzed']) != 1:
            continue
        # projection.ts emits strength only for installed cards. All printed
        # icebreakers in this catalog have strength, including strength zero.
        breakers = [p for p in b['programs'] if p['id'] in prints and type(p.get('strength')) is int]
        if not breakers:
            continue
        yield 'one_rezzed_breaker', None, run
        advanced = b['server'].startswith('remote') and b['advancement'] > 0
        if advanced:
            yield 'advanced_remote', None, run
        price = nominal(b['rezzed'][0], breakers, prior)
        if price is not None:
            delta = b['credits'] - price
            budget = BUDGETS[max(-2, min(delta, 2)) + 2]
            yield 'exercised', budget, run
            if advanced:
                yield 'exercised_advanced_remote', budget, run


def totals(rows):
    by_game = {(r['opponent'], r['index']): r['baseline'] for r in rows}
    return dict(games=len(by_game), deals=len({i for _, i in by_game}),
                losses=sum(g['winner'] == 'corp' for g in by_game.values()),
                caps=sum('step_cap' in g for g in by_game.values()))


def summarize(rows, prints):
    groups = {name: [] for name in ('basic_2plus', 'one_rezzed_breaker', 'advanced_remote',
                                    'exercised', 'exercised_advanced_remote')}
    for row in rows:
        for name, budget, run in attacks(row['baseline']['ledger'], prints):
            groups[name].append((row, budget, run))

    def counts(hits):
        return dict(**totals(r for r, _, _ in hits), attacks=len(hits),
                    accessed=sum(run['accesses'] > 0 for _, _, run in hits),
                    stole=sum(run['steals'] > 0 for _, _, run in hits))

    result = dict(**totals(rows), runs=sum(r['baseline']['runs'] for r in rows))
    for name, hits in groups.items():
        result[name] = counts(hits)
        if name.startswith('exercised'):
            result[name]['by_budget'] = {key: counts([h for h in hits if h[1] == key]) for key in BUDGETS}
    return result


def report(payload):
    cfg, rows, games = payload['config'], payload['data'], payload['summary']['deals']
    if cfg['pool'] != 'dev' or not cfg['eventProbe'] or not cfg['runAudit'] or games < 1:
        raise ValueError('Expected a development event probe with run ledgers')
    expected = {(o, i) for o in FIELD for i in range(games)}
    openings = {}
    for r in rows:
        key = r['opponent'], r['index']
        lineup = _lineup(r, 'dev')
        if key not in expected or openings.setdefault(key[1], lineup) != lineup:
            raise ValueError('Duplicate or unmatched development game')
        expected.remove(key)
        g = r['baseline']
        valid = g['winner'] in ('runner', 'corp')
        if 'step_cap' in g:
            valid = g['winner'] is None and g['step_cap'] == g['steps'] == cfg['maxSteps']
        if not valid or g['runs'] != len(g['ledger']):
            raise ValueError('Invalid baseline ledger or outcome')
    if expected:
        raise ValueError('Incomplete development field')
    cards = json.loads((Path(__file__).resolve().parents[2] / 'data/cards.json').read_bytes())
    prints = {c['id'] for c in cards if c['type'] == 'program' and 'icebreaker' in c['subtypes']}
    return dict(seed=cfg['seed'], deals=games, arm='baseline', opponents=GROUPS,
                groups={k: summarize([r for r in rows if r['opponent'] in field], prints)
                        for k, field in GROUPS.items()},
                notes=[
                    'Observed basic attacks with at least two clicks before commitment. No unchosen menus are recorded.',
                    'One rezzed ICE and any installed printed icebreaker, even if incompatible or suppressed. '
                    'Advanced remote means visible advancement on a root card, not a known agenda.',
                    'Exercised pairs only. Budget proxy = bank credits minus minimum nominal single-stop price '
                    'at projected strengths. Ignores run fees, alternate funding, other routes and interruptions. '
                    'Short/exact/spare are -1/0/+1. Neither affordability nor legal alternatives are established.',
                    'Losses count distinct games won by Corp. Counts can overlap across budgets. '
                    'Accessed/stole count attacks with those receipts, including after redirection.',
                ])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('event_probe', type=Path)
    parser.add_argument('--out', type=Path)
    args = parser.parse_args()
    result = json.dumps(report(json.loads(args.event_probe.read_bytes())), indent=2, allow_nan=False)
    if args.out:
        with args.out.open('x', encoding='utf8') as f:
            print(result, file=f)
    else:
        print(result)
