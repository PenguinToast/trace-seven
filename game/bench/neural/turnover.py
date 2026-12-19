"""E430. Did later Scratch training gain and lose wins on the same openings?

From game/: python -B bench/neural/turnover.py [--root .neural] [--json] [--ordered]
Use the original verified dev archives only. Checkpoint bytes are hashed, never
deserialized. E398 shares each grid between two learners. The four E392/E383
control grids are a separate, shorter-window sensitivity check.
"""
import argparse
from dataclasses import dataclass
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from heads_replicates import read_archive
from scorecard import SIDES, load


# Compressed archive SHA-256s from curve.verified.json (E422),
# rotation.verified.json (E412) and the E396 verified control summary.
SOURCES = {
    'cloud-curve-e398': {
        'curve-a': '1423d04ab53c0ac5c3d12746f5703c4e06e8f74df102e68bf326824e75e39009',
        'curve-b': '147a27a4ba1d95a17d0490bb91f646a96e6c099633a9bfc5ee575eafe516c289'},
    'cloud-rotation-e392': {
        'rotation-a': '2f19287f39fef23edf659b36fe011a265ade1517b3d9107fb75745da3caa7808',
        'rotation-b': 'f912f696e47361956386fb69288b27ebcda07118f6d4753761acea1eeeea91e2'},
    'cloud-compact-recent-e383': {
        'recent-i': 'e931cf253709ecb1e87dbee701a3a306888bc667fec5f79ce8bbc6be7c6afaaf',
        'recent-j': '278da2641497e226b138d8a0a8c109260681e64023e5da2f5135ab764cdb6875'},
}
# Independent E428 replication, two learners per fresh grid, common transfer.
ORDERED = {
    'ppo-428-a': '52965d57717712d8ae4c5b140d497a4ea5a26c84bd7444d770a24e77c4cf0ffd',
    'ppo-428-b': 'c65cc6cad44c9f4f315fdf5fdf11e1108462f88b6f29fde9d16c07939c311ac8'}
PARENT = '5bf66678dd7cb15d7ea410abc8376f41cb47396deba8b77e3b4d7a2d71b9667c'
RIVALS = ('medium', 'guarded', 'past')


@dataclass
class Grid:
    lineup: list
    families: np.ndarray  # seat x opening
    steps: np.ndarray  # direct transfer only, seat x rival x opening
    before: np.ndarray  # lane x seat x rival x opening
    after: np.ndarray


def panel(rows, name, checkpoint, games=144):
    """Join by index and pilots, independent of file order. Reject incomplete panels."""
    settings, deals, rivals = load(rows, 0, games, False)
    require(settings['pool'] == 'dev' and settings['deals'] == name+'-dev'
            and settings['checkpoint'] == checkpoint and set(rivals) == set(RIVALS)
            and not any(d.capped for d in deals), 'Unexpected development panel')
    wins = np.zeros((2, len(RIVALS), games), dtype=int)
    steps = np.zeros_like(wins)
    for row in rows:
        pilots = row['corp'], row['runner']
        if 'net' in pilots:
            seat = pilots.index('net')
            key = seat, RIVALS.index(pilots[1-seat]), row['index']
            wins[key] = row['outcome']['winner'] == SIDES[seat]
            steps[key] = row['outcome']['steps']
    require((steps > 0).all(), 'Missing game duration')
    lineup = [(d.identities, d.lists, d.labels) for d in deals]
    return lineup, wins, steps


def read_grid(root, name, sha):
    paths = list(root.glob('attempt-*/'+name+'.tar.gz'))
    require(len(paths) == 1, 'Expected one original archive for '+name)
    curve = name.startswith('curve-') or name in ORDERED
    job = dict(name=name, outputs=['.neural/'+name, '.neural/'+name+'-controls'])
    files, hashes = read_archive(paths[0], job, sha, extended=True, curve=curve)
    require(hashes['scratch.pt'] == PARENT, 'Changed transfer checkpoint')

    def read(label, checkpoint):
        rows = [json.loads(line) for rival in RIVALS
                for line in files[f'{label}/{rival}.jsonl'].splitlines()]
        return panel(rows, name, checkpoint)

    lineup, _, steps = read('direct', PARENT)
    families = np.array([[label.rsplit('-', 1)[0] for label in labels] for _, _, labels in lineup])
    require(len(set(map(tuple, families))) == 144 and all(len(set(f)) == 12 for f in families.T),
            'Expected one complete family grid')

    def outcomes(n):
        group = []
        for lane in (('lane0', 'lane1') if curve else ('control',)):
            order, wins, _ = read(f'{lane}-{n}', hashes[f'{lane}/{n-1:04d}.pt'])
            require(order == lineup, 'Changed opening registrations')
            group.append(wins)
        return np.stack(group)

    return Grid(lineup, families.T, steps, outcomes(16), outcomes(40 if curve else 32))


def correlation(a, b):
    if a.std() and b.std():
        return round(float(np.corrcoef(a.ravel(), b.ravel())[0, 1]), 4)
    return None


