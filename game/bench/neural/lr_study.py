"""Compare two independent development repeats of the Imitation learning-rate fork.

All changes are paired on the same deals within a repeat. Intervals describe
deal variation for these checkpoints. The cross-repeat flags are exploratory
direction checks on Medium, Guarded and Past only.
"""
import argparse
import json
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import difference
from fork_curve import compare, panel, read, rollouts
from panel import digest
from scale import schedule, verified_block
from scorecard import SIDES, TRANSFER, paired

START, BLOCK = 131072, 2048
END = START + 2 * BLOCK
SCALES = (2, 6, 12)
LANE = 'imitation'


def checkpoint(root, fixed, step, previous):
    """Bind the optimizer rate and training log to the checkpoint bytes."""
    path = root / f"imitation-{step['end']:06d}.pt"
    state, info = verified_block(path, fixed, step, previous)
    groups = state['optimizer']['param_groups']
    if (state['config'] != fixed['config'] or not groups
            or any(group['lr'] != step['lr'] for group in groups)):
        raise ValueError(f'Wrong architecture or optimizer rate for {path}')
    return info, (state['schema'], state['catalog_hash'])


def parent_anchor(parent, fixed):
    file = parent / 'experiment.json'
    plan = read(file)
    origin, anchor = plan['fixed'], fixed['anchor']
    if (anchor['games'] != START or anchor['parent'] != digest(file) or anchor['source'] != origin['source']
            or any(origin[k] != fixed[k] for k in ('config', 'imitation'))
            or anchor.get('parent_rival', fixed['rival']) != origin['rival']
            or origin.get('imitation_lr_scale') != SCALES[0]):
        raise ValueError('Expected the shared 131072-game long-e parent')
    previous = schema = None
    for key, end in [('past', START - BLOCK), ('models', START)]:
        step, = [s for s in plan['steps'] if s['lane'] == LANE and s['end'] == end]
        info, current = checkpoint(parent, origin, step, previous)
        if (step['start'] != end - BLOCK or info['sha256'] != anchor[key][LANE]
                or (schema is not None and schema != current)):
            raise ValueError(f'Wrong parent checkpoint at {end}')
        previous, schema = info['step'], current
    return previous, schema


def stability(path, info):
    log = path.with_name(info['log'])
    epochs = [row['ppo'] for line in log.read_text(encoding='utf8').splitlines() if line.startswith('{')
              and 'ppo' in (row := json.loads(line))]
    kl = [e['behavior_kl'] for e in epochs]
    clips = [e['clip_fraction'] for e in epochs if 'clip_fraction' in e]
    if (not math.isfinite(info['seconds']) or info['seconds'] <= 0
            or any(not math.isfinite(v) or v < 0 for v in kl)
            or (clips and len(clips) != len(epochs)) or any(not 0 <= c <= 1 for c in clips)):
        raise ValueError(f'Invalid timing or PPO diagnostics for {log}')
    return dict(end=info['end'], lr=info['lr'], seconds=info['seconds'], past_sha256=info['past_sha256'],
                max_kl=max(kl), final_kl=kl[-1], max_clip=max(clips) if clips else None,
                final_clip=clips[-1] if clips else None)


def training(root, plan, scale, previous, schema):
    fixed = plan['fixed']
    expected = list(schedule(END, BLOCK, scale, lane=LANE, at=START))[-2:]
    if (fixed.get('lane') != LANE or fixed.get('imitation_lr_scale') != scale or plan['steps'] != expected
            or fixed.get('ready_ms') is not None or fixed.get('deterministic') is not True
            or not 1 <= fixed['groups'] <= fixed['workers'] or fixed.get('archive_lag')):
        raise ValueError(f'Expected synchronous {scale}x Imitation with two blocks in {root}')
    blocks = []
    for step, kind in zip(expected, ('past', 'models'), strict=True):
        info, current = checkpoint(root, fixed, step, previous)
        path = root / f"imitation-{step['end']:06d}.json"
        metrics = read(path)
        if (metrics.get('past_sha256') != fixed['anchor'][kind][LANE]
                or fixed['rival'] in (metrics['past_sha256'], info['sha256'], fixed['imitation'])):
            raise ValueError(f'Wrong training opponent or reserved rival reused in {path}')
        if current != schema or metrics['incomplete'] or 'dispatch_sha256' in metrics:
            raise ValueError(f'Unexpected schema, incomplete block or asynchronous dispatch in {path}')
        previous = info['step']
        blocks.append(stability(path, metrics))
    return dict(scale=scale, blocks=blocks, seconds=sum(b['seconds'] for b in blocks),
                checkpoint=info['sha256'], rows=[]), rollouts(root, plan, LANE)[0]


def pp(row):
    bounds = row['paired95']
    return dict(pp=100 * row['delta'], paired95_pp=[100 * x for x in bounds] if bounds else None)


