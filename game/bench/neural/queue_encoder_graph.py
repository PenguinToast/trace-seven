"""E631. Order-preserving PPO versus eager and captured E629 on fixed E428 games."""
import argparse
import gc
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from time import perf_counter, time
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from queue_streams import compact, EXE, SIM, WINDOWS
from stream_fixture import require
import stream_fixture as fixture
from stream_trial import configure, context, Learner, sync

LIB = Path('.neural/libunion_pack.so')
LIB_SHA = '7da3a1e44de3eb871e3d0b6355de22e240ca8d672a5db71c2ebfce64bb117a56'
WIN_LIB = '0b6ad2b5dc77df45320f92ff3e16248dd8004e91ef33d95b5b4c4fe147151ce0'


def run(learner, host, size, library):
    import torch
    import native, learning
    from integrated_evidence import _tensors
    from encoder_pack import Layout
    from encoder_graph import Plan
    from union_trial import run as dense

    if not size:
        return dense(learner, host, 0, library)
    net, opt, _, rng = learner.prepare()
    checks, metrics, elapsed = [], [], []
    with context(learner.stream):
        unix = time()
        start = perf_counter()
        plan = Plan(Layout(host, learner.cache, library), learner.args, size == 2)
        sync(learner.stream)
        last = perf_counter()
        layout_s = last-start
        with patch.object(learning, 'update', plan.update):
            for _ in range(2):
                metrics.append(learning.epoch(net, opt, learner.cache.sequences, learner.args,
                                              rng, rl=True, resident=learner.cache))
                checks.append(dict(learner.cache._submitted, **native.check_queued_state(net, opt)))
                del learner.cache._submitted
                sync(learner.stream)
                end = perf_counter()
                elapsed.append(end-last)
                last = end
        stop = time()
        require(sum(c['gathers'] for c in checks) == plan.hits+plan.tail
                and all(c['gathers'] == sum(c['norm_groups']) for c in checks)
                and (size == 1 or 0 < len(plan.graphs) <= 3), 'Missing checks or captures')
        out = BytesIO()
        torch.save(dict(model=net.state_dict(), optimizer=opt.state_dict()), out)
        digest = _tensors(out.getvalue(), gpu=learner.gpu)
        weights = torch.cat([p.detach().flatten() for p in net.parameters()]).cpu()
    total = sum(m['padding'][k]['allocated'] for m in metrics for k in ('board', 'actions'))
    return dict(size=size, unix_start=unix, unix_end=stop, layout_s=layout_s, ppo_s=elapsed,
                stores_sha256=digest, ppo=metrics, checks=checks, graph=plan.report(),
                dense=total, projected=plan.packed, shuffle=rng.bit_generator.state), weights


def compare(slot, folder, gpu, exe, library):
    parent = configure(folder, gpu)
    import torch
    from resident import Resident
    tag = 'ab'[slot]+'0'
    if gpu:
        learner = Learner(folder, tag, exe, parent)
        host = Resident(learner.cache.sequences, parent[1], 16, 'cpu', beliefs=False)
        require(host.index == learner.cache.index and host.shapes == learner.cache.shapes and all(
            torch.equal(getattr(learner.cache, key).cpu(), getattr(host, key))
            for key in ('board', 'actions', 'info', 'rows')), 'Different host staging')
        source = dict(learner.input, verified=432)
    else:
        import sparse_projection
        with patch.dict(sparse_projection.PINS, {tag+'-0000': fixture.PINS[tag][1]}):
            learner = Learner(folder, tag, exe, parent)
        host = learner.cache
        source = learner.input
    results, states, hashes = [], {}, {}
    order = (2, 1, 0) if slot else (0, 1, 2)
    for size in (order+order[::-1]+order if gpu else (0, 1)):
        gc.collect()
        row, weights = run(learner, host, size, library)
        key = int(bool(size))
        metrics = tuple(row[k] for k in ('stores_sha256', 'ppo', 'projected'))
        require(hashes.setdefault(key, metrics) == metrics, 'Replay changed the eager learner')
        states.setdefault(size, weights)
        results.append(row)
    base = next(r for r in results if not r['size'])
    for row in results:
        require(all(row[k] == base[k] for k in ('checks', 'shuffle', 'dense')) and
                all(x['padding'] == y['padding'] for x, y in zip(row['ppo'], base['ppo'], strict=True)),
                'Different PPO input order or work')
        row['max_parameter_error'] = float((states[row['size']] - states[0]).abs().max())
    return dict(tag=tag, gpu=gpu, simulator=sha256(exe.read_bytes()).hexdigest(),
                library=sha256(library.read_bytes()).hexdigest(), device=torch.cuda.get_device_name() if gpu else 'cpu',
                torch=torch.__version__, cuda=torch.version.cuda, peak_bytes=torch.cuda.max_memory_allocated() if gpu else 0,
                input=source, results=results)


def launch(slot, smoke, library):
    require((smoke is None) == (library is None), 'CPU rehearsal needs both Windows paths')
    gpu = smoke is None
    exe, lib = (EXE, LIB) if gpu else (smoke, library)
    require(sha256(exe.read_bytes()).hexdigest() == (SIM if gpu else WINDOWS) and
            sha256(lib.read_bytes()).hexdigest() == (LIB_SHA if gpu else WIN_LIB), 'Wrong binary')
    os.environ.update(CUBLAS_WORKSPACE_CONFIG=':4096:8', OMP_NUM_THREADS='1',
                      MKL_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1', TRACE7_POLICY_THREADS='1')
    for k in ('FRAME_PACK_LIBRARY', 'TRACE7_BOARD_LIBRARY'):
        os.environ.pop(k, None)
    if gpu:
        require(os.environ.get('CUDA_VISIBLE_DEVICES', '').startswith('GPU-')
                and ',' not in os.environ['CUDA_VISIBLE_DEVICES'], 'Expose one assigned GPU')
    else:
        os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    start, unix = perf_counter(), time()
    with TemporaryDirectory(dir='.neural') as tmp:
        tree, folder = (Path(tmp).resolve()/name for name in ('input', 'fixture'))
        compact(Path.cwd(), tree)
        fixture.stage(tree, folder)
        data = compare(slot, folder, gpu, exe.resolve(strict=True), lib.resolve(strict=True))
    print(json.dumps(dict(slot=slot, start=start, end=perf_counter(), unix_start=unix, unix_end=time(), trial=data),
                     separators=(',', ':'), allow_nan=False), flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument('--slot', type=int, choices=(0, 1), required=True)
    parser.add_argument('--cpu-smoke', type=Path)
    parser.add_argument('--library', type=Path)
    args = parser.parse_args()
    launch(args.slot, args.cpu_smoke, args.library)
