"""E573. Fixed actor and fresh two-pass learner on independent E428 tapes.

From game/ with Torch and the native packing libraries:
python -IB bench/neural/stream_trial.py --exe .neural/phase-e556/trace7-sim.exe
Default CPU check uses six games with surrogate behavior. CUDA requires a
matched worker and fully archived behavior. No rollout is used for training.
"""
import argparse
from contextlib import nullcontext
import gc
from io import BytesIO
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from time import perf_counter

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import stream_fixture as fixture
from stream_fixture import require


def configure(folder, gpu):
    src = folder/'bench/neural'
    sys.path.insert(0, str(src))
    import torch
    import model, learning, resident, native, ordered_submit, integrated_evidence
    import native_replay, ordered_learner, actor_speed, arena
    require(all(Path(m.__file__).parent == src for m in
                (model, learning, resident, native, ordered_submit, integrated_evidence,
                 native_replay, ordered_learner, actor_speed, arena)), 'Wrong frozen worker')
    torch.set_num_threads(2)
    torch.manual_seed(573)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    torch.utils.deterministic.fill_uninitialized_memory = False
    if gpu:
        require(torch.cuda.device_count() == 1 and torch.cuda.is_bf16_supported(), 'Expose one BF16 GPU')
    parent = fixture.checked(folder/'scratch.pt', fixture.PARENT)
    data = torch.load(BytesIO(parent), map_location='cpu', weights_only=True)
    require(data['metadata']['teacher_free'] is True and data['config'] ==
            dict(width=192, depth=3, mechanics=True), 'Wrong parent')
    return parent, data['schema'], torch.device('cuda:0' if gpu else 'cpu')


def context(stream):
    import torch
    return torch.cuda.stream(stream) if stream is not None else nullcontext()


def sync(stream):
    if stream is not None:
        stream.synchronize()


def actor(folder, tag, exe, parent):
    import torch
    from model import load
    from stream_actor import StreamActor
    raw, schema, device = parent
    path, seed, _ = fixture.tape(folder, tag)
    policy, _ = load(BytesIO(raw), schema, device)
    return StreamActor(path, exe, policy.eval(), seed, stream=torch.cuda.Stream(device=device))


class Learner:
    """Reuse only the staged sequence table. Reinitialize every trainable tensor and RNG."""
    def __init__(self, folder, tag, exe, parent):
        import torch
        from resident import Resident
        import native
        self.parent = parent
        _, spec, device = parent
        self.gpu = device.type == 'cuda'
        self.stream = torch.cuda.Stream(device=device) if self.gpu else None
        path, self.seed, self.marker = fixture.tape(folder, tag)
        self.ref = fixture.PINS[tag][2]
        self.args = native.arguments(self.marker['identity']['args'] + ['--queued-ppo'])
        require(self.args.seed == self.seed and self.args.lr == 3e-6, 'Wrong learning schedule')
        if self.gpu:
            teacher_free_actor = actor(folder, tag, exe, parent)
            self.input, sequences = teacher_free_actor.warmup(with_sequences=True)
            del teacher_free_actor
            gc.collect()
            torch.cuda.empty_cache()
        else:
            from join_probe import capture
            self.args.device, self.args.bf16 = 'cpu', False
            deals = list(range(6))
            sequences, rows = capture(path, exe, deals)
            self.input = dict(verified_rows=rows, synthetic_deals=deals)
        with context(self.stream):
            self.cache = Resident(sequences, spec, self.args.length, device, beliefs=False)
        sync(self.stream)

    def prepare(self):
        import numpy as np
        import native, model
        from ordered_learner import Ordered
        raw, spec, device = self.parent
        with context(self.stream):
            net, _ = model.load(BytesIO(raw), spec, device)
            net.configure_indexing('padding')
            opt = native.native_optimizer(net, self.args.lr)
            ordered = Ordered(self.args, self.cache, True)
        sync(self.stream)
        return net, opt, ordered, np.random.default_rng(self.seed)

    def run(self, prepared, before_verify):
        import torch
        import learning, native, ordered_submit
        from integrated_evidence import _tensors
        net, opt, ordered, rng = prepared
        require(torch.are_deterministic_algorithms_enabled()
                and not torch.utils.deterministic.fill_uninitialized_memory, 'Wrong prefill')
        checks, metrics, elapsed = [], [], []
        with context(self.stream):
            start = last = perf_counter()
            for _ in range(2):
                metrics.append(ordered.run(learning.epoch, net, opt, self.cache.sequences, self.args,
                                           rng, rl=True, resident=self.cache))
                checks.append(dict(self.cache._submitted, **native.check_queued_state(net, opt)))
                del self.cache._submitted
                sync(self.stream)
                end = perf_counter()
                elapsed.append(end-last)
                last = end
            before_verify()
            evidence = dict(ordered_ppo=ordered.finish(), ppo_no_prefill=True, total_s=end-start,
                            ordered_submit=dict(queued=True, passes=checks))
            ordered_submit.verify([{}, dict(decisions=metrics[0]['choices']), *[dict(ppo=m) for m in metrics],
                                   evidence], True)
            output = BytesIO()
            torch.save(dict(model=net.state_dict(), optimizer=opt.state_dict()), output)
            digest = _tensors(output.getvalue(), gpu=self.gpu)
        if self.gpu:
            log = self.marker['log']
            require(digest == self.ref and rng.bit_generator.state == self.marker['shuffle']
                    and metrics == [r['ppo'] for r in log[-3:-1]]
                    and evidence['ordered_ppo'] == log[-1]['ordered_ppo'], 'Changed E428 PPO update')
        return dict(start=start, end=end, wall_s=end-start, epochs_s=elapsed, stores_sha256=digest,
                    shuffle=rng.bit_generator.state, ppo=metrics, coverage=evidence['ordered_ppo'], checks=checks)


