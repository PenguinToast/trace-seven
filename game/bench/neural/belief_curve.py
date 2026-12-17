"""Compare three belief-loss treatments on matched development panels."""
import argparse
from dataclasses import dataclass
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import compare_panels, difference
from scorecard import FINAL, SIDES, TRANSFER, load, paired, read_rows


LANES = ('scratch', 'imitation')
ARMS = ('none', 'shared', 'detached')
GROUPS = ('transfer', 'hard', *TRANSFER)


@dataclass
class Panel:
    folder: Path
    checkpoint: str
    deals: list
    candidates: dict


def _folders(root):
    folders = {}
    for lane in LANES:
        for arm in ARMS:
            for path in (root / lane / arm).glob('*'):
                if path.is_dir() and path.name.isdecimal():
                    key = lane, arm, int(path.name)
                    if key in folders:
                        raise ValueError(f'Duplicate stage for {path}')
                    folders[key] = path
    return folders


def _panel(folder):
    if not folder:
        return
    files = [folder / (rival + '.jsonl') for rival in FINAL]
    plan = folder / 'plan.json'
    report = folder / 'report.json'
    # panel.py writes its report last. Standalone exports can consist of
    # just the four JSONL files. Never count a partially completed field.
    if (plan.exists() and not report.exists()) or not all(p.is_file() for p in files):
        return
    expected = json.loads(report.read_text(encoding='utf8'))['settings'] if report.exists() else {}
    rows = list(read_rows(files))
    settings, deals, opponents = load(rows, 0, expected.get('games'), False)
    if settings['pool'] != 'dev' or settings['search'] or settings.get('refinement') or set(opponents) != set(FINAL):
        raise ValueError(f'Expected a complete unassisted development panel in {folder}')
    if expected and any(expected[k] != settings[k] for k in ('checkpoint', 'past', 'deals', 'reference')):
        raise ValueError(f'Stale panel report in {folder}')
    controls, candidates = {}, {}
    for row in rows:
        key = row['index'], row['corp'], row['runner']
        outcome = row['outcome']
        if type(outcome.get('steps')) is not int or outcome['steps'] <= 0:
            raise ValueError(f'Missing step count in {folder} at {key}')
        target = candidates if 'net' in key[1:] else controls
        target[key] = outcome
    panel = Panel(folder, settings.pop('checkpoint'), deals, candidates)
    return panel, settings, controls


def _same(left, right, label):
    for key in sorted(left.keys() | right.keys()):
        if left.get(key) != right.get(key):
            raise ValueError(f'{label} differ at deal {key[0]} ({key[1]} vs {key[2]})')


def _pp(result):
    bounds = result['paired95']
    return dict(delta_pp=100 * result['delta'], paired95_pp=[100 * b for b in bounds] if bounds else None)


def _stage(lane, stage, panels, initial):
    baseline = panels.get('none')
    changes = {}
    if baseline:
        for arm, panel in panels.items():
            if arm == 'none':
                continue
            if arm == 'detached' or panel.checkpoint == baseline.checkpoint or (lane == 'scratch' and not stage):
                _same(panel.candidates, baseline.candidates, f'{lane}/{stage} {arm} and none outcomes')
            # The initial panels can legitimately share an identical file.
            # compare_panels expects exactly one treatment to have changed.
            if panel.checkpoint != baseline.checkpoint:
                comparison = compare_panels(panel.folder, baseline.folder)
                changes[arm] = {(r['seat'], r['group']): _pp(r) for r in comparison['rows']}
    for seat in SIDES:
        for group in GROUPS:
            opponents = TRANSFER if group == 'transfer' else (group,)
            row = dict(lane=lane, stage=stage, seat=seat, group=group)
            for arm, panel in panels.items():
                stats = paired(panel.deals, seat, opponents)
                row[arm] = dict(wins=stats['wins'], rate=stats['rate'], games=stats['games'])
                if stage and arm in initial:
                    row[arm]['since_zero'] = _pp(difference(panel.deals, initial[arm].deals, seat, opponents))
                if baseline and arm != 'none':
                    row[arm + '_minus_none'] = (changes[arm][seat, group] if arm in changes
                                               else dict(delta_pp=0., paired95_pp=None))
            yield row


def curve(root):
    if not root.is_dir():
        raise ValueError(f'Missing study directory {root}')
    folders = _folders(root)
    stages = sorted({s for _, _, s in folders})
    reference = controls = None
    pending, rows, verified = [], [], []
    for lane in LANES:
        initial = {}
        for stage in stages:
            panels = {}
            for arm in ARMS:
                result = _panel(folders.get((lane, arm, stage)))
                name = f'{lane}/{arm}/{stage}'
                if not result:
                    pending.append(name)
                    continue
                panel, settings, outcomes = result
                if reference is None:
                    reference, controls = settings, outcomes
                elif settings != reference:
                    raise ValueError(f'Unmatched panel settings for {name}')
                # Includes both ordered lists, identities and family labels on
                # every deal. Legacy logs lack per-opponent control checksums.
                _same(outcomes, controls, f'{name} control outcomes')
                panels[arm] = panel
            if panels:
                if stage == 0:
                    initial = panels
                rows.extend(_stage(lane, stage, panels, initial))
                if 'none' in panels and 'detached' in panels:
                    verified.append(dict(lane=lane, stage=stage, controls=len(controls),
                                         candidates=len(panels['none'].candidates)))
    return dict(deals=reference['games'] if reference else None, rows=rows,
                detached_verified=verified, pending=pending)


def display(report):
    if not report['rows']:
        print('No complete development panels yet.')
    else:
        print(f"Matched development panels with {report['deals']} deals per seat and opponent.")
        print('Transfer averages Medium, Guarded and frozen Past. Hard is separate.')
        print('Changes are percentage points. Approximate paired 95% intervals appear when effects vary.')
        print(f"{'Lane':10} {'Stage':>7} {'Seat':6} {'Opponent':8} {'None':>7} {'Shared':>7} "
              f"{'Detached':>8}  Shared minus none")
    for row in report['rows']:
        rates = [f"{row[a]['rate']:.1%}" if a in row else '-' for a in ARMS]
        effect = row.get('shared_minus_none')
        change = f"{effect['delta_pp']:+.1f}" if effect else '-'
        if effect and effect['paired95_pp']:
            lo, hi = effect['paired95_pp']
            change += f' [{lo:+.1f}, {hi:+.1f}]'
        print(f"{row['lane']:10} {row['stage']:7} {row['seat']:6} {row['group']:8} "
              f"{rates[0]:>7} {rates[1]:>7} {rates[2]:>8}  {change}")
    for pair in report['detached_verified']:
        print(f"{pair['lane']} stage {pair['stage']} matched detached to none on "
              f"{pair['candidates']} challenger and {pair['controls']} control outcomes including steps.")
    if report['pending']:
        print('Pending panels', ', '.join(report['pending']))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--json', action='store_true')
    args = parser.parse_args()
    try:
        result = curve(args.directory)
        if args.json:
            print(json.dumps(result, allow_nan=False))
        else:
            display(result)
    except (OSError, KeyError, ValueError, TypeError) as exc:
        parser.error(str(exc))
