"""Compare row indexing during recurrent PPO on one freshly audited rollout.

From game/, run e.g. python -B bench/neural/index_bench.py .neural/native-b/scratch
--iteration 2 --device cuda --repeat 2. Each trial starts at the same checkpoint
and AdamW state. Unused belief targets stay off. By default the readout
stays dense. Use --arms padding readout-padding moves-padding to isolate
the effect of moving the packing boundary from the readout to the inputs.
Use --arms padding board board-padding to compare per-block board projection
sharing. Use --arms padding links links-padding --require-exact to bound the
message sources while keeping dense projections and original destination order.
Use --arms links-padding incidence-padding to replace the bounded scatters by
one incidence matrix product. This can change rounding, especially in BF16.
Use --arms links-padding prefix-padding --require-exact to omit send and
receive projections before the first source or destination in each batch.
Use --arms padding padding-pointers padding-prior padding-both to compare
address and previous-action reads without changing either PPO pass.
Reducing the number of rows can change weight-gradient rounding. The
exactness gate rejects even a reproducible small difference.
Only the dense FP32 probe and the timed updates' results determine exactness.
Speedup includes staging. Warm reports also split staging and updates.
Use --arms padding pooled-padding to move the key and value projections
across the two board-attention products under a fixed two-pass schedule.
Use --arms padding padding-no-prefill in an isolated process to measure
deterministic memory prefill during PPO. Both passes must match dense
exactly, including parameters, optimizer state, metrics and FP32 probe.
Use --arms padding padding-live padding-segment to compact only catalogue
backward, then split live design zero into its own stable segment. Both
treatments include host planning, transfers and two-pass exactness gates.
Use --arms pass-six --epochs 2 for a scheduling comparison on the same blocks.
Use --arms padding pass-six pass-six-padding to require catalogue padding to
preserve the update and the FP32 probe separately within each schedule.
Grouping changes the learning trajectory, so compare timing and padding here
and measure playing strength separately.
For an isolated Nsight Compute pass, replace --repeat with --nvtx-update dense
and filter push/pop ranges with --nvtx --nvtx-include trace7-update/.
"""
import argparse
import hashlib
from contextlib import contextmanager, nullcontext
from copy import copy, deepcopy
import math
import os
from pathlib import Path
from statistics import median
import sys
from types import MethodType, SimpleNamespace
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from learning import PASS_SIX, epoch
from model import INDEX_MODES
from pack_bench import capture, emit, ppo_prefill, trial
from ppo_bench import profile_steps, state_digest
from resident import Resident, link_ranges

SHARED = {'shared': 'dense', 'shared-embedding': 'embedding', 'shared-padding': 'padding'}
BOARD = {'board': 'dense', 'board-padding': 'padding'}
PACK = {'readout': 'dense', 'moves': 'dense', 'readout-padding': 'padding', 'moves-padding': 'padding'}
LINKS = {'links': 'dense', 'links-padding': 'padding'}
INCIDENCE = 'incidence-padding'
PREFIX = 'prefix-padding'
POOLED = 'pooled-padding'
NO_PREFILL = 'padding-no-prefill'
CATALOGUE = {'padding-live': False, 'padding-segment': True}
POINTERS = {f'padding-{mode}': mode for mode in ('pointers', 'prior', 'both')}
ORDER = {PASS_SIX: 'dense', 'pass-six-padding': 'padding'}
INDEX_BY_ARM = {**SHARED, **BOARD, **PACK, **LINKS, **ORDER, **dict.fromkeys(POINTERS, 'padding'),
                INCIDENCE: 'padding', PREFIX: 'padding', POOLED: 'padding', NO_PREFILL: 'padding',
                **dict.fromkeys(CATALOGUE, 'padding')}


def configure_arm(net, arm, *, prefill_sweep=False):
    """Apply identical indexing and Resident options to timed and profiled replays."""
    net.configure_indexing(INDEX_BY_ARM.get(arm, arm))
    net.configure_move_packing(arm in ('moves', 'moves-padding'))
    layout = dict(share_registration=arm in SHARED, share_board=arm in BOARD, pack_readout=arm in PACK)
    if arm in LINKS or arm in (INCIDENCE, PREFIX):
        layout['bound_links'] = True
    if prefill_sweep or arm == NO_PREFILL:
        layout['prefill'] = arm != NO_PREFILL
    return layout


