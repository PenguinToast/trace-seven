"""Compare three Resident PPO paths on one newly audited compact 5–9 pass rollout.

Run from game/ with a native output folder containing args.json and 0000.json.
No optimizer update escapes a trial and no model is written. For later rounds
restore the preceding AdamW moments, restarting the block shuffle seed equally
for all arms. This is a timing harness, not a continuation of the saved run.
"""
import argparse
from contextlib import contextmanager
from copy import deepcopy
import hashlib
import json
import math
import os
from pathlib import Path
from statistics import median
import sys
from tempfile import TemporaryDirectory
import time
from types import SimpleNamespace
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
from collect import positive
from learning import epoch
from resident import Resident
from ppo_bench import state_digest


def emit(**record):
    print(json.dumps(record, allow_nan=False), flush=True)


def archived_round(run, iteration, games=None):
    """Match the original CLI's implied flags to the expanded worker schedule."""
    args = SimpleNamespace(**json.loads((run / 'args.json').read_bytes()))
    path = run / f'{iteration:04d}.json'
    schedule = json.loads(path.read_bytes())
    # Linked profiles imply history even when the CLI flag is off.
    flags = ('current_links', 'access_links', 'corp_text', 'run_history', 'captions', 'subroutines', 'live_ice', 'forced_passes')
    if any(type(getattr(args, k, False)) is not bool for k in flags):
        raise ValueError('Invalid compact profile flags')
    args.corp_text = getattr(args, 'corp_text', False)
    links = getattr(args, 'access_links', False)
    args.run_history = getattr(args, 'run_history', False) or args.corp_text or links
    worker = dict(corp_text=args.corp_text, access_links=links, run_history=args.run_history, captions=True,
                  subroutines=True, live_ice=True, forced_passes=True)
    worker['current_links'] = getattr(args, 'current_links', False)
    expected = native.manual_profile(**worker)
    if (args.profile != expected or not (args.captions or args.run_history) or not args.forced_passes
            or any(schedule.get(k, False) is not v for k, v in worker.items())
            or args.belief_mode != 'none' or args.transfer or args.reference or not args.audit_workers
            or not args.stream_audit or not args.repair_mismatches):
        raise ValueError('Use an audited compact 5–9 pass native run with matching checkpoint and schedule')
    if games is not None:
        if not 0 < games <= schedule['games']:
            raise ValueError('Invalid game count for this workload')
        schedule['games'] = games
        schedule['pairs'] = schedule['pairs'][:games]
    args.parallel = schedule['parallel'] = min(schedule['parallel'], schedule['games'])
    return args, schedule


def capture(opts):
    """Intercept the first update *after* native's vanilla audit and repair."""
    args, schedule = archived_round(opts.run, opts.iteration, opts.games)
    args.checkpoint = (opts.run / f'{opts.iteration - 1:04d}.pt' if opts.iteration else Path(args.checkpoint))
    sha = hashlib.sha256(args.checkpoint.read_bytes()).hexdigest()
    if not opts.iteration and sha != args.checkpoint_sha256:
        raise ValueError('Source checkpoint changed')
    args.audit_workers = opts.audit_workers or min(args.audit_workers, schedule['games'])
    args.exe = opts.exe or Path(args.exe)
    args.runtime = opts.runtime or args.runtime
    args.device = opts.device
    if args.device == 'cpu':
        args.bf16 = args.cuda_graphs = args.compact_graphs = False
        args.pinned_readback = False
    args.iterations = 1
    epochs = opts.epochs or args.epochs
    if epochs < 1:
        raise ValueError('Expected at least one epoch')
    # Defer all staging until the timed comparisons. Stop before the first
    # optimizer update instead of duplicating the rollout or audit paths.
    args.epochs, args.resident, args.pack_readout = 1, False, False
    captured = []

    class Ready(Exception):
        pass

    def intercept(net, optimizer, sequences, config, rng, *, rl, resident):
        if not rl or resident is not None or len(sequences) != 2 * schedule['games']:
            raise RuntimeError('Unusable first PPO batch')
        captured.extend((net, optimizer, sequences))
        raise Ready

    with TemporaryDirectory() as folder:
        args.workload, args.output = Path(folder) / 'schedule.json', Path(folder) / 'rollout'
        args.workload.write_text(json.dumps(schedule), encoding='utf8')
        with patch.object(native, 'epoch', intercept):
            try:
                native.run(args)
            except Ready:
                pass
            else:
                raise RuntimeError('Did not intercept the rollout')
        if not (args.output / '0000.audit.json').is_file():
            raise RuntimeError('Missing audit')
    net, opt, sequences = captured
    net.train()  # Drop the inference-only card cache before cloning.
    args.epochs = epochs
    if opts.iteration:
        saved = torch.load(args.checkpoint, map_location='cpu', weights_only=True)
        rates = [g['lr'] for g in opt.param_groups]
        opt.load_state_dict(saved['optimizer'])
        for group, rate in zip(opt.param_groups, rates, strict=True):
            group['lr'] = rate
    emit(checkpoint=sha, profile=args.profile, iteration=opts.iteration, games=schedule['games'], batch=args.batch,
         epochs=epochs, device=args.device, bf16=args.bf16, seed=args.seed, length=args.length,
         lr=args.lr, initial_state=state_digest(net, opt))
    return net, opt, sequences, args


