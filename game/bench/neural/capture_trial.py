"""E674. Reproduce an audited E542 update in two fresh processes.

Compare ordinary stream allocation to reuse, with the actor graphs kept
alive across repeated PPO captures. No new games or learner promotion.
"""
import argparse
import gc
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from time import perf_counter
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import encoder_trial as bench
from capture_streams import streams
from stream_fixture import require


def memory():
    gc.collect()
    torch.cuda.synchronize()
    torch.cuda.empty_cache()
    return dict(allocated=torch.cuda.memory_allocated()//2**20,
                reserved=torch.cuda.memory_reserved()//2**20,
                peak=torch.cuda.max_memory_allocated()//2**20)


def trial(arm, repeats, library, reuse):
    seed = bench.SEEDS['span-'+arm][1]
    torch.manual_seed(seed)
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    torch.utils.deterministic.fill_uninitialized_memory = False
    parent = bench.policy(arm).to('cuda')
    frames = sha256()
    held = []
    original, capture = bench.Forward.step, bench.RolloutGraphs

    def actor(*a, **kw):
        obj = capture(*a, **kw)
        held.append(obj)
        return obj

    def step(*a, **kw):
        result = original(*a, **kw)
        for tensor in result[:3]:
            frames.update(tensor.detach().contiguous().view(torch.uint8).cpu().numpy().tobytes())
        return result

    with streams(reuse) as ids:
        start = perf_counter()
        with patch.object(bench, 'RolloutGraphs', actor), patch.object(bench.Forward, 'step', step):
            seq, marker, proof = bench.collect(parent, arm, 1, 'cuda')
        actor_s = perf_counter()-start
        require(len(held) == 1 and len(held[0].entries) == len(ids['actor']) > 0, 'Actor capture gap')
        proof['frames'] = frames.hexdigest()
        actor_mem = memory()
        host = bench.Resident(seq, parent.spec, 16, 'cpu', beliefs=False)
        rows = []
        for index in range(repeats):
            cache = bench.Resident(seq, parent.spec, 16, 'cuda', beliefs=False)
            r, shuffle, net = bench.trial(parent, host, cache, seed, 'graph', library)
            require(shuffle == marker['shuffle'] and all(
                m['padding'] == archive['ppo']['padding'] and m['choices'] == proof['decisions']
                for m, archive in zip(r['metrics'], marker['log'][-3:-1], strict=True)), 'Changed PPO inputs')
            require(r['graph']['captures'] > 0, 'Missing PPO capture')
            del net, cache
            rows.append(dict(index=index, digest=r['digest'], captures=r['graph']['captures'],
                             seconds=r['total_s'], **memory()))
            print(index, rows[-1]['reserved'], round(r['total_s'], 2), file=sys.stderr, flush=True)
        require(len(ids['ppo']) == sum(r['captures'] for r in rows), 'Missing stream evidence')
    return dict(proof=proof, actor_mem=actor_mem, actor_s=actor_s, arm=arm, rows=rows,
                streams={k: [len(v), len(set(v))] for k, v in ids.items()},
                device=torch.cuda.get_device_name(), torch=torch.__version__,
                library=sha256(library.read_bytes()).hexdigest())


def compare(a, b):
    for key in ('arm', 'proof', 'device', 'torch', 'library'):
        require(a[key] == b[key], 'Mismatched '+key)
    for k in ('actor', 'ppo'):
        count, used = a['streams'][k]
        require(count >= used > 1 and b['streams'][k] == [count, 1], 'Wrong stream counts')
    require(len(a['rows']) == len(b['rows']) >= 2 and len({
        r['digest'] for trial in (a, b) for r in trial['rows']}) == 1, 'Changed model or optimizer')
    delta = []
    for x, y in zip(a['rows'], b['rows'], strict=True):
        require(x['captures'] == y['captures'] and x['index'] == y['index'], 'Changed captures')
        delta.append(x['reserved']-y['reserved'])
    return dict(ordinary=a, reuse=b, saved_MiB=delta)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('arm', choices='ab')
    p.add_argument('--repeat', type=int, default=4)
    p.add_argument('--child', choices=('ordinary', 'reuse'))
    opt = p.parse_args()
    require(opt.repeat >= 2, 'Expected recaptures')
    if opt.child:
        result = trial(opt.arm, opt.repeat, Path(os.environ['TRACE7_ENCODER_LIBRARY']), opt.child == 'reuse')
    else:
        def read(mode):
            print(mode, file=sys.stderr, flush=True)
            cmd = [sys.executable, '-IB', __file__, opt.arm, '--repeat', str(opt.repeat), '--child', mode]
            return json.loads(subprocess.check_output(cmd))
        first, second = ('ordinary', 'reuse') if opt.arm == 'a' else ('reuse', 'ordinary')
        evidence = {k: read(k) for k in (first, second)}
        result = compare(evidence['ordinary'], evidence['reuse'])
    print(json.dumps(result, allow_nan=False))