def thirds(change, steps):
    """Sort each opponent separately by pre-training duration, breaking ties by deal index."""
    order = steps.argsort(kind='stable')
    ordered = np.take_along_axis(change, order[None], axis=2)
    return ordered.reshape(-1, 3, steps.shape[1]//3).sum(axis=(0, 2)).tolist()


def measure(grid, other, seat):
    require(grid.lineup == other.lineup, 'Cannot transfer duration ranks across changed registrations')
    i = SIDES.index(seat)
    a, b = grid.before[:, i], grid.after[:, i]
    change = (b-a)[:, :2]  # Medium and Guarded only. Keep Past separate.
    steps = grid.steps[i, :2]
    agreement = {}
    if len(change) == 2:
        x, y = change
        agreement = dict(correlation=correlation(x, y), common_gains=int(((x == 1) & (y == 1)).sum()),
                         common_losses=int(((x == -1) & (y == -1)).sum()), opposite=int((x*y < 0).sum()))
    # A single sampled index carries both rivals and all lanes. Conditional on this grid and learners.
    opening = change.mean(axis=(0, 1))
    sample = np.random.default_rng(430).choice(opening, size=(10000, len(opening))).mean(axis=1)
    return dict(games=change.size, before=int(a[:, :2].sum()), after=int(b[:, :2].sum()),
                gains=int((change > 0).sum()), losses=int((change < 0).sum()),
                paired95_pp=np.round(np.percentile(sample*100, [2.5, 97.5]), 2).tolist(),
                agreement=agreement, past_games=a[:, 2].size, past_gain=int((b-a)[:, 2].sum()),
                same_rival=thirds(change, steps), other_rival=thirds(change, steps[::-1]),
                other_grid=thirds(change, other.steps[i, :2]),
                families={side: {str(f): int(change[:, :, ids == f].sum()) for f in sorted(set(ids))}
                          for side, ids in zip(SIDES, grid.families, strict=True)})


def aggregate(rows):
    """Descriptive totals only. Never pool the opening intervals."""
    fields = ('games', 'before', 'after', 'gains', 'losses', 'past_games', 'past_gain',
              'same_rival', 'other_rival', 'other_grid')
    totals = {k: np.sum([row[k] for row in rows], axis=0).tolist() for k in fields}
    totals['families'] = {}
    for side in SIDES:
        names = sorted(rows[0]['families'][side])
        net = np.array([sum(row['families'][side][k] for row in rows) for k in names])
        rates = (net.sum()-net) * 100 / (totals['games'] * (1-1/len(names)))
        totals['families'][side] = dict(net=dict(zip(names, net.tolist(), strict=True)),
                                        omit_one_pp=np.round([rates.min(), rates.max()], 2).tolist())
    return totals


def report(root, *, ordered=False):
    grids = {}
    sources = {'cloud-ordered-curve-e428': ORDERED} if ordered else SOURCES
    for folder, pins in sources.items():
        pair = {key: read_grid(root/folder, key, sha) for key, sha in pins.items()}
        a, b = pair
        for name, other in ((a, b), (b, a)):
            grids[name] = {seat: measure(pair[name], pair[other], seat) for seat in SIDES}
    result = {}
    for seat in SIDES:
        rows = {name: grid[seat] for name, grid in grids.items()}
        if ordered:
            result[seat] = dict(grids=rows, e428=aggregate(list(rows.values())))
            continue
        main = aggregate([row for name, row in rows.items() if name.startswith('curve-')])
        controls = aggregate([row for name, row in rows.items() if not name.startswith('curve-')])
        correlations = {}
        for s in SIDES:
            x, y = main['families'][s]['net'], controls['families'][s]['net']
            require(x.keys() == y.keys(), 'Different families in the control studies')
            correlations[s] = correlation(np.array(list(x.values())), np.array([y[k] for k in x]))
        result[seat] = dict(grids=rows, e398=main, controls=controls, family_correlations=correlations)
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, default=Path('.neural'))
    parser.add_argument('--json', action='store_true')
    parser.add_argument('--ordered', action='store_true', help='Use the two E428 archives only')
    args = parser.parse_args()
    report_data = report(args.root, ordered=args.ordered)
    if args.json:
        print(json.dumps(report_data, indent=2, allow_nan=False))
    else:
        print('Medium + Guarded. E428 updates 16 to 40.' if args.ordered else
              'Medium + Guarded. E398 updates 16 to 40, fresh controls 16 to 32.')
        print('Grid        Seat    Games    Wins    Gained Lost  Lane r   Paired 95% pp within grid')
        for seat, data in report_data.items():
            for name, row in data['grids'].items():
                print(f"{name:11} {seat:7} {row['games']:4}   {row['before']}-{row['after']}   "
                      f"{row['gains']:4} {row['losses']:4}  {row['agreement'].get('correlation', '-')!s:7}  "
                      f"{row['paired95_pp']}")
            for group in (('e428',) if args.ordered else ('e398', 'controls')):
                r = data[group]
                print(f"{seat} {group} net wins by pre-training duration third "
                      f"(same rival {r['same_rival']}, other rival {r['other_rival']}, other grid {r['other_grid']})")
