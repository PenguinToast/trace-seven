"""E845. Test agreement between E712 Scratch trajectories without new training.

Use --check and --evaluate from game/ with E638's one-thread CPU environment.
With no arguments validate the complete evidence without playing any games.
"""
import argparse
import json
import math
from pathlib import Path
import sys
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_exchange import exclusive
import anchor_panels as archive
import compact_consensus as adapter
from dual_report import require
import exchange_panels as panels
from natural_panels import hard_reference
from runner_panels import compare

ROOT = Path('.neural/consensus-e845')


class Consensus(archive.Point):
    def panel(self, arm):
        return ROOT/(arm+'-graph')


def candidate(parent, *, publish):
    paths = [parent.checkpoint(a).resolve() for a in 'ab']
    manifest = ROOT/'pair.pt'
    hashes = [parent.fingerprint(a) for a in 'ab']
    schema = torch.load(paths[0], weights_only=True, map_location='cpu', mmap=True)['schema']
    expected = adapter.definition(schema, hashes, panels.PAST_SHA)
    if publish and not manifest.exists():
        with manifest.open('xb') as out:
            torch.save(expected, out)
    require(torch.load(manifest, weights_only=True, map_location='cpu') == expected, 'Changed composite')
    sha = panels.training.digest(manifest)
    return Consensus('pair', dict.fromkeys('ab', manifest), dict.fromkeys('ab', sha)), paths


def evaluate(pair, paths):
    original = panels.command

    def command(*args, **kwargs):
        cmd = original(*args, **kwargs)
        require(cmd[:3] == [sys.executable, '-IB', 'bench/neural/panel.py'], 'Changed frozen launcher')
        return [sys.executable, '-IB', adapter.__file__, *map(str, paths), *cmd[3:]]

    with patch.object(panels, 'command', command):
        panels.evaluate(pair, grid=archive.Grid)


def agreement(pair):
    # Summarize only the actual voluntary menus visited by the composite.
    from scorecard import FINAL
    bins = {seat+'_'+phase: [] for seat in ('corp', 'runner') for phase in ('main', 'other')}
    for arm in 'ab':
        for rival in FINAL:
            log = (pair.panel(arm)/(rival+'.log')).read_text().splitlines()
            stats, = [row['disagreement'] for row in map(json.loads, log) if 'disagreement' in row]
            require(stats.keys() == bins.keys(), 'Incomplete comparison')
            for key, row in stats.items():
                require(0 <= row['different_top'] <= row['choices'] and 0 <= row['mean_tv'] <= 1.,
                        'Invalid disagreement')
                bins[key].append(row)
    result = {}
    for name, rows in bins.items():
        count = sum(r['choices'] for r in rows)
        different = sum(r['different_top'] for r in rows)
        result[name] = dict(choices=count, different_top=different, rate=different/count,
                            mean_tv=math.fsum(r['mean_tv']*r['choices'] for r in rows)/count)
    return result


def report(*, check=False, play=False):
    points, _, fields = archive.setup(anchor=False, launch=check or play)
    parent = points['parent']
    rows, seconds = {}, {}
    rows['parent'], seconds['parent'] = archive.read(parent, fields)
    if check or play:
        ROOT.mkdir(exist_ok=True)
        with exclusive(ROOT/'panels.lock'):
            pair, paths = candidate(parent, publish=True)
            from model import load
            schema = torch.load(pair.checkpoint('a'), weights_only=True, map_location='cpu')['schema']
            adapter.load_pair(pair.checkpoint('a'), paths, panels.PAST_SHA, schema, torch.device('cpu'), load)
            if play:
                evaluate(pair, paths)
    else:
        pair, _ = candidate(parent, publish=False)
    result = dict(method='mean logits', temperature=.6, parent=parent.hashes, pair=pair.hashes,
                  grids={a: f['deals'] for a, f in fields.items()}, panel_s=seconds,
                  note='Paired against A on grid A and B on grid B. Each opening has one solo comparator.')
    if not check:
        rows['pair'], seconds['pair'] = archive.read(pair, fields)
        result.update(change=compare(rows, 'parent', 'pair'), controls=hard_reference(rows['pair']),
                      disagreement=agreement(pair))
    return result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    group = cli.add_mutually_exclusive_group()
    group.add_argument('--check', action='store_true')
    group.add_argument('--evaluate', action='store_true')
    args = cli.parse_args()
    print(json.dumps(report(check=args.check, play=args.evaluate), allow_nan=False))