def incidence_members(net, pieces, board, offsets=None, prefix=0, link_bounds=None):
    """Only for Resident's validated, one-based, dense per-observation links."""
    if not torch.is_grad_enabled() and link_bounds is None:
        # pack_bench.trial probes the trained copy outside timing in dense FP32.
        return type(net)._members(net, pieces, board, offsets, prefix)
    width = board.size(1)
    if (not net.training or not torch.is_grad_enabled() or offsets is not None or prefix
            or link_bounds is None or len(link_bounds) != 2
            or any(not 0 <= lo < hi <= width for lo, hi in link_bounds)):
        raise ValueError('Incidence requires bounded dense PPO links')
    # Resident.link_ranges rejects out-of-observation destinations before upload.
    # Bound both channels by their union. Target zero can never receive a message.
    lo, hi = min(b[0] for b in link_bounds), max(b[1] for b in link_bounds)
    messages = net.send(pieces)
    targets = torch.arange(1, width + 1, device=board.device, dtype=board.dtype)[None, :, None]
    incidence = (targets == board[:, None, lo:hi, 20]).to(messages.dtype)
    # Add after conversion: two links from one piece to the same target count twice.
    incidence.add_(targets == board[:, None, lo:hi, 21])
    inbox = torch.bmm(incidence, messages[:, lo:hi])
    return net.local_norm(pieces + net.receive(inbox))


class PrefixLinks:
    """Resident's CPU source intervals plus a lower bound on both ends of every edge."""
    def __init__(self, board, info, indices):
        self.ranges = link_ranges(board, info, indices)  # validates both one-based channels
        sources, fields = np.nonzero(board[:, 20:22])
        rows = np.searchsorted(info[:, 0], sources, side='right') - 1
        first = np.full(len(info), len(board), dtype=np.int64)
        np.minimum.at(first, rows, board[sources, 20 + fields] - 1)
        self.live = np.minimum(first[indices].min(1), self.ranges[:, :, 0].min(1))

    def __getitem__(self, ids):
        return self.ranges[ids]


def prefix_members(net, pieces, board, offsets=None, prefix=0, link_bounds=None):
    if not torch.is_grad_enabled() and link_bounds is None:
        return type(net)._members(net, pieces, board, offsets, prefix)
    if (not net.training or not torch.is_grad_enabled() or offsets is not None or prefix
            or net.receive.bias is not None or link_bounds is None or len(link_bounds) != 2
            or not isinstance(link_bounds[0], int) or not 0 <= link_bounds[0] < board.size(1)):
        raise ValueError('Prefix requires bounded dense PPO links and bias-free receive')
    skip, bounds = link_bounds
    if not skip:
        return type(net)._members(net, pieces, board, link_bounds=bounds)
    # Only an empty channel's (0, 1) dummy can precede the proved suffix.
    # Keep a zero send even in an entirely empty minibatch for AdamW.
    suffix = tuple((0, 1) if (lo, hi) == (0, 1) else (lo - skip, hi - skip) for lo, hi in bounds)
    # Reuse Policy's scatter order and one-based offset handling. Zero input
    # through a bias-free receive contributes nothing to the prefix. Rejoin
    # before the one dense norm to preserve its parameter reduction order.
    layers = SimpleNamespace(send=net.send, receive=net.receive,
                             local_norm=lambda x: net.local_norm(torch.cat((pieces[:, :skip], x), 1)))
    return type(net)._members(layers, pieces[:, skip:].contiguous(), board[:, skip:], None, skip, suffix)