def smoke(folder, exe):
    learner = Learner(folder, 'a0', exe, configure(folder, False))
    def repeat():
        proof = learner.run(learner.prepare(), lambda: None)
        return {k: v for k, v in proof.items() if not k.endswith('_s') and k not in ('start', 'end')}
    data = repeat()
    require(min(p['gathers'] for p in data['checks']) > 1 and data == repeat(),
            'Missing minibatches or changed deterministic two-pass CPU update')
    return dict(cpu_only=True, input=learner.input, repeat=data)


# Repeat the middle treatment to counterbalance warm-machine drift.
ORDER = ('serial', 'overlap', 'overlap', 'serial')
REVERSE = ('overlap', 'serial', 'serial', 'overlap')


def rounds(job, gate, *, learning, order):
    """One pair of lanes. No input preparation or integrity check may overlap a timed interval."""
    results = []
    for mode in order:
        prepared = job.prepare() if learning else None
        gate.wait()
        if mode == 'serial' and learning:
            gate.wait()

        def finish():
            if mode == 'serial' and not learning:
                gate.wait()
            gate.wait()

        if learning:
            result = job.run(prepared, finish)
            del prepared
        else:
            result = job.run(before_verify=finish)
        results.append(result)
    return results


def summarize(inference, updates, order):
    from statistics import median
    require(tuple(order) in (ORDER, REVERSE),
            'Expected balanced serial and concurrent trials')
    trials = []
    for mode, a, b in zip(order, inference, updates, strict=True):
        start, end = min(a['start'], b['start']), max(a['end'], b['end'])
        joint = min(a['end'], b['end'])-max(a['start'], b['start'])
        for row in (a, b):
            require(0 < row['wall_s'] == row['end']-row['start'], 'Invalid measured interval')
        if mode == 'serial':
            require(a['end'] <= b['start'], 'Unexpected overlap')
        else:
            require(joint > 0, 'No overlap')
        trials.append(dict(mode=mode, window_s=end-start, overlap_s=max(0., joint),
                           actor_s=a['wall_s'], learner_s=b['wall_s']))
    times = {kind: {k: median(t[k] for t in trials if t['mode'] == kind)
                    for k in ('window_s', 'actor_s', 'learner_s')} for kind in ('serial', 'overlap')}
    return dict(trials=trials, medians=times,
                speedup=times['serial']['window_s']/times['overlap']['window_s'])


