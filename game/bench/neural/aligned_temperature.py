"""E655. Train the .6 policy and compare to E633 training at 1 on E638's .6 panels.

From game/ run python -IB bench/neural/aligned_temperature.py E633 E638 NEW --run.
Then hide CUDA and use --evaluate. Omit both for readback or add --panels.
"""
import argparse
import json
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import encoder_matched as training
from native_trial import records
import seat_projection as grid
from stream_fixture import require


def compare(base, root, arm):
    rows, traces = {}, {}
    for mode, folder in [('dense', base/f'{arm}-dense'), ('aligned', root/f'{arm}-aligned')]:
        result, _, settings = training.result(folder)
        aligned = mode == 'aligned'
        require(Path(settings.pop('workload')) == folder.parent/(arm+'.json')
                and settings.pop('align_temperature', False) is aligned, 'Wrong temperature or workload')
        if not aligned:
            ordinary = settings
        else:
            # Same initial RNG and deal schedule. New behavior affects game
            # length, hence the number of blocks and the subsequent shuffle.
            require(settings == ordinary, 'Changed training settings')
        traces[mode] = []
        for i in range(3):
            state = torch.load(folder/f'{i:04d}.pt', weights_only=True, map_location='cpu')
            meta = state['metadata']
            require(state['config'] == dict(width=192, depth=3, mechanics=True)
                    and meta.get('align_temperature', False) is aligned
                    and meta['resume']['config'].get('align_temperature', False) is aligned,
                    'Wrong architecture or sampling recipe in checkpoint')
            traces[mode].extend(row['digest'] for row in meta['resume']['audit']['checked'])
        passes = [row['ppo'] for row in records(folder) if 'ppo' in row]
        result['passes'] = [{k: p[k] for k in ('behavior_kl', 'clip_fraction', 'entropy')} for p in passes]
        rows[mode] = result
    rows['identical_games'] = sum(a == b for a, b in zip(traces['dense'], traces['aligned'], strict=True))
    return rows


def collect(base, root):
    require(training.digest(training.EXE) == '88b381ff711e6a88dfacf3a11562988a3fa7cb8c2ad02ddfa6ec6b8bca6a7191',
            'Different local simulator')
    root.mkdir()
    for arm in 'ab':
        training.result(base/f'{arm}-dense')
        require(training.digest(training.BASE/(arm+'.pt')) == training.PARENTS['span-'+arm]['checkpoint'],
                'Wrong Scratch parent')
        name = arm+'-aligned'
        (root/(arm+'.json')).write_bytes((base/(arm+'.json')).read_bytes())
        training.run_one(root, name, [*training.command(root, name, root/name), '--align-temperature'])
        compare(base, root, arm)
        print('Verified aligned updates for', arm, file=sys.stderr, flush=True)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    for arg in ('base', 'reference', 'root'):
        p.add_argument(arg, type=Path)
    mode = p.add_mutually_exclusive_group()
    for action in ('run', 'evaluate', 'panels'):
        mode.add_argument('--'+action, action='store_true')
    args = p.parse_args()
    if args.run:
        collect(args.base, args.root)
    options = dict(reference=args.reference, candidate='aligned')
    if args.evaluate:
        grid.report(args.base, args.root, False, comparison=compare, **options)
        grid.report(args.base, args.reference, True)
        grid.evaluate(args.base, args.root, **options)
    print(json.dumps(grid.report(args.base, args.root, args.panels or args.evaluate,
                                 comparison=compare, **options), allow_nan=False))