def probe(net, cache, sequences):
    """Fixed recurrent blocks in dense FP32, outside the timing region."""
    blocks = [(s, 0) for s in sequences[:32]]
    inputs, hidden, *_ = cache.gather(blocks, cache.length, False)
    with torch.no_grad():
        logits, value, *_ = net(*inputs, hidden, compute_belief=False)
        return torch.cat((logits.softmax(1).flatten(), value)).cpu()


@contextmanager
def ppo_prefill(enabled):
    """Disposable, single-process benchmark only. Never relax algorithm selection.

    Only the known-value prefill of uninitialized allocations changes. Leave
    staging and FP32 validation outside this process-global switch.
    """
    if enabled is None:
        yield
        return
    settings = torch.utils.deterministic
    original = settings.fill_uninitialized_memory
    if not original or not torch.are_deterministic_algorithms_enabled() or torch.is_deterministic_algorithms_warn_only_enabled():
        raise RuntimeError('Require strict deterministic algorithms and stock memory prefill')
    try:
        settings.fill_uninitialized_memory = enabled
        if settings.fill_uninitialized_memory is not enabled:
            raise RuntimeError('Unable to configure PPO memory prefill')
        yield
    finally:
        settings.fill_uninitialized_memory = original


def trial(net, initial_opt, sequences, args, arm, *, share_registration=False, share_board=False,
          pack_readout=False, bound_links=False, prefill=None):
    model, opt = deepcopy((net, initial_opt))
    # deepcopy separates cuDNN's recurrent parameter buffers. Rebuild the
    # normal training layout before the clock starts for every arm.
    model.history.flatten_parameters()
    rng = np.random.default_rng(args.seed)
    cuda = args.device == 'cuda'
    if arm == 'baseline':
        # Reproduce both the old label scan/staging and unused belief graph.
        def original(module, inputs, kwargs):
            kwargs['compute_belief'] = True
        model.register_forward_pre_hook(original, with_kwargs=True)

    def clock():
        if cuda:
            torch.cuda.synchronize()
        return time.perf_counter()

    if cuda:
        torch.cuda.reset_peak_memory_stats()
    start = clock()
    cache = Resident(sequences, model.spec, args.length, model.device,
                     beliefs=arm == 'baseline', pack_readout=pack_readout or arm == 'packed',
                     share_registration=share_registration, share_board=share_board, bound_links=bound_links)
    prep = clock()-start
    times, metrics = [], []
    with ppo_prefill(prefill):
        for _ in range(args.epochs):
            t = clock()
            metrics.append(epoch(model, opt, sequences, args, rng, rl=True, resident=cache))
            times.append(clock()-t)
    seconds = clock()-start
    report = dict(arm=arm, seconds=seconds, prep_s=prep, epochs_s=times, metrics=metrics,
                  rows_s=sum(m['steps'] for m in metrics)/seconds,
                  choices_s=sum(m['choices'] for m in metrics)/seconds,
                  peak_mib=torch.cuda.max_memory_allocated()//2**20 if cuda else None,
                  state_sha256=state_digest(model, opt))
    if prefill is not None:
        report['ppo_prefill'] = prefill
    if pack_readout or arm == 'packed':
        if not cache.packed_action_rows:
            raise RuntimeError('Move readout packing was requested but never used')
        report.update(readout_rows=cache.packed_action_rows,
                      dense_action_slots=cache.dense_action_slots,
                      omitted_readout_rows=cache.dense_action_slots - cache.packed_action_rows)
    if share_registration:
        report['shared_registration'] = cache.shared_registration
        # Count per allocated PPO board, including padded tail steps.
        if all('padding' in m for m in metrics):
            report['board_rows_saved'] = sum(m['padding']['steps']['allocated'] // args.length
                                             for m in metrics) * (args.length-1) * cache.shared_registration
    if bound_links:
        if not cache.dense_link_rows:
            raise RuntimeError('Bounded links were requested but never used')
        width = model.send[0].out_features
        report.update(host_link_rows=cache.link_rows[0], server_link_rows=cache.link_rows[1],
                      link_elements=sum(cache.link_rows) * width, dense_link_elements=cache.dense_link_rows * width)
    if share_board:
        # Count all timed epochs. Unique rows exclude padding, while projected
        # rows include the dummy row for each minibatch. Staging is paid once.
        if not cache.board_rows_projected:
            raise RuntimeError('Shared board projection was requested but never used')
        report.update(board_rows_live=cache.board_rows_live * len(metrics),
                      board_rows_unique=cache.board_rows_unique * len(metrics),
                      board_rows_projected=cache.board_rows_projected)
        if all('padding' in m for m in metrics):
            allocated = sum(m['padding']['board']['allocated'] for m in metrics)
            report['board_rows_saved'] = allocated - cache.board_rows_projected
    outputs = probe(model, cache, sequences)
    def vector(values):
        return torch.cat([v.detach().flatten() for v in values]).cpu()
    parameters = vector(model.parameters())
    moments = vector(t for p in model.parameters() for t in opt.state.get(p, {}).values())
    return report, (parameters, moments, outputs)