def repeat(roots, plans, previous, schema):
    arms, first = zip(*(training(root, plan, scale, previous, schema)
                        for root, plan, scale in zip(roots, plans, SCALES, strict=True)), strict=True)
    if len(set(first)) != 1:
        raise ValueError('First rollout changed before the first optimizer update')
    fixed = plans[0]['fixed']
    initial = panel(roots[0], fixed, LANE, START, fixed['anchor']['models'][LANE])[-1]
    for root, arm in zip(roots, arms, strict=True):
        control = root == roots[0]
        if not control:
            trial = compare(roots[0], root, LANE)['lanes'][LANE]
            if trial['treatment'] != 'imitation_lr_scale':
                raise ValueError('Only the learning rate may change')
            treatment = {(r['seat'], r['group']): pp(r) for r in trial['rows']}
        final = panel(root, fixed, LANE, END, arm['checkpoint'])[-1]
        for seat in SIDES:
            for group in ('transfer', *TRANSFER, 'hard'):
                rivals = TRANSFER if group == 'transfer' else (group,)
                old = paired(initial, seat, rivals)['wins']
                result = paired(final, seat, rivals)
                arm['rows'].append(dict(seat=seat, group=group, games=result['games'], initial=old,
                                        wins=result['wins'], wins_per_hour=(result['wins'] - old)*3600/arm['seconds'],
                                        vs_initial=pp(difference(final, initial, seat, rivals)),
                                        vs_control=None if control else treatment[seat, group]))
    return dict(training=fixed['training'], first_rollout=first[0], arms=arms)


def study(roots, parent=Path('.neural/long-e')):
    if len(roots) != 6:
        raise ValueError('Expected two sets of three forks')
    plans = [read(root / 'experiment.json') for root in roots]
    fixed = [plan['fixed'] for plan in plans]
    shared = [{k: v for k, v in f.items() if k not in ('training', 'imitation_lr_scale')} for f in fixed]
    if any(settings != shared[0] for settings in shared):
        raise ValueError('All six forks must share the same source, parent, reserved rival and settings')
    a, b = fixed[0]['training'], fixed[3]['training']
    if (not a or not b or a == b or [f['training'] for f in fixed] != [a]*3 + [b]*3):
        raise ValueError('Use matching deal prefixes within each repeat and distinct prefixes across repeats')
    previous, schema = parent_anchor(parent, fixed[0])
    repeats = [repeat(roots[i:i+3], plans[i:i+3], previous, schema) for i in (0, 3)]
    if repeats[0]['first_rollout'] == repeats[1]['first_rollout']:
        raise ValueError('Repeats reused an initial training rollout')
    flags = []
    for index, scale in enumerate(SCALES):
        transfer = [row for rep in repeats for row in rep['arms'][index]['rows'] if row['group'] == 'transfer']
        flags.append(dict(scale=scale, vs_initial=all(row['vs_initial']['pp'] > 0 for row in transfer),
                          vs_control=all(row['vs_control']['pp'] > 0 for row in transfer) if index else None))
    return dict(start=START, end=END, parent=fixed[0]['anchor']['parent'], rival=fixed[0]['rival'],
                repeats=repeats, exploratory_transfer_both_seats_both_repeats=flags)


def display(report):
    def interval(gain):
        if gain is None:
            return 'control'
        ci = gain['paired95_pp']
        return f"{gain['pp']:+.2f}" + (f' [{ci[0]:+.2f}, {ci[1]:+.2f}]' if ci else ' [n/a]')

    print('Matched gains in percentage points with deal-clustered 95% intervals. '
          'Wins/h counts additional panel wins over the anchor per training hour.')
    for label, rep in zip('AB', report['repeats'], strict=True):
        print(f"Repeat {label}  {rep['training']}  {START} to {END}")
        for arm in rep['arms']:
            print(f"  {arm['scale']}x  {arm['seconds']:.2f}s")
            for b in arm['blocks']:
                clip = 'n/a' if b['max_clip'] is None else f"{b['max_clip']:.5f}/{b['final_clip']:.5f}"
                print(f"  {b['end']}  lr {b['lr']:.6g}  {b['seconds']:.2f}s  "
                      f"KL max/final {b['max_kl']:.6f}/{b['final_kl']:.6f}  clip max/final {clip}")
            print('  Seat    Group     Start   Wins/Games   Wins/h   vs start                vs 2x')
            for r in arm['rows']:
                print(f"  {r['seat']:7} {r['group']:9} {r['initial']:5}  {r['wins']:5}/{r['games']:<5} "
                      f"{r['wins_per_hour']:+7.1f}   {interval(r['vs_initial']):23} {interval(r['vs_control'])}")
    print('Exploratory positive transfer in both seats and repeats, excluding Hard')
    for flag in report['exploratory_transfer_both_seats_both_repeats']:
        print(f"  {flag['scale']}x  vs start {flag['vs_initial']}  vs 2x {flag['vs_control']}")


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('controlA', 'smallA', 'largeA', 'controlB', 'smallB', 'largeB'):
        parser.add_argument(name, type=Path)
    parser.add_argument('--parent', type=Path, default=Path('.neural/long-e'))
    parser.add_argument('--json', action='store_true')
    args = parser.parse_args()
    try:
        report = study([args.controlA, args.smallA, args.largeA, args.controlB, args.smallB, args.largeB],
                       args.parent)
    except (ValueError, RuntimeError, TypeError, KeyError, OSError) as exc:
        parser.error(str(exc))
    if args.json:
        print(json.dumps(report, allow_nan=False))
    else:
        display(report)
