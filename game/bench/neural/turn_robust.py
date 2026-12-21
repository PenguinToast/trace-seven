"""Assess the E1212 / E1214 comparisons under family-level resampling.

Read completed development grids only. Use the registered family and deck
order, then keep both policies and all opponents together on each pairing.
"""
from argparse import ArgumentParser
import json
from pathlib import Path
import shutil
import subprocess
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from controls import reference_hash
from response_grid import ORDER, support, resample, _summaries
from turn_blind import FIELD, HERE, digest, encode, inputs, regular, report, require, write


def families():
    """Recreate the exact development registration order from the E1212 referee."""
    js = """import { setup } from './bench/neural/sim.ts'
const start = setup({pool:'dev', seed:'turn-replan-e1212-shared-a', version:2,
  profiles:{net:'manual-compact-9-pass'},manual:true,headless:true,
  games:72,parallel:72,workers:1,shard:0,maxSteps:3000})
console.log(JSON.stringify(Array.from({length:144}, (_,i) => {
  const {corp,runner} = start(i)
  return [corp,runner]
})))"""
    raw = subprocess.check_output([shutil.which('bun'), '--no-install', '--no-env-file', '-e', js],
                                  cwd=HERE.parents[1])
    pairs = json.loads(raw)
    ordered = [(tuple(d['name'] for d in pair), tuple(d['identity'] for d in pair),
                tuple(support.digest([d['identity'], sorted(d['cards'].items())])[:16] for d in pair))
               for pair in pairs]
    require(support.digest(ordered) == ORDER, 'Changed registration order')
    return [(tuple(label.rsplit('-', 1)[0] for label in names), (ids, lists)) for names, ids, lists in ordered]


def analyze(keys, wins):
    """wins[registration, grid, rival, arm] in sample, first, adaptive, coin order."""
    require(len(keys) == 144 and wins.shape == (144, 2, 3, 4) and np.isin(wins, (0, 1)).all(),
            'Incomplete result array')
    require(support.digest(sorted(keys)) == support.GRID, 'Changed family grid')
    weights = resample(keys, draws=10000)
    panels = {}
    for group, enemies in [('all', FIELD), ('transfer', FIELD[:2]), *((f, (f,)) for f in FIELD)]:
        field = wins[:, :, [FIELD.index(f) for f in enemies], :]
        sample, first, adaptive, coin = field.mean(axis=(1, 2)).T
        contrasts = dict(revised=adaptive-first, standalone=adaptive-sample, ranking=adaptive-coin)
        estimates = _summaries(keys, weights, contrasts)
        for name, a, b in [('revised', 2, 1), ('standalone', 2, 0), ('ranking', 2, 3)]:
            estimates[name]['by_grid_pp'] = (100*(field[:, :, :, a].mean(axis=(0, 2))
                                                    -field[:, :, :, b].mean(axis=(0, 2)))).tolist()
        panels[group] = estimates
    return panels


def sensitivity(directory):
    data, keys = report(directory), families()
    wins = np.full((144, 2, 3, 4), -1)
    for j, grid in enumerate(('a', 'b')):
        parent = inputs(directory, grid)
        other = directory/f'turn-blind-e1214-{grid}'
        raw = regular(parent/'result.json').read_bytes()
        record = regular(other/'complete.json').read_bytes()
        require(digest(raw) == data['parent']['results'][grid] and digest(record) == data['controls'][grid],
                'Different source grids')
        result = json.loads(raw)
        require(result['evidence']['reference'] == reference_hash(), 'Different registration source')
        for key, sha in json.loads(record).items():
            a, b = regular(parent/key).read_bytes(), regular(other/key).read_bytes()
            require(digest(a) == result['files'][key] and digest(b) == sha, 'Changed evidence')
            for row, coin in zip(json.loads(a), json.loads(b)['records'], strict=True):
                arms = (row['sample'], row['first'], row['adaptive'], coin)
                wins[row['index'], j, FIELD.index(row['corp'])] = [item['winner'] == 'runner' for item in arms]
    panels = analyze(keys, wins)
    for field, item in panels.items():
        a, b = data['parent']['panels'][field], data['panels'][field]
        require([round(item[k]['pp'], 2) for k in ('revised', 'standalone', 'ranking')] ==
                [x['pp'] for x in (a['revisions'], a['adaptive'], b['adaptive_vs_coin'])], 'Contradictory scores')
    return dict(data, families=panels)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    cli.add_argument('--output', type=Path, help='Save one immutable, compact report')
    args = cli.parse_args()
    data = sensitivity(args.directory)
    if args.output:
        # JSON represents the histogram's numeric keys as strings.
        write(args.output, json.loads(encode(data)))
        require(regular(args.output).read_bytes() == encode(data), 'Different canonical bytes')
        print(digest(encode(data)))
    else:
        print(encode(data).decode())