def benchmark(opts):
    args = capture(opts)
    expected, times = {}, {}
    arms = ['baseline', 'skip', 'packed']
    for i in range(opts.repeat + 1):
        for arm in (arms if i % 2 == 0 else reversed(arms)):
            report, vectors = trial(*args, arm)
            key = report['state_sha256'], report['metrics']
            if key != expected.setdefault(arm, key):
                raise RuntimeError(f'Inconsistent repeated trial for {arm}')
            if arm == 'skip' and key != expected['baseline']:
                raise RuntimeError('Skipping unused belief changed weights, optimizer or metrics')
            if i == 0 and arm == 'baseline':
                reference = vectors
            delta = {k: float((a-b).abs().max()) for k, a, b in
                     zip(('parameter', 'optimizer', 'probe'), reference, vectors, strict=True)}
            if not all(map(math.isfinite, delta.values())):
                raise RuntimeError('Nonfinite state or fixed probe')
            emit(cold=i == 0, max_abs_delta=delta, **report)
            if i:
                times.setdefault(arm, []).append(report['seconds'])
    if times:
        elapsed = {k: median(v) for k, v in times.items()}
        emit(warm_seconds=elapsed, speedup={k: elapsed['baseline']/v for k, v in elapsed.items()})


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run', type=Path)
    parser.add_argument('--iteration', type=int, default=0)
    parser.add_argument('--games', type=positive)
    parser.add_argument('--device', choices=('cpu', 'cuda'), default='cpu')
    parser.add_argument('--exe', type=Path)
    parser.add_argument('--runtime')
    parser.add_argument('--audit-workers', type=positive)
    parser.add_argument('--epochs', type=positive)
    parser.add_argument('--repeat', type=int, default=2, help='Measured repeats after a cold pass, zero for smoke only')
    opts = parser.parse_args()
    if min(opts.repeat, opts.iteration) < 0:
        parser.error('Invalid iteration or repeat count')
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    benchmark(opts)
