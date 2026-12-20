"""E838. Balance natural-start invitations across each pair of E769 updates.

From game/ run python -IB bench/neural/natural_assignment.py with optional
--observed after both balanced streams finish. No replay or model loading.
"""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import digest, require


ORDINARY, STANDARD, ROUNDS = 430, 161, 24
BALANCED = dict(a='705c18658b2e9a5c9cfddeef9914e8acade192619cb5e9aa286ee80b5c5cad74',
                b='a3505ab20d0dfb0cf5fa4eb9c9aa13d64f30328de7e08ba8d6805fd88aafbafc')


def candidates(update: int) -> frozenset[int]:
    """Use the E827 split first, then its complement. Redraw every two rounds."""
    if type(update) is not int or not 0 <= update < ROUNDS:
        raise ValueError('Expected a zero-based E769 update')
    pair = update // 2
    prefix = 'natural-prefix-v1/' + (f'{pair}/' if pair else '')
    order = sorted(range(ORDINARY), key=lambda i: digest((prefix + str(i)).encode()))
    half = ORDINARY // 2
    return frozenset(order[half:] if update % 2 else order[:half])


def counts(groups):
    """Show one-sided exposure separately for registrations seen only once."""
    return dict(distinct=len(groups), singletons=sum(a+b == 1 for a, b in groups.values()),
                never=sum(b == 0 for a, b in groups.values()),
                always=sum(a == 0 for a, b in groups.values()),
                both=sum(a > 0 and b > 0 for a, b in groups.values()),
                at_least_90_pct_one_side=sum(10*min(a, b) <= a+b for a, b in groups.values()))


def coverage(rounds, selected):
    # The same name can appear on several identities and copy-count variants.
    groups = {side: {k: defaultdict(lambda: [0, 0]) for k in ('name', 'identity', 'registration')}
              for side in ('corp', 'runner')}
    slots = [0]*ORDINARY
    for games, chosen in zip(rounds, selected, strict=True):
        require(len(games) == ORDINARY+2 and chosen <= set(range(ORDINARY)), 'Unexpected lesson assignment')
        for i, pair in enumerate(games[:ORDINARY]):
            assigned = int(i in chosen)
            slots[i] += assigned
            for (side, stats), deck in zip(groups.items(), pair, strict=True):
                require(deck['side'] == side, 'Seat changed')
                for key in ('name', 'identity'):
                    stats[key][deck[key]][assigned] += 1
                registration = deck['identity'], tuple(sorted(deck['cards'].items()))
                stats['registration'][registration][assigned] += 1
    return dict(standard=sum(slots[:STANDARD]), open=sum(slots[STANDARD:]),
                slots_by_count=dict(sorted(Counter(slots).items())),
                **{s: {k: counts(rows) for k, rows in g.items()} for s, g in groups.items()})


def observed(row, assigned):
    """Check E838 cut coverage. Short assigned games retain their ordinary starts."""
    ids, lengths = zip(*row['cuts'], strict=True) if row['cuts'] else ((), ())
    require(all(type(i) is int and i in assigned for i in ids)
            and sorted(set(ids)) == list(ids) and all(type(n) is int and n >= 192 for n in lengths),
            'Unexpected or repeated cut')
    stats = row['evidence']
    standard = sum(i < STANDARD for i in ids)
    require(stats['assigned'] == len(assigned) and stats['continued'] == len(ids)
            and stats['assigned_too_short'] == len(assigned)-len(ids)
            and stats['standard'] == standard and stats['open'] == len(ids)-standard
            and stats['full_deals'] == ORDINARY-len(ids)
            and sum(stats['first_seat'].values()) == len(ids)
            and sum(stats['burn_in'].values()) == sum(lengths)
            and stats['singleton_rows'] == sum(lengths)-192*len(ids), 'Changed cut evidence')
    return frozenset(ids)


def starts(rounds, invitations):
    result = {}
    for arm, pin in BALANCED.items():
        data = (Path('.neural/natural-e838')/f'{arm}.balanced.json').read_bytes()
        require(digest(data) == pin, 'Changed E838 split positions')
        rows = json.loads(data)
        selected = [observed(row, chosen) for row, chosen in zip(rows, invitations, strict=True)]
        totals = {k: {seat: sum(row['evidence'][k][seat] for row in rows)
                      for seat in ('corp', 'runner')} for k in ('first_seat', 'burn_in')}
        result[arm] = dict(sha256=pin, continued=sum(map(len, selected)),
                           **coverage(rounds, selected), **totals)
    return result


def report(with_observed=False):
    import e769_inputs as source
    schedules = []
    for arm in 'ab':
        raw = (source.ROOT/(arm+'.json')).read_bytes()
        require(digest(raw) == source.PINS[arm], 'Changed E769 registrations')
        schedules.append([r['pairs'] for r in json.loads(raw)['rounds']])
    rounds, other = schedules
    require(len(rounds) == ROUNDS and rounds == other, 'Unmatched E769 registrations')
    invitations = [candidates(i) for i in range(ROUNDS)]
    fixed = [invitations[0]]*ROUNDS
    result = dict(fixed=coverage(rounds, fixed), balanced=coverage(rounds, invitations))
    if with_observed:
        result['observed'] = starts(rounds, invitations)
    return result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--observed', action='store_true')
    print(json.dumps(report(cli.parse_args().observed)))
