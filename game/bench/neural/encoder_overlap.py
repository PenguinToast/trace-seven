"""E636. Can independent shared-encoder updates overlap on a single 4090?

Run once with encoder_overlap.py E633_DIR NEW_DIR --run after E633.
The two processes use the same games as the serial reference. Count no
additional learning progress. Omit --run to recheck the measurements.
"""
import argparse
import json
from pathlib import Path
from statistics import mean
import subprocess
import sys
import time
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from duplex_worker import _Gate, _timing, ACTOR
from stream_fixture import require


def child(base, root, slot):
    import torch
    import native
    import native_audit
    import resident
    from encoder_matched import command

    name = 'ab'[slot]+'-graph'
    target = root/name
    args = native.arguments(command(base, name, target))
    info = json.loads((root/'clock.json').read_bytes())
    cuda = torch.cuda
    require(cuda.device_count() == 1 and '4090' in cuda.get_device_name(), 'Expose just one RTX 4090')
    cuda.set_per_process_memory_fraction(ACTOR)
    gate = _Gate(root, slot, (0, 0), False, info['start']+900, cuda)
    audit, stage, publish = native_audit.StreamAudit, resident.Resident, native.save

    def rollout(*a, **kw):
        gate.event('rollout')
        return audit(*a, **kw)

    def learning(*a, **kw):
        gate.event('collected')
        gate.event('learning')
        return stage(*a, **kw)

    def save(path, *a, **kw):
        require(path == target/f'{gate.index//2:04d}.pt' and kw.get('resume')
                and kw.get('shared_encoder') is True, 'Unexpected training boundary')
        publish(path, *a, **kw)
        gate.event('saved')

    with patch.object(native_audit, 'StreamAudit', rollout), patch.object(resident, 'Resident', learning), \
            patch.object(native, 'save', save):
        native.run(args)
    require(gate.step == 0 and gate.index == 6+slot, 'Missing save')


def launch(base, root):
    from encoder_matched import report
    report(base)
    root.mkdir()
    workers, runs = [], []
    with (root/'gpu.csv').open('xb') as samples:
        monitor = subprocess.Popen(['nvidia-smi', '-i', '0', '--format=csv,noheader,nounits', '-lms', '500',
                                    '--query-gpu=timestamp,utilization.gpu,memory.used,power.draw'], stdout=samples)
        try:
            info = dict(start=time.monotonic(), unix_start=time.time(), serial=False, starts=[0, 0], rounds=3)
            (root/'clock.json').write_text(json.dumps(info))
            for slot, arm in enumerate('ab'):
                with (root/(arm+'-graph.log')).open('xb') as out:
                    runs.append(dict(spawn=time.monotonic()))
                    workers.append(subprocess.Popen([sys.executable, '-IB', __file__, base, root,
                                                     '--slot', str(slot)], stdout=out))
            while any('finished' not in r for r in runs):
                for p, r in zip(workers, runs, strict=True):
                    code = p.poll()
                    require(code in (0, None), 'Paired child failed')
                    if code == 0:
                        r.setdefault('finished', time.monotonic())
                require(time.monotonic()-info['start'] < 900, 'Local benchmark expired')
                time.sleep(.02)
            end, unix_end = time.monotonic(), time.time()
        finally:
            for p in [*workers, monitor]:
                if p.poll() is None:
                    p.terminate()
                p.wait()
    (root/'finish.json').write_text(json.dumps(dict(runs=runs, end=end, unix_end=unix_end)))


def same(left, right):
    """Ignore archive container details. Compare every optimizer and RNG tensor."""
    import torch
    require(type(left) is type(right), 'Changed store type')
    if torch.is_tensor(left):
        require(left.dtype == right.dtype and torch.equal(left, right), 'Checkpoint tensor changed')
    elif isinstance(left, dict):
        require(left.keys() == right.keys(), 'Checkpoint keys changed')
        for key in left:
            same(left[key], right[key])
    elif isinstance(left, (list, tuple)):
        for a, b in zip(left, right, strict=True):
            same(a, b)
    else:
        require(left == right, 'Checkpoint value changed')


def verify(base, root):
    import torch
    from encoder_matched import report
    from native_trial import check_prefix, records
    baseline = report(base)
    info = json.loads((root/'clock.json').read_bytes())
    finish = json.loads((root/'finish.json').read_bytes())
    require(info['starts'] == [0, 0] and info['rounds'] == 3 and info['serial'] is False
            and len(finish['runs']) == 2, 'Unexpected timeline')
    for slot, arm in enumerate('ab'):
        name = arm+'-graph'
        left, right = base/name, root/name
        check_prefix(left, right, 3, identical_updates=False)
        require([r['ppo'] for r in records(left) if 'ppo' in r] ==
                [r['ppo'] for r in records(right) if 'ppo' in r], 'Changed learning metrics')
        for i in range(3):
            same(*(torch.load(p/f'{i:04d}.pt', map_location='cpu', weights_only=True) for p in (left, right)))
        events = (root/f'{slot}.jsonl').read_bytes().splitlines()
        finish['runs'][slot]['events'] = [json.loads(r) for r in events]
    timeline = _timing(info, **finish)
    first = min(r['events'][0]['clock'] for r in timeline['runs'])
    last = max(r['events'][-1]['clock'] for r in timeline['runs'])
    require(timeline['overlap_s'] > 0 and timeline['seconds'] >= last-first > 0, 'Missing overlap')
    ref = [baseline[k]['graph'] for k in 'ab']
    samples = [float(line.split(',')[1]) for line in (root/'gpu.csv').read_text().splitlines() if line]
    return dict(games=sum(r['games'] for r in ref), choices=sum(r['decisions'] for r in ref),
                serial_wall_s=sum(r['wall_s'] for r in ref), serial_train_s=sum(r['iterations_s'] for r in ref),
                paired_train_s=last-first, timeline=timeline, gpu_activity=mean(samples), samples=len(samples))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('base', type=Path)
    p.add_argument('root', type=Path)
    mode = p.add_mutually_exclusive_group()
    mode.add_argument('--run', action='store_true')
    mode.add_argument('--slot', type=int, choices=(0, 1), help=argparse.SUPPRESS)
    args = p.parse_args()
    if args.slot is not None:
        child(args.base, args.root, args.slot)
    else:
        if args.run:
            launch(args.base, args.root)
        print(json.dumps(verify(args.base, args.root), allow_nan=False))