@contextmanager
def routing(net, arm):
    # deepcopy in trial/replay rebinds the method to each independent model.
    if arm in CATALOGUE:
        from catalogue_backward import routed
        with routed(net, CATALOGUE[arm]) as stats:
            yield dict(catalogue_reads=stats)
    elif arm in POINTERS:
        from pointer_read import configure
        reads = dict(pointers=0, prior=0)

        def counted(operation, key):
            def read(pieces, index):
                reads[key] += index.numel()  # Python shape only, no device synchronization
                return operation(pieces, index)
            return read if operation else None

        with patch.object(net, '_pointer_read', None, create=True):
            configure(net, POINTERS[arm])
            net._pointer_read = tuple(counted(fn, k) for fn, k in zip(net._pointer_read, reads, strict=True))
            yield dict(pointer_reads=reads)
    elif arm == POOLED:
        from pooled_attention import pooled_attention
        with pooled_attention(net) as stats:
            yield dict(cross_reads=stats)
    elif arm == PREFIX:
        counts = dict(member_rows_dense=0, member_rows_skipped=0)
        original = Resident.link_bounds

        def bounded(cache, blocks, width):
            bounds = original(cache, blocks, width)
            ids = [cache.index[id(s), start] for s, start in blocks]
            skip = min(width - 1, int(cache._links.live[ids].min()))
            n = len(ids) * cache.length
            counts['member_rows_dense'] += n * width
            counts['member_rows_skipped'] += n * skip
            return skip, bounds

        with patch('resident.link_ranges', PrefixLinks), patch.object(Resident, 'link_bounds', bounded), \
                patch.object(net, '_members', MethodType(prefix_members, net)):
            yield counts
    elif arm == INCIDENCE:
        with patch.object(net, '_members', MethodType(incidence_members, net)):
            yield {}
    else:
        yield {}


def arm_data(data, arm):
    """Keep the archived configuration intact across reversed repeats and profiling."""
    if arm not in ORDER:
        return data
    net, opt, sequences, args = data
    if args.bucket is not True or args.batch // args.length < 2:
        raise ValueError('pass-six requires a bucketed baseline with multiple blocks per update')
    options = copy(args)
    options.bucket = PASS_SIX
    return net, opt, sequences, options


@contextmanager
def update_range(cache, optimizer, device):
    """One gather through AdamW, excluding both adjacent metric reductions.

    Only this trial's Resident and optimizer are instrumented. Count across
    epoch boundaries and require a one-to-one gather/step sequence.
    """
    gathered = completed = 0
    opened = False
    report = dict(nvtx='trace7-update', update=4)
    original = cache.gather

    def gather(blocks, length, beliefs):
        nonlocal gathered, opened
        if gathered != completed:
            raise RuntimeError('Expected one optimizer step per PPO gather')
        gathered += 1
        if gathered == 4:
            torch.cuda.synchronize(device)
            torch.cuda.nvtx.range_push(report['nvtx'])
            opened = True
        batch = original(blocks, length, beliefs)
        if opened:
            state, board, actions = batch[0]
            report.update(blocks=len(blocks), length=length, rows=state.size(0),
                          board_width=board.size(1), action_width=actions.size(1))
        return batch

    def close():
        nonlocal opened
        if opened:
            opened = False
            try:
                torch.cuda.synchronize(device)
            finally:
                torch.cuda.nvtx.range_pop()

    def stepped(*_):
        nonlocal completed
        completed += 1
        if completed != gathered:
            raise RuntimeError('Optimizer step outside a PPO gather')
        close()

    with patch.object(cache, 'gather', gather), optimizer.register_step_post_hook(stepped):
        try:
            yield report
        finally:
            close()
    if completed < 4 or gathered != completed:
        raise RuntimeError('Need at least four complete PPO updates for NVTX')
    report['total_updates'] = completed


def replay(data, *, batches=None, nvtx=False, observer=None, share_registration=False, share_board=False,
           pack_readout=False, bound_links=False, prefill=None):
    """Restore the same initial weights, moments and block order on each pass."""
    net, opt, sequences, args = data
    net, opt = deepcopy((net, opt))
    net.history.flatten_parameters()
    cache = Resident(sequences, net.spec, args.length, net.device, beliefs=False,
                     share_registration=share_registration, share_board=share_board,
                     pack_readout=pack_readout, bound_links=bound_links)
    rng = np.random.default_rng(args.seed)
    if observer is not None and (nvtx or batches):
        raise ValueError('Use an independent replay for the update clock')
    if nvtx and batches:
        raise ValueError('Cannot combine NVTX and torch.profiler')
    scope = (observer(net, opt, cache) if observer is not None else
             update_range(cache, opt, net.device) if nvtx else
             profile_steps(opt, net.device, batches) if batches else nullcontext())
    with scope as report, ppo_prefill(prefill):
        metrics = [epoch(net, opt, sequences, args, rng, rl=True, resident=cache)
                   for _ in range(args.epochs)]
    return (state_digest(net, opt), metrics), report