def lane(gate, learning, folder, tag, exe, order, shared):
    """Use the same timing protocol with two CUDA contexts or two streams in one."""
    try:
        if not learning:
            gate.wait()  # learner captures and disposes its setup actor first
        parent = shared if shared is not None else configure(folder, True)
        import torch
        if learning:
            job = Learner(folder, tag, exe, parent)
            warm = job.run(job.prepare(), lambda: None)
            gate.wait()
        else:
            job = actor(folder, tag, exe, parent)
            warm = job.warmup()
        # Avoid resetting shared CUDA peaks while the other role is warming.
        gate.wait()
        if learning or shared is None:
            torch.cuda.reset_peak_memory_stats()
        gate.wait()
        trials = rounds(job, gate, learning=learning, order=order)
        gate.wait()
        result = dict(tag=tag, pid=os.getpid(), device=torch.cuda.get_device_name(),
                      torch=str(torch.__version__), cuda=torch.version.cuda,
                      stream=job.stream.cuda_stream, peak_bytes=torch.cuda.max_memory_allocated(),
                      warmup=warm, trials=trials)
        if learning:
            result['input'] = job.input
        return result
    except BaseException:
        gate.abort()
        raise


def paired_results(actor_future, learner_future):
    """Surface replay or optimizer failures even if the other role hit a broken barrier."""
    from threading import BrokenBarrierError
    for future in (actor_future, learner_future):
        error = future.exception()
        if error is not None and not isinstance(error, BrokenBarrierError):
            raise error
    return actor_future.result(), learner_future.result()


def benchmark(folder, exe, mode, pair, reverse):
    import multiprocessing as mp
    import threading
    from concurrent.futures import ThreadPoolExecutor, ProcessPoolExecutor
    order = REVERSE if reverse else ORDER
    learner, inference = (pair+str(i) for i in ([1, 0] if reverse else [0, 1]))
    if mode == 'shared':
        parent = configure(folder, True)
        gate = threading.Barrier(2, timeout=300)
        with ThreadPoolExecutor(max_workers=2) as executor:
            a, b = paired_results(
                executor.submit(lane, gate, False, folder, inference, exe, order, parent),
                executor.submit(lane, gate, True, folder, learner, exe, order, parent))
        require(a['pid'] == b['pid'] and a['stream'] != b['stream'], 'Expected distinct shared streams')
    else:
        require(mode == 'split', 'Wrong execution mode')
        ctx = mp.get_context('spawn')
        gate = ctx.Barrier(2, timeout=300)
        # Pass primitives only at process creation. Keep both processes alive
        # through the last round and read back only small JSON evidence.
        with ProcessPoolExecutor(2, mp_context=ctx, initializer=_set_gate, initargs=(gate,)) as pool:
            a, b = paired_results(
                pool.submit(_process, False, folder, inference, exe, order),
                pool.submit(_process, True, folder, learner, exe, order))
        require(a['pid'] != b['pid'], 'Expected two CUDA processes')
    require(a['device'] == b['device'], 'Mismatched devices')
    return dict(mode=mode, pair=pair, reverse=reverse, actor=a, learner=b,
                summary=summarize(a['trials'], b['trials'], order))


def _set_gate(gate):
    global _gate
    _gate = gate


def _process(learning, folder, tag, exe, order):
    return lane(_gate, learning, folder, tag, exe, order, None)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--exe', type=Path, required=True)
    p.add_argument('--inputs', type=Path, help='Compact, frozen output of stream_fixture.py')
    p.add_argument('--cuda', choices=('shared', 'split'))
    p.add_argument('--pair', choices=('a', 'b'), default='a')
    p.add_argument('--reverse', action='store_true', help='Swap actor/learner and counterbalance order')
    args = p.parse_args()
    os.environ.update(CUBLAS_WORKSPACE_CONFIG=':4096:8', OMP_NUM_THREADS='1',
                      MKL_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1', TRACE7_POLICY_THREADS='1')
    if not args.cuda:
        require(not args.reverse and args.pair == 'a', 'CPU uses the A0 fixture only')
        os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    with TemporaryDirectory() as tmp:
        folder = Path(tmp).resolve()/'source'
        if args.inputs:
            fixture.stage(args.inputs, folder)
        else:
            fixture.prepare(folder)
        exe = args.exe.resolve(strict=True)
        result = benchmark(folder, exe, args.cuda, args.pair, args.reverse) if args.cuda else smoke(folder, exe)
        print(json.dumps(result, allow_nan=False))


if __name__ == '__main__':
    main()
