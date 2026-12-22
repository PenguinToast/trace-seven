"""E1264. Replay each E1238 fork under two independent future sampling streams.

Run plan_repeat.py SLOT on the CPU operator. --pilot runs only 24 pairs in
the first slot, using an independent stream. Keep the authenticated actor,
observations, opening actions, seed, physical deal and all prior moves.
"""
from argparse import ArgumentParser
import json
import os
from pathlib import Path
from random import Random
import sys
from time import perf_counter


import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_window import regular, require
import opening_pairs as base
import opening_pairs_score as original
import plan_actions as visible
from span_window import _bind


LABEL = 'E1264'
OUTPUTS = ('roots.json','features.npy','work.json','observed.npz',
           'arm-0.json','arm-1.json','audit-0.json','audit-1.json')


def directory(folder, slot, draw):
    require(type(slot) is type(draw) is int and slot in range(4) and draw in (0,1,2)
            and (draw != 0 or slot == 0), 'Invalid repeated fork')
    return folder/f'plan-repeat-e1264-{slot}-{draw}'


class Streams:
    """Inject common future draws into the frozen generator without changing the proposals."""
    def __init__(self, slot, draw, roots):
        self.slot, self.draw, self.roots = slot, draw, roots
        self.streams, self.seen = {}, set()

    def rng(self, key):
        prefix = f'{base.LABEL}/suffix/{self.slot}/'
        require(key.startswith(prefix), 'Unexpected policy RNG')
        index, seat = key.removeprefix(prefix).split('/')
        require(0 <= int(index) < len(self.roots) and seat in base.SEATS, 'Bad seat stream')
        self.streams[key] = self.streams.get(key, 0)+1
        # Separate RNG instances with the same seed on both branches.
        return Random(f'{LABEL}/{self.draw}/{key}')

    def proposal(self, logits, key):
        prefix = f'{base.LABEL}/menu/{self.slot}/'
        require(key.startswith(prefix), 'Wrong opening RNG')
        i = int(key.removeprefix(prefix))
        require(0 <= i < len(self.roots) and i not in self.seen, 'Opening repeated')
        root = self.roots[i]
        require(root and len(logits) == len(root['scores']) and np.isfinite(logits).all(),
                'Opening mismatch')
        self.seen.add(i)
        return root['actions'].copy(), root['broad']

    def verify(self):
        require(self.seen == {i for i, r in enumerate(self.roots) if r}
                and len(self.streams) == 2*len(self.roots) and set(self.streams.values()) == {2},
                'Missing roots or independent per-seat draws')


def prefix(old, new, previous, arms):
    require(len(old) == len(new) and len(previous) == len(arms) == 2, 'Incomplete repeated pair')
    for i, (was, now) in enumerate(zip(old, new, strict=True)):
        if was is None:
            require(now is None and all(a[k][i] == b[k][i] for a,b in zip(previous,arms,strict=True)
                                       for k in ('trace','ends','digests')), 'Changed unforked game')
            continue
        require(now and all(now[k] == was[k] for k in ('turn','tick','digest','actions','broad'))
                and len(now['scores']) == len(was['scores']), 'Changed forced menu')
        end = was['tick']+1
        for arm in (0, 1):
            before = previous[arm]['trace'][i]
            current = arms[arm]['trace'][i]
            require(len(current) >= end and current[:end] == before[:end]
                    and current[end-1] == was['actions'][arm], 'Changed prefix or intervention')


def audited(folder, n, old, previous):
    roots = json.loads(regular(folder/'roots.json').read_bytes())
    arms = [json.loads(regular(folder/f'arm-{i}.json').read_bytes()) for i in (0,1)]
    prefix(old, roots, previous, arms)
    for a, arm in enumerate(arms):
        audit = json.loads(regular(folder/f'audit-{a}.json').read_bytes())
        require(len(audit) == len(arm['trace']) == len(arm['ends']) == len(arm['digests']) == n,
                'Incomplete repeated audit')
        for i, (trace, end, digest, result) in enumerate(zip(
                arm['trace'], arm['ends'], arm['digests'], audit, strict=True)):
            require(end['i'] == i and end['winner'] in base.SEATS
                    and end['steps'] == len(trace)+end['forced_passes'], 'Incomplete terminal')
            original._verify(i, result, end, digest)
    return roots, arms


def run(slot, draw):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and os.environ.get('TRACE7_WIRE_LISTS','0') != '1', 'Require CPU and full inputs')
    torch.set_num_threads(3)
    torch.use_deterministic_algorithms(True)
    os.environ['TRACE7_POLICY_THREADS'] = '2'
    folder = Path('.neural').absolute()
    output = directory(folder, slot, draw)
    require(folder.resolve(strict=True) == folder and not os.path.lexists(output), 'Unexpected output')
    collector = base.pin(Path(base.__file__))
    require(collector == original.COLLECTOR, 'Changed original sampling code')
    start = perf_counter()
    work, seed, roots, prior = visible.tapes(folder, slot, draw == 0)
    raw = regular(work).read_bytes()
    n = len(roots)
    net, stamp, spec, moves, evidence = base.load(slot)
    orig = json.loads(visible.checked(folder/f'opening-pairs-e1238-{slot}-430'/'proof.json', visible.PINS[slot]))
    require(all(v == orig[k] for k,v in stamp.items()) and seed == spec['seed']
            and json.loads(raw) == dict(spec, games=n, parallel=n, pairs=spec['pairs'][:n]),
            'Wrong original policy or registrations')
    output.mkdir()
    path = output/'work.json'
    with path.open('xb') as f:
        f.write(raw)
    streams = Streams(slot, draw, roots)
    print('loaded', slot, draw, n, stamp['original']['parent'], flush=True)
    # Bind only the rollout function. Round selection still uses E1238's RNG.
    play = _bind(base.play, Random=streams.rng, proposal=streams.proposal)
    with torch.inference_mode():
        _, steps = play(path, net, slot, moves, evidence, output)
    streams.verify()
    print('played', steps, round(perf_counter()-start, 2), flush=True)
    base.verify(output)
    newer, arms = audited(output, n, roots, prior)
    data = visible.replay(path, seed, newer, arms, slot)
    with (output/'observed.npz').open('xb') as f:
        np.savez_compressed(f, **data)
    require(base.pin(base.source.EXE) == visible.ACTOR and regular(path).read_bytes() == raw
            and {p.name for p in output.iterdir()} == set(OUTPUTS), 'Unexpected evidence')
    proof = dict(label=LABEL, slot=slot, draw=draw, n=n, source=visible.PINS[slot],
                 code=base.pin(Path(__file__)), collector=collector, replay=base.pin(Path(visible.__file__)),
                 files={k:base.pin(regular(output/k)) for k in OUTPUTS})
    base.save(output/'proof.json', proof)
    print('verified', slot, draw, base.pin(output/'proof.json'), len(data['events']),
          round(perf_counter()-start, 2), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('slot', type=int, choices=range(4))
    cli.add_argument('--pilot', action='store_true')
    args = cli.parse_args()
    for draw in ((0,) if args.pilot else (1, 2)):
        run(args.slot, draw)