def profile(data, batches, expected, **layout):
    """Separate from timing. Reject any trace changing the trained result."""
    actual, reports = replay(data, batches=batches, **layout)
    if actual != expected:
        raise RuntimeError('Profiling changed the training result')
    return reports[0]


def profile_update(data, **layout):
    expected, _ = replay(data, **layout)
    actual, report = replay(data, nvtx=True, **layout)
    if actual != expected:
        raise RuntimeError('NVTX replay changed model, optimizer or training metrics')
    return dict(**report, exact=True, state_sha256=actual[0], metrics=actual[1])


def benchmark(opts):
    prefill_sweep = NO_PREFILL in opts.arms
    if prefill_sweep and not torch.utils.deterministic.fill_uninitialized_memory:
        raise RuntimeError('Stock memory prefill must be enabled before capture')
    data = capture(opts)
    net = data[0]
    try:
        if prefill_sweep and (opts.arms != ['padding', NO_PREFILL] or data[3].epochs != 2):
            raise ValueError('Expected the stock and padded two-pass prefill comparison')
        if getattr(opts, 'nvtx_update', None):
            layout = configure_arm(net, opts.nvtx_update)
            emit(arm=opts.nvtx_update, **profile_update(data, **layout))
            return
        arms = ['dense', *opts.arms]
        expected, times = {}, {}
        paired = 'pass-six-padding' in arms
        pointers = bool(POINTERS.keys() & set(arms))
        catalogue = bool(CATALOGUE.keys() & set(arms))
        if catalogue and (not opts.require_exact or data[3].epochs != 2 or not data[3].profile
                          or not torch.are_deterministic_algorithms_enabled()
                          or torch.is_deterministic_algorithms_warn_only_enabled()):
            raise ValueError('Require strict deterministic two-pass catalogue comparison with exact checks')
        check_vectors = INCIDENCE in arms or PREFIX in arms or pointers or POOLED in arms or prefill_sweep or catalogue
        digests = {}
        controls = {}
        coverage = {}
        for i in range(opts.repeat + 1):
            for arm in (arms if i % 2 == 0 else reversed(arms)):
                layout = configure_arm(net, arm, prefill_sweep=prefill_sweep)
                # All arms skip unused beliefs and run the same dense FP32 probe.
                with routing(net, arm) as counts:
                    report, vectors = trial(*arm_data(data, arm), 'skip', **layout)
                report.update(counts)
                if arm in CATALOGUE:
                    for name, stats in counts['catalogue_reads'].items():
                        live, allocated = (sum(m['padding'][name][k] for m in report['metrics'])
                                           for k in ('live', 'allocated'))
                        hidden = stats['zero']
                        key = stats['calls'], live, allocated, hidden
                        if (not 0 < hidden <= live <= allocated or stats['allocated'] != allocated
                                or stats['reduced'] != live or stats['live'] != live
                                or stats['segmented'] != (hidden if CATALOGUE[arm] else 0)
                                or key != coverage.setdefault(name, key)):
                            raise RuntimeError('Incomplete catalogue backward coverage')
                if arm == POOLED:
                    reads = counts['cross_reads']
                    pads = [m['padding'] for m in report['metrics']]
                    if (len(pads) != 2 or reads['observations'] != 2 * sum(p['steps']['allocated'] for p in pads)
                            or reads['source_rows'] != 2 * sum(p[k]['allocated'] for p in pads
                                                              for k in ('board', 'actions'))
                            or min(reads['calls'], reads['observations'], reads['dense_macs'], reads['pooled_macs']) <= 0):
                        raise RuntimeError('Incomplete pooled attention coverage')
                if arm in POINTERS:
                    enabled = POINTERS[arm]
                    actions, board = (sum(m['padding'][k]['allocated'] for m in report['metrics'])
                                      for k in ('actions', 'board'))
                    if counts['pointer_reads'] != dict(pointers=2 * actions if enabled != 'prior' else 0,
                                                       prior=board if enabled != 'pointers' else 0):
                        raise RuntimeError('Incomplete pointer read coverage')
                report['arm'] = arm
                key = report['state_sha256'], report['metrics']
                if key != expected.setdefault(arm, key):
                    raise RuntimeError(f'Inconsistent repeated trial for {arm}')
                if check_vectors:
                    hashes = {k + '_sha256': hashlib.sha256(v.contiguous().numpy()).hexdigest()
                              for k, v in zip(('parameter', 'optimizer', 'probe'), vectors, strict=True)}
                    if hashes != digests.setdefault(arm, hashes):
                        raise RuntimeError(f'Inconsistent repeated state or probe for {arm}')
                    report.update(hashes)
                if not i and arm == 'dense':
                    reference = vectors
                delta = {k: float((a - b).abs().max()) for k, a, b in
                         zip(('parameter', 'optimizer', 'probe'), reference, vectors, strict=True)}
                if not all(map(math.isfinite, delta.values())):
                    raise RuntimeError('Nonfinite state or fixed probe')
                if prefill_sweep and (report.get('ppo_prefill') is not (arm != NO_PREFILL)
                                      or len(report['metrics']) != 2 or key != expected['dense']
                                      or digests[arm] != digests['dense'] or any(delta.values())):
                    raise RuntimeError(f'Invalid prefill configuration or drift from stock in {arm}')
                if POOLED in arms and arm == 'padding' and (key != expected['dense'] or any(delta.values())
                                                            or digests[arm] != digests['dense']):
                    raise RuntimeError('Unexpected drift in the paired padding control')
                if paired and arm in ('dense', 'padding', *ORDER):
                    # The user may list the padded arm first. Compare all
                    # repetitions to the first result for this order only.
                    group = PASS_SIX if arm in ORDER else 'dense'
                    first, prior = controls.setdefault(group, (key, vectors))
                    if key != first or not all(torch.equal(a, b) for a, b in zip(prior, vectors, strict=True)):
                        raise RuntimeError(f'Catalogue padding changed state, metrics or probe within {group}')
                    report['verified_order'] = group
                emit(cold=i == 0, exact=key == expected['dense'] and digests.get(arm) == digests.get('dense'),
                     max_abs_delta=delta, **report)
                if i:
                    times.setdefault(arm, []).append(report)
        elapsed = {k: median(r['seconds'] for r in v) for k, v in times.items()}
        exact = {k: v == expected['dense'] and digests.get(k) == digests.get('dense') for k, v in expected.items()}
        split = {}
        if catalogue or (BOARD.keys() | PACK.keys() | LINKS.keys() | ORDER.keys() | POINTERS.keys() | {POOLED, NO_PREFILL}) & times.keys():
            split['warm_prep_s'] = {k: median(r['prep_s'] for r in v) for k, v in times.items()}
            split['warm_updates_s'] = {k: median(sum(r['epochs_s']) for r in v) for k, v in times.items()}
        if paired and elapsed:
            split['padding_speedup'] = {'dense': elapsed['dense'] / elapsed['padding'],
                                        PASS_SIX: elapsed[PASS_SIX] / elapsed['pass-six-padding']}
        emit(warm_seconds=elapsed, speedup={k: elapsed['dense'] / t for k, t in elapsed.items()},
             exact=exact, **split)
        if opts.profile_batches:
            for arm in arms:
                layout = configure_arm(net, arm, prefill_sweep=prefill_sweep)
                with routing(net, arm):
                    emit(arm=arm, profiled=opts.profile_batches,
                         **profile(arm_data(data, arm), opts.profile_batches, expected[arm], **layout))
        if opts.require_exact and not all(exact.values()):
            raise RuntimeError('Indexing changed model, optimizer, training metrics or fixed probe')
    finally:
        net.configure_indexing('dense')
        net.configure_move_packing(False)


