"""Compare completed development panels in a running or finished scale experiment."""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from scorecard import FINAL, SIDES, TRANSFER, load, paired, read_rows


def difference(current, earlier, seat, opponents):
    # Reuse the scorecard's family weights and deal-clustered interval. In
    # its control slots put the *other learner's* results on these same deals.
    # Work one seat at a time because the Hard vs Hard slot is otherwise shared.
    def key(pilot, opponent):
        return (pilot, opponent) if seat == 'corp' else (opponent, pilot)

    pairs = []
    for new, old in zip(current, earlier, strict=True):
        control = {key('hard', o): old.winners[key('net', o)] for o in opponents}
        pairs.append(replace(new, winners={**new.winners, **control}))
    result = paired(pairs, seat, opponents)
    interval = result['paired95']
    # At the floor, two weak agents can lose every game. A zero standard
    # error then says nothing about the precision of their difference.
    if interval and interval[0] == interval[1]:
        interval = None
    return dict(delta=result['delta'], paired95=interval)


def compare_panels(current, earlier):
    """Permit one treatment difference between otherwise matched development runs."""
    def extract(folder):
        settings, deals, opponents = load(
            read_rows([folder / (o + '.jsonl') for o in FINAL]), 0, None, False)
        if settings['pool'] != 'dev' or set(opponents) != set(FINAL):
            raise ValueError('Expected complete development panels')
        return settings, deals

    settings, new = extract(current)
    baseline, old = extract(earlier)
    changed = [k for k in settings.keys() | baseline.keys() if settings.get(k) != baseline.get(k)]
    if len(changed) != 1 or changed[0] not in ('checkpoint', 'temperature', 'refinement'):
        raise ValueError('Vary only checkpoint, challenger temperature or refinement')
    if changed[0] == 'refinement' and baseline['refinement'] and settings['refinement']:
        if any(settings['refinement'][k] != baseline['refinement'][k] for k in ('limit', 'count', 'proposals')):
            raise ValueError('Different refinement budgets')
    if len(new) != len(old):
        raise ValueError('Different deal counts')
    for a, b in zip(new, old):
        if (a.lists, a.identities, a.labels) != (b.lists, b.identities, b.labels):
            raise ValueError('Different deck assignments')
        if any(a.winners[key] != b.winners[key] for key in a.winners if 'net' not in key):
            raise ValueError('A control winner changed between panels')
    rows = []
    for side in SIDES:
        for group in (*TRANSFER, 'transfer', 'hard'):
            rivals = TRANSFER if group == 'transfer' else (group,)
            before, after = (paired(deals, side, rivals) for deals in (old, new))
            rows.append(dict(seat=side, group=group, games=after['games'], before=before['wins'],
                             after=after['wins'], **difference(new, old, side, rivals)))
    key = changed[0]
    return dict(deals=len(new), treatment=key, before=baseline[key], after=settings[key], rows=rows)


def curve(root):
    def read(file):
        return json.loads(file.read_text(encoding='utf8'))

    plan = read(root / 'experiment.json')
    fixed = plan['fixed']
    first = fixed.get('anchor', {}).get('games', 0)
    stages = sorted({first} | {s['end'] for s in plan['steps'] if s['evaluate']})
    initial, pending, rows = {}, [], []
    reference = None
    for end in stages:
        lanes = {}
        for lane in ((fixed['lane'],) if fixed.get('lane') else ('scratch', 'imitation')):
            name = f'{lane}-{end:06d}'
            summary = root / (name + '-dev.json')
            if not summary.exists():
                pending.append(name)
                continue
            info = read(summary)
            if ((info['lane'], info['end']) != (lane, end)
                    or not info['report'].startswith(name + '-panel')):
                raise ValueError(f'Mislabeled panel for {name}')
            paths = [root / info['report'] / (o + '.jsonl') for o in FINAL]
            settings, deals, opponents = load(read_rows(paths), 0, fixed['evaluation'], False)
            checkpoint = settings.pop('checkpoint')
            if end and end == first:
                expected = fixed['anchor']['models'][lane]
            elif end:
                expected = read(root / (name + '.json'))['sha256']
            elif lane == 'imitation':
                expected = fixed['imitation']
            else:
                expected = read(root / info['report'] / 'plan.json')['checkpoint']
            if checkpoint != expected:
                raise ValueError(f'Wrong checkpoint for {name}')
            if (settings['pool'] != 'dev' or settings['past'] != fixed['rival'] or settings['search'] or settings['refinement']
                    or settings['deals'] != fixed['training'] + '-development'
                    or set(opponents) != set(FINAL)):
                raise ValueError(f'Unexpected development field for {name}')
            # Older studies predate isolated controls. Matching scripts and
            # deals alone did not guarantee identical frozen model outcomes.
            match = settings, [(d.identities, d.lists, d.labels,
                                {k: v for k, v in d.winners.items() if 'net' not in k}) for d in deals]
            if reference is None:
                reference = match
            elif reference != match:
                raise ValueError(f'Unmatched settings or deals, or changed control winners for {name}')
            lanes[lane] = deals
        if not lanes:
            continue
        if end == first:
            initial = lanes
        for seat in SIDES:
            for group, opponents in [('hard', ('hard',)), ('transfer', TRANSFER)]:
                row = dict(games=end, seat=seat, group=group)
                for lane, deals in lanes.items():
                    row[lane] = dict(rate=paired(deals, seat, opponents)['rate'])
                    if end != first and lane in initial:
                        row[lane]['since_start' if first else 'since_zero'] = difference(
                            deals, initial[lane], seat, opponents)
                if len(lanes) == 2:
                    row['imitation_minus_scratch'] = difference(
                        lanes['imitation'], lanes['scratch'], seat, opponents)
                rows.append(row)
    return dict(deals=fixed['evaluation'], rows=rows, pending=pending)


def display(report):
    def rate(lane):
        return f"{lane['rate']:6.1%}" if lane else '     -'

    def delta(pair):
        if not pair:
            return '-'
        bounds = pair['paired95']
        ci = f' [{100*bounds[0]:+.1f}, {100*bounds[1]:+.1f}]' if bounds else ''
        return f"{100*pair['delta']:+.1f}" + ci

    print(f"Development results on {report['deals']} matched deals per seat and opponent")
    print('Transfer averages Medium, Guarded and frozen Past.')
    print('Changes in percentage points include approximate paired 95% intervals when effects vary.')
    print(f"{'Games':>6} {'Seat':6} {'Group':8} {'Scratch':>7} {'Since start':25} "
          f"{'Imitation':>9} {'Since start':25} Imitation minus scratch")
    for row in report['rows']:
        a, b = row.get('scratch', {}), row.get('imitation', {})
        print(f"{row['games']:6} {row['seat']:6} {row['group']:8} {rate(a):>7} "
              f"{delta(a.get('since_start', a.get('since_zero'))):25} {rate(b):>9} "
              f"{delta(b.get('since_start', b.get('since_zero'))):25} "
              f"{delta(row.get('imitation_minus_scratch'))}")
    if report['pending']:
        print('Pending panels', ', '.join(report['pending']))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--json', action='store_true')
    parser.add_argument('--against', type=Path, help='compare this development panel with an earlier panel')
    args = parser.parse_args()
    try:
        output = compare_panels(args.directory, args.against) if args.against else curve(args.directory)
        if args.json or args.against:
            print(json.dumps(output, allow_nan=False))
        else:
            display(output)
    except (OSError, ValueError, TypeError, KeyError) as exc:
        parser.error(str(exc))
