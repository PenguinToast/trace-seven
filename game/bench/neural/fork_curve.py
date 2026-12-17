"""Compare completed scale forks from a common anchor on matched development deals.

The intervention is specific to each independent learner. Compare every
scheduled evaluation by seat, separating Hard from the transfer opponents.
Intervals quantify uncertainty over deals for this pair of trained models.
They do not cover variation from repeating training with other seeds.
"""
import argparse
import json
import math
from pathlib import Path
import shutil
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import difference
from panel import digest
from scorecard import FINAL, SIDES, TRANSFER, digest as is_digest, evaluate, load, paired, read_rows


TREATMENTS = {'scratch': ('scratch_style', 0.), 'imitation': ('imitation_lr_scale', 1.)}


def read(path):
    return json.loads(path.read_text(encoding='utf8'))


def common(fixed):
    return {k: v for k, v in fixed.items() if k not in ('lane', 'scratch_style', 'imitation_lr_scale')}


def panel(root, fixed, lane, end, checkpoint):
    name = f'{lane}-{end:06d}'
    info = read(root / (name + '-dev.json'))
    if ((info['lane'], info['end']) != (lane, end) or Path(info['report']).name != info['report']
            or not info['report'].startswith(name + '-panel-')
            or ('initial_from' in info and end != fixed['anchor']['games'])):
        raise ValueError(f'Mislabeled panel for {name}')
    folder = root / info['report']
    rows = list(read_rows([folder / (o + '.jsonl') for o in FINAL]))
    settings, deals, opponents = load(rows, 0, fixed['evaluation'], False)
    expected = dict(checkpoint=checkpoint, past=fixed['rival'], pool='dev', seed=17,
                    deals=fixed['training'] + '-development', sample=True, selective=True, manual=False,
                    version=2, search=0, refinement=None, routes=False, split_controls=True)
    for key in ('workers', 'parallel', 'groups', 'binary', 'headless', 'deterministic', 'temperature'):
        expected[key] = fixed[key]
    if (set(opponents) != set(FINAL) or any(settings[k] != v for k, v in expected.items())
            or not all(row.get('control_key') for row in rows)):
        raise ValueError(f'Unexpected field, controls or checkpoint for {name}')
    settings.pop('checkpoint')
    # The control checksums in settings include complete outcomes and step
    # counts. Also bind every candidate to the original list assignment.
    field = settings, [(d.identities, d.lists, d.labels) for d in deals]
    return folder, rows, field, deals


def initial_panel(source, destination, fixed, lane, checkpoint):
    """Copy only a verified pre-training measurement into a second fork."""
    origin = read(source / 'experiment.json')['fixed']
    if (common(origin) != common(fixed) or origin.get('lane', lane) != lane
            or checkpoint != fixed['anchor']['models'][lane]):
        raise ValueError('Starting panels require the same anchor, inputs and settings')
    folder, rows, _, _ = panel(source, fixed, lane, fixed['anchor']['games'], checkpoint)
    report = evaluate(rows, games=fixed['evaluation'], details=True)
    if read(folder / 'report.json') != report:
        raise ValueError('Starting report differs from recorded games')
    shutil.copytree(folder, destination)
    return report


def history(root, plan, lane):
    """Verify every block, including intermediate checkpoints without panels."""
    fixed = plan['fixed']
    start = first = fixed['anchor']['games']
    steps = [s for s in plan['steps'] if s['lane'] == lane]
    if not steps or not steps[-1]['evaluate']:
        raise ValueError('Expected a complete planned fork ending in evaluation')
    block = steps[0]['end'] - first
    if block <= 0 or first < 2 * block or first % block or block % fixed['games']:
        raise ValueError('Invalid anchor or block size')
    panels = {first: fixed['anchor']['models'][lane]}
    if not all(is_digest(v) for v in (panels[first], fixed['anchor']['past'][lane], fixed['anchor']['parent'])):
        raise ValueError('Unverified anchor')
    protocol = []
    for step in steps:
        end = step['end']
        file = root / f'{lane}-{end:06d}.pt'
        record = read(file.with_suffix('.json'))
        if (step['start'] != start or end != start + block or step['past'] != start - block
                or any(record[k] != v for k, v in step.items())
                or record.get('past_style', 0.) != step.get('past_style', 0.)
                or record['scheduled'] != block or record['incomplete'] != 0
                or record['sha256'] != digest(file)):
            raise ValueError(f'Unverified or incomplete training block {file}')
        assignments = record['assignments']
        if len(assignments) * fixed['games'] != block or not all(is_digest(a) for a in assignments):
            raise ValueError(f'Incomplete assignments in {file}')
        scale = fixed.get('imitation_lr_scale', 1.) if lane == 'imitation' else 1.
        style = fixed.get('scratch_style', 0.) if lane == 'scratch' else 0.
        rate = (.00012 if lane == 'scratch' else .000008 * scale) * (1 + start / 16384) ** -.5
        if (not math.isfinite(rate) or rate <= 0 or not math.isfinite(style) or style < 0
                or step['lr'] != rate or step.get('past_style', 0.) != style):
            raise ValueError(f'Incorrect treatment in {file}')
        protocol.append((dict(step, lr=0., past_style=0.), assignments))
        if step['evaluate']:
            panels[end] = record['sha256']
        start = end
    return protocol, panels