def arguments(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run', type=Path)
    parser.add_argument('--iteration', type=int, default=0)
    parser.add_argument('--games', type=positive)
    parser.add_argument('--device', choices=('cpu', 'cuda'), default='cpu')
    parser.add_argument('--exe', type=Path)
    parser.add_argument('--runtime')
    parser.add_argument('--audit-workers', type=positive)
    parser.add_argument('--epochs', type=positive)
    parser.add_argument('--repeat', type=int, help='Warm repeats after one cold pass (default 2)')
    parser.add_argument('--arms', nargs='+', choices=(*INDEX_MODES[1:], *INDEX_BY_ARM),
                        help='Alternatives to compare against the automatic dense baseline')
    parser.add_argument('--board-library', type=Path,
                        help='Use this trusted local Rust board packer for the board arms only')
    parser.add_argument('--require-exact', action='store_true')
    parser.add_argument('--profile-batches', type=positive, help='Trace extra updates outside timing')
    parser.add_argument('--nvtx-update', nargs='?', const='dense', choices=(*INDEX_MODES, *BOARD, *PACK, *LINKS),
                        help='Only replay this arm twice, marking update four on the second pass')
    opts = parser.parse_args(argv)
    if opts.nvtx_update and (opts.device != 'cuda' or opts.profile_batches or opts.arms
                             or opts.repeat is not None or opts.require_exact):
        parser.error('Use --nvtx-update with --device cuda and without benchmark or torch.profiler options')
    if opts.repeat is None:
        opts.repeat = 2
    if opts.arms is None:
        opts.arms = INDEX_MODES[1:]
    if CATALOGUE.keys() & set(opts.arms):
        if opts.arms != ['padding', *CATALOGUE] or opts.epochs not in (None, 2):
            parser.error('Compare padding, padding-live and padding-segment on the original two-pass schedule')
        opts.epochs, opts.require_exact = 2, True
    if NO_PREFILL in opts.arms:
        if opts.arms != ['padding', NO_PREFILL] or opts.epochs not in (None, 2):
            parser.error('Compare padding and padding-no-prefill on the original two-pass schedule only')
        opts.epochs, opts.require_exact = 2, True
    if POOLED in opts.arms:
        if opts.arms != ['padding', POOLED] or opts.epochs not in (None, 2):
            parser.error('Compare pooled attention against padding on the original two-pass schedule')
        opts.epochs = 2
    if POINTERS.keys() & set(opts.arms):
        if (opts.arms[0] != 'padding' or set(opts.arms[1:]) - POINTERS.keys()
                or opts.epochs not in (None, 2)):
            parser.error('Compare pointer reads with padding first on the original two-pass schedule only')
        opts.epochs = 2
    for arm in (INCIDENCE, PREFIX):
        if arm in opts.arms and set(opts.arms) != {'links-padding', arm}:
            parser.error(f'Compare {arm} with links-padding on the original schedule only')
    if 'pass-six-padding' in opts.arms and not {'padding', PASS_SIX}.issubset(opts.arms):
        parser.error('Include both padding and pass-six for the two scheduling controls')
    if ORDER.keys() & set(opts.arms) and opts.require_exact:
        parser.error('pass-six changes optimizer batch order and cannot use --require-exact')
    if opts.board_library and not (opts.nvtx_update in BOARD or not opts.nvtx_update and BOARD.keys() & set(opts.arms)):
        parser.error('--board-library needs a board arm')
    if min(opts.repeat, opts.iteration) < 0 or len(set(opts.arms)) != len(opts.arms):
        parser.error('Expected nonnegative repeat and iteration and no duplicate arms')
    return opts


if __name__ == '__main__':
    opts = arguments()
    if opts.board_library:
        os.environ['TRACE7_BOARD_LIBRARY'] = str(opts.board_library.resolve(strict=True))
    if 'TRACE7_BOARD_LIBRARY' in os.environ and (opts.nvtx_update in BOARD or BOARD.keys() & set(opts.arms)):
        lib = Path(os.environ['TRACE7_BOARD_LIBRARY'])
        emit(board_library_sha256=hashlib.sha256(lib.read_bytes()).hexdigest())
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    benchmark(opts)
