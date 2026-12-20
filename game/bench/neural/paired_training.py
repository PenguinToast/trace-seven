"""E670, E672. Match E667 with either paired gradients or zero entropy bonus.

Use paired_training.py E667_DIR NEW --run to start the alternative. The
control can still be pending. Use --compare after both finish. Omit all
mode flags to verify just the treated arm with the CPU. Use --zero-entropy
for all three operations on E672. Sampling and KL remain unchanged.
"""
import argparse
import json
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_exchange as exchange
import encoder_stretch as study
from native_trial import check_prefix, records
from stream_fixture import require


def steps(folder, enabled):
    passes = [r['ppo'] for r in records(folder) if 'ppo' in r]
    require(len(passes) == 2*study.ROUNDS, 'Missing epoch')
    count = singles = chunks = 0
    for i in range(study.ROUNDS):
        state = torch.load(folder/f'{i:04d}.pt', map_location='cpu', weights_only=True)
        meta = state['metadata']
        require(meta.get('pair_gradients', False) is enabled
                and meta['resume']['config'].get('pair_gradients', False) is enabled,
                'Missing optimizer treatment')
        for row in passes[2*i:2*i+2]:
            n = row['batches']
            chunks += n
            if enabled:
                p = row['pairing']
                require(p['partial'] in (0, 1) and p['pairs'] == (n-p['partial'])//2 > 0
                        and p['singles'] == n-2*p['pairs'] and p['optimizer_steps'] == n-p['pairs'],
                        'Wrong pass schedule')
                count += p['optimizer_steps']
                singles += p['singles']
            else:
                require('pairing' not in row, 'Changed control')
                count += n
        clocks = {float(group['step']) for group in state['optimizer']['state'].values()}
        require(clocks == {count}, 'AdamW step counter differs from pass receipts')
    return dict(chunks=chunks, singles=singles if enabled else chunks, steps=count)


def report(path, enabled, *, zero_entropy=False):
    result = exchange.report(path, pair_gradients=enabled, zero_entropy=zero_entropy)
    result['optimizer'] = {arm: steps(path/'graph'/(arm+'-graph'), enabled) for arm in 'ab'}
    return result


def compare(control, root, *, zero_entropy=False):
    a = report(control, False)
    b = report(root, not zero_entropy, zero_entropy=zero_entropy)
    for arm in 'ab':
        old, new = [p/'graph'/(arm+'-graph') for p in (control, root)]
        check_prefix(old, new, 1, identical_updates=False)
        def recipe(p):
            spec = json.loads((p/'args.json').read_bytes())
            factor = 'entropy' if zero_entropy else 'pair_gradients'
            return {k: v for k, v in spec.items() if k not in ('output', 'workload', factor)}
        require(recipe(old) == recipe(new), 'Mismatched baseline')
        states = [torch.load(p/'0000.pt', weights_only=True, map_location='cpu') for p in (old, new)]
        require(states[0]['metadata']['resume']['rng']['shuffle'] ==
                states[1]['metadata']['resume']['rng']['shuffle'], 'Different opening shuffles')
        if not zero_entropy:
            require(b['optimizer'][arm]['steps'] < a['optimizer'][arm]['steps'], 'No accumulation')
    return {'control': a, ('zero_entropy' if zero_entropy else 'paired'): b}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('control', type=Path)
    parser.add_argument('root', type=Path)
    parser.add_argument('--zero-entropy', action='store_true')
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--run', action='store_true')
    mode.add_argument('--compare', action='store_true')
    args = parser.parse_args()
    if args.run:
        study.check_workloads(args.control, pins=exchange.PINS)
        args.root.mkdir()
        for arm in 'ab':
            (args.root/(arm+'.json')).write_bytes((args.control/(arm+'.json')).read_bytes())
        exchange.train(args.root, pair_gradients=not args.zero_entropy, zero_entropy=args.zero_entropy)
    result = (compare(args.control, args.root, zero_entropy=args.zero_entropy) if args.compare
              else report(args.root, not args.zero_entropy, zero_entropy=args.zero_entropy))
    print(json.dumps(result, allow_nan=False))
