"""Measure cancellation across 480 saved two-pass Scratch updates. CPU only.

From game/ run update_motion.py on the ordinary E686 → E689 → E699 chain.
Compare consecutive changes to lagged changes in parameter space. This
doesn't measure action probabilities, objective improvement or win rate.
"""
from collections import deque
from hashlib import sha256
import json
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from pool_update import load
from stream_fixture import require


def group(name):
    root = name.split('.')[0]
    # Encoded legal options enter the backbone before the policy/value split.
    if root in ('readout', 'policy'):
        return 'actor'
    if root in ('value', 'belief', 'effects'):
        return root
    return 'shared'


def measure(changes):
    """Lag cosines and net/summed squared displacement in disjoint 12-update windows."""
    parts = ('shared', 'actor', 'value')
    past = deque(maxlen=5)
    cosines = {g: {i: [] for i in (1, 2, 5)} for g in parts}
    windows = {g: [] for g in parts}
    total, energy = {}, {}
    for i, row in enumerate(changes):
        squares = {}
        for g in parts:
            change = row[g]
            square = squares[g] = torch.dot(change, change).item()
            require(0 < square < float('inf'), 'Invalid update')
            for lag, values in cosines[g].items():
                if lag <= len(past):
                    prior, norm = past[-lag]
                    values.append(torch.dot(prior[g], change).item() / (square * norm[g])**.5)
            if i % 12 == 0:
                total[g], energy[g] = change.clone(), square
            else:
                total[g].add_(change)
                energy[g] += square
            if i % 12 == 11:
                windows[g].append(torch.dot(total[g], total[g]).item() / energy[g])
        past.append((row, squares))
    result = {}
    for g, values in windows.items():
        require(values and len(cosines[g][1])+1 == 12*len(values), 'Incomplete block')
        result[g] = {**{f'lag{i}': sum(v)/len(v) for i, v in cosines[g].items()},
                     'energy': sum(values)/len(values), 'below_one': sum(x < 1 for x in values),
                     'blocks': len(values)}
    return result


def vectors(state, layout):
    require([(key, v.shape) for key, v in state.items()] == layout, 'Model changed')
    # A contiguous copy per group makes the rolling window independent of loaded checkpoints.
    return {g: torch.cat([v.flatten() for k, v in state.items() if group(k) == g]).double()
            for g in ('shared', 'actor', 'value')}


def series(chain):
    for parent, checkpoints in chain:
        if parent:
            weights = load(*parent)[1]['model']
            layout = [(key, v.shape) for key, v in weights.items()]
            last = vectors(weights, layout)
        for path, pin in checkpoints:
            current = vectors(load(path, pin)[1]['model'], layout)
            yield {g: v-last[g] for g, v in current.items()}
            last = current


def histories():
    chains = {s: [] for s in 'ab'}
    for name, panel, log, digest, rounds in (
        ('continued-e686', 'ordinary', 'control',
         '0453a4d5c6047c13e6eae43396870f43c5a50dfc1e43e8dd169fac1a8a658bf2', 24),
        ('extended-e689', 'extended', 'ordinary',
         '5200c27218f42a4bafbda180e6df1ef9af6cc48c4da5ed1bbc317f55ac875fc4', 72),
        ('after-e699', 'after', 'ordinary',
         '0fb031e3902071631320b7ea018f75ef70209271f69faf9710b8ae183bdd6e6b', 144),
    ):
        root = Path('.neural') / name
        table = json.loads((root / (panel+'.json')).read_bytes())
        raw = (root / (log+'.log')).read_bytes()
        require(sha256(raw).hexdigest() == digest, 'Changed training receipt')
        receipts = json.loads(raw)
        for s, chain in chains.items():
            dest = root / 'graph' / (s+'-graph')
            args = json.loads((dest/'args.json').read_bytes())
            parent = Path(args['checkpoint']), args['checkpoint_sha256']
            checks = receipts['learners'][s]['checkpoints']
            require(len(checks) == rounds and parent[1] == table[s]['before']
                    and checks[-1] == table[s]['after']
                    and (not chain or chain[-1][1][-1] == parent), 'Broken checkpoint chain')
            chain.append((None if chain else parent, [(dest/f'{i:04d}.pt', h) for i, h in enumerate(checks)]))
    return chains


if __name__ == '__main__':
    torch.set_num_threads(1)
    for arm, chain in histories().items():
        print(json.dumps({arm: measure(series(chain))}), flush=True)
