"""E683. Test sending moves before PPO bookkeeping on a single archived update.

Run from game/ with the E676 environment and dispatch_trial.py NEW --run.
Omit --run for CPU readback. This checks implementation parity only. Do
not count the opening towards fresh learning or infer speed from this pilot.
Use --prepare instead for E695's isolated CPU preparation parity check.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_exchange import device_lock
import delivery_training
from encoder_overlap import same
from encoder_matched import command
from native_trial import check_prefix, records
from stream_fixture import require
import triple_training as triple


def opening():
    triple.settings('a', True)
    source = json.loads((triple.REFERENCE/'a.json').read_bytes())['rounds']
    return json.dumps(dict(rounds=source[:1])).encode()


def worker(root, prepare=False):
    import native
    import resident
    from capture_streams import streams
    require((root/'a.json').read_bytes() == opening(), 'Wrong archived opening')
    dest = root/'a-graph'
    argv = command(root, dest.name, dest, seeds=triple.SEEDS, iterations=1)
    args = native.arguments(argv if prepare else argv + ['--dispatch-before-record'])
    actor = delivery_training.Actor(args, native.play)
    save = native.save

    def publish(path, *a, **kwargs):
        actor.finish(kwargs['resume'])
        save(path, *a, **kwargs)

    with streams(), patch.object(native, 'play', actor), patch.object(native, 'save', publish):
        if prepare:
            from audit_staging import Stager
            staging = Stager(resident.Resident)
            with patch.object(resident, 'Resident', staging):
                native.run(args, staging=staging)
        else:
            native.run(args)
    with (dest/'delivery.json').open('x') as out:
        json.dump(actor.proofs, out, allow_nan=False)


def report(root, prepare=False):
    original = triple.folder(triple.REFERENCE, 'a', 'control')
    dest = root/'a-graph'
    first = opening()
    require((root/'a.json').read_bytes() == first, 'Wrong pilot workload')
    check_prefix(original, dest, 1, identical_updates=False)
    before, after = [records(p) for p in (original, dest)]
    require([r['ppo'] for r in before if 'ppo' in r][:2] == [r['ppo'] for r in after if 'ppo' in r]
            and sum('iteration' in r for r in after) == 1, 'Different PPO passes')
    ref, test = [torch.load(p/'0000.pt', weights_only=True, map_location='cpu') for p in (original, dest)]
    prior, now = [x['metadata']['resume'] for x in (ref, test)]
    require(now['workload_sha256'] == sha256(first).hexdigest() and prior['workload_sha256'] == triple.PINS['a']
            and now['config'].pop('dispatch_before_record', False) is (not prepare)
            and prior['config']['iterations'] == triple.ROUNDS and now['config']['iterations'] == 1,
            'Unexpected workload or flags')
    now['workload_sha256'] = prior['workload_sha256']
    now['config']['iterations'] = triple.ROUNDS
    same(ref, test)
    main, *repairs = [r['arena'] for r in after if 'arena' in r]
    if prepare:
        [timer] = [r for r in after if 'total_s' in r]
        require(not repairs and 'post_dispatch_batches' not in main and timer['reused_credit']
                and timer['reused_stage'] and 0 < timer['early_stage_s'] <= timer['staging_s'],
                'Expected one verified update with host tables reused')
        delivery_training.coverage(dest, rounds=1, repairs=False)
        return dict(verified=main['games'], batches=main['batches'], early_stage_s=timer['early_stage_s'],
                    staging_s=timer['staging_s'], decisions=next(r['decisions'] for r in after if 'iteration' in r))
    require(main['post_dispatch_batches'] == main['batches'] > 0
            and 0 < main['post_dispatch_record_s'] <= main['sample_record_s']
            and all('post_dispatch_batches' not in r and 'post_dispatch_record_s' not in r for r in repairs),
            'Wrong set of deferred trajectories')
    delivery_training.coverage(dest, rounds=1, repairs=True)
    return dict(verified=main['games'], batches=main['batches'], delayed_s=main['post_dispatch_record_s'],
                sample_record_s=main['sample_record_s'], decisions=next(r['decisions'] for r in after if 'iteration' in r))


if __name__ == '__main__':
    import subprocess
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('root', type=Path)
    p.add_argument('--prepare', action='store_true', help='Test E695 with ordinary actor dispatch')
    modes = p.add_mutually_exclusive_group()
    modes.add_argument('--run', action='store_true')
    modes.add_argument('--worker', action='store_true')
    args = p.parse_args()
    if args.worker:
        worker(args.root, args.prepare)
    else:
        if args.run:
            with device_lock():
                data = opening()
                args.root.mkdir()
                (args.root/'a.json').write_bytes(data)
                with (args.root/'a-graph.log').open('xb') as log:
                    flags = ['--prepare'] if args.prepare else []
                    subprocess.run([sys.executable, '-IB', __file__, args.root, '--worker', *flags],
                                   stdout=log, check=True)
        print(json.dumps(report(args.root, args.prepare), allow_nan=False))