def compare(base, fork, lane=None):
    roots = base, fork
    plans = [read(root / 'experiment.json') for root in roots]
    a, b = [p['fixed'] for p in plans]
    if not a.get('anchor') or common(a) != common(b) or not a['deterministic']:
        raise ValueError('Require matching deterministic forks with the same anchor and settings')
    lanes = [s for s in TREATMENTS if all(f.get('lane', s) == s for f in (a, b))]
    if lane:
        if lane not in lanes:
            raise ValueError('Missing requested learner in at least one fork')
        lanes = [lane]
    first = a['anchor']['games']
    report = dict(start=first, deals=a['evaluation'], lanes={})
    for learner in lanes:
        key, default = TREATMENTS[learner]
        before, after = a.get(key, default), b.get(key, default)
        if before == after:
            continue
        left, right = [history(root, p, learner) for root, p in zip(roots, plans)]
        if left[0] != right[0]:
            raise ValueError('Mismatched schedules or training assignments')
        comparisons = []
        report['lanes'][learner] = dict(treatment=key, before=before, after=after, rows=comparisons)
        for end in left[1]:
            _, old_rows, old_field, old = panel(base, a, learner, end, left[1][end])
            _, new_rows, new_field, new = panel(fork, b, learner, end, right[1][end])
            if end == first:
                if old_rows != new_rows:
                    raise ValueError('Initial evaluation games differ')
                initial, field = old, old_field
                continue
            if field != old_field or field != new_field:
                raise ValueError('Development settings, controls or lineups changed')
            for seat in SIDES:
                for group in ('transfer', *TRANSFER, 'hard'):
                    rivals = TRANSFER if group == 'transfer' else (group,)
                    start, control, treatment = [paired(games, seat, rivals) for games in (initial, old, new)]
                    comparisons.append(dict(end=end, seat=seat, group=group, games=control['games'],
                                            initial=start['wins'], baseline=control['wins'], fork=treatment['wins'],
                                            baseline_rate=control['rate'], fork_rate=treatment['rate'],
                                            **difference(new, old, seat, rivals)))
    if not report['lanes']:
        raise ValueError('No common learner with a changed treatment')
    return report


def display(report):
    print(f"Start at {report['start']:,} games. Matched development deals per opponent: {report['deals']}")
    print('Changes in percentage points, paired 95% intervals clustered by deal.')
    for lane, trial in report['lanes'].items():
        print(f"{lane}  {trial['treatment']}  {trial['before']:g} to {trial['after']:g}")
        print(' End   Seat    Group     Games Start  Base  Fork  Change [95%]')
        for r in trial['rows']:
            lo = r['paired95']
            interval = f' [{100*lo[0]:+.1f}, {100*lo[1]:+.1f}]' if lo else ''
            print(f"{r['end']:6} {r['seat']:7} {r['group']:9} {r['games']:5} {r['initial']:5} "
                  f"{r['baseline']:5} {r['fork']:5} {100*r['delta']:+6.1f}{interval}")


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('baseline', type=Path)
    parser.add_argument('fork', type=Path)
    parser.add_argument('--lane', choices=TREATMENTS)
    parser.add_argument('--json', action='store_true')
    args = parser.parse_args()
    try:
        output = compare(args.baseline, args.fork, args.lane)
    except (ValueError, TypeError, KeyError, OSError) as exc:
        parser.error(str(exc))
    if args.json:
        print(json.dumps(output, allow_nan=False))
    else:
        display(output)
