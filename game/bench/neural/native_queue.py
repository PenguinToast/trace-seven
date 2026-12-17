"""Fixed-action native scaling study. No new training data or checkpoint updates.

All modes visit the same ordered set of archived games. Each queue is
independent. A second cohort overlaps the simulator with the other cohort's
forward pass, in a deterministic round robin. The policy never sees a future
action. Only the driver holds the scripted responses.

Compare warm wall times. The model and graph cache persist across modes,
queue settings and ceiling warmups. The legacy cold flag aliases first_trial
even when the cache is populated. pack_s ends on submission, so forward_s
includes outstanding transfer waits. This replay skips action sampling,
trajectory recording (including history readback), referee retries and PPO.

The staged ceiling samples real frames across the full width distribution.
rows_s is measured on the sample. estimated_rows_s combines measured mean
seconds per frame with the exact replay mean rows per frame. Repeats time
the same sample, so neither rate establishes a precise GPU fraction.
"""
import argparse
from collections import Counter
from contextlib import contextmanager, ExitStack, nullcontext
from dataclasses import dataclass
import heapq
import hashlib
import json
import os
from pathlib import Path
import random
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter, process_time

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from inference import RolloutGraphs, estimate_shapes
from model import load, TEXT_PROFILE
from native import Driver, POLICY_LIMIT, SEATS, manual_schema, schedules
from native_audit import _verify
from panel import digest

_NO_TRACE = nullcontext()

try:
    import psutil
except ImportError:
    psutil = None


@dataclass(frozen=True)
class Deal:
    seed: str
    pair: list
    choices: list
    expected: dict


PROFILE = dict(forced_passes=True, live_ice=True, subroutines=True, captions=True, mode='policy', warmup=0)


def archive(folder):
    args = json.loads((folder / 'args.json').read_bytes())
    path = folder.parent / 'workload.json'
    ck = folder.with_suffix('.pt')
    if (args['profile'] != TEXT_PROFILE + '-pass' or not args['stream_audit'] or args['transfer']
            or args['checkpoint_sha256'] != digest(ck) or args['workload_sha256'] != digest(path)
            or args['iterations'] <= 0 or folder.name not in ('scratch', 'imitation')):
        raise ValueError('Expected original audited compact 5 self-play')
    rounds = schedules(json.loads(path.read_bytes()), args['iterations'], args['parallel'])
    deals = []
    for index, plan in enumerate(rounds):
        file = folder / f'{index:04d}.json'
        if json.loads(file.read_bytes()) != dict(plan, **PROFILE):
            raise ValueError('Original registrations changed')
        audit = json.loads(file.with_suffix('.audit.json').read_bytes())
        choices = json.loads(file.with_suffix('.choices.json').read_bytes())
        if (not audit['streamed'] or not set(audit['disputed']) <= set(audit['replayed'])
                or len(choices) != plan['games']):
            raise ValueError('Missing audit')
        for i, (pair, seq, row) in enumerate(zip(plan['pairs'], choices, audit['checked'], strict=True)):
            if (row['deal'] != i or row['winner'] not in SEATS or not seq
                    or len(seq) + row['passes'] != row['steps'] or not 0 <= row['passes'] < row['steps'] <= POLICY_LIMIT
                    or len(bytes.fromhex(row['digest'])) != 32):
                raise ValueError('Bad terminal or incomplete trace')
            deals.append(Deal(f"{plan['seed']}/{i}", pair, seq, row))
    return deals, ck


@dataclass
class Queue:
    begin: int
    deals: list
    width: int
    workload: Path
    seeds: Path


def plan_queues(parent, deals, depth, slots):
    """Never mix, repeat or omit a deal when changing queue depth."""
    if not deals or min(slots, depth) <= 0 or len(deals) % depth:
        raise ValueError('Use a whole number of equal queues')
    width = min(depth, slots)
    queues = []
    for i in range(0, len(deals), depth):
        items = deals[i:i+depth]
        job = Queue(i, items, width, parent/f'{i}.json', parent/f'{i}.seeds.json')
        spec = dict(seed='frozen-replay', games=depth, parallel=width, pairs=[d.pair for d in items], **PROFILE)
        job.workload.write_text(json.dumps(spec), encoding='utf8')
        job.seeds.write_text(json.dumps([d.seed for d in items]), encoding='utf8')
        queues.append(job)
    return queues


@contextmanager
def actor(exe, job, threads):
    lineups = [dict(index=i, corp='net', runner='net') for i in range(len(job.deals))]
    env = dict(os.environ, TRACE7_POLICY_THREADS=str(threads))
    with subprocess.Popen([exe, 'replay-policy', job.workload, job.seeds], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, env=env) as proc:
        sim = Driver(proc, lineups, job.width, True, shadow=True, live_ice=True, subroutines=True, captions=True)
        try:
            sim.monitor = psutil.Process(proc.pid) if psutil else None
            sim.cpu = None
            yield sim
            if sim.remaining[0] or sim.pending:
                raise RuntimeError('Incomplete queue')
            proc.stdin.close()
            if proc.stdout.read(1) or proc.wait() != 0:
                raise RuntimeError('Simulator did not close cleanly')
        finally:
            if proc.poll() is None:
                proc.kill()


def statistics(sizes):
    hist = Counter(sizes)
    return dict(calls=len(sizes), rows=sum(sizes), mean=float(np.mean(sizes)), median=float(np.median(sizes)),
                below_64=sum(n for k, n in hist.items() if k < 64), histogram=dict(sorted(hist.items())))


def dispatch(lengths, slots):
    """Lengths must be available offline. Never reorder jobs by duration."""
    left = list(lengths)
    if not left or min(left) < 1 or slots < 1:
        raise ValueError('Need positive lengths and slots')
    ends = left[:slots]
    heapq.heapify(ends)
    for n in left[slots:]:
        heapq.heapreplace(ends, ends[0] + n)
    events = Counter(ends)
    sizes, current, live = [], 0, len(ends)
    for tick in sorted(events):
        sizes.extend([live] * (tick - current))
        live -= events[tick]
        current = tick
    return sizes


class WidthSample:
    """Take one systematic sample of complete frames, then replay in time order."""

    def __init__(self, sampler, sizes):
        if not sizes or min(sizes) <= 0:
            raise ValueError('Expected positive frame sizes')
        self.sampler, self.sizes = sampler, sizes
        n = len(sizes)
        k = min(n, sampler.count)
        rng = random.Random(sampler.seed)
        order = list(range(n))
        rng.shuffle(order)  # Break width ties without favoring an early queue.
        order.sort(key=sizes.__getitem__)
        # Equally spaced ranks with one random origin. Each frame has
        # probability k/n even when k does not evenly divide n.
        offset = rng.randrange(n)
        self.indices = {order[(j*n + offset)//k] for j in range(k)}
        self.seen = 0

    def observe(self, batch):
        if self.seen >= len(self.sizes) or len(batch) != self.sizes[self.seen]:
            raise ValueError('Unexpected ceiling frame width')
        if self.seen in self.indices:
            self.sampler.observe(batch)
        self.seen += 1

    def measure(self, repeat):
        if self.seen != len(self.sizes):
            raise ValueError('Incomplete ceiling dispatch')
        report = self.sampler.measure(repeat=repeat)
        if report['frames'] != len(self.indices) or report['rows'] != sum(self.sizes[i] for i in self.indices):
            raise ValueError('Incomplete ceiling sample')
        rows = sum(self.sizes)
        # Use total timed seconds across repeats, never average frame rates.
        mean = rows / self.seen
        report.update(sampling='systematic_by_width', sampled_indices=sorted(self.indices),
                      seen_frames=self.seen, seen_rows=rows, mean_rows=mean,
                      sample_mean_rows=report['rows']/report['frames'],
                      estimated_rows_s=mean * report['frames'] * repeat / report['seconds'])
        return report


def canonical(frames, total):
    """Compare model predictions at the same (game, decision) after timing."""
    # Store one flat vector per menu, indexed in game-major order. Group
    # exact-width rows for vectorized comparison independent of padding.
    values = np.empty(total, dtype=np.float32)
    counts = np.zeros(total, dtype=np.int32)
    for indices, sizes, scores in frames:
        if (scores.ndim != 2 or len(scores) != len(indices) or scores.shape[1] != max(sizes) + 1
                or not np.isfinite(scores[:, -1]).all()):
            raise ValueError('Invalid values or output size')
        counts[indices] = sizes
        values[indices] = scores[:, -1]
    if (counts < 1).any() or sum(len(f[0]) for f in frames) != total:
        raise ValueError('Incomplete prediction coverage')
    offsets = np.cumsum(counts, dtype=np.int64) - counts
    logits = np.empty(int(counts.sum()), dtype=np.float32)
    for indices, sizes, scores in frames:
        cols = np.arange(scores.shape[1] - 1)
        mask = cols < np.asarray(sizes)[:, None]
        data = scores[:, :-1]
        if not np.isfinite(data[mask]).all() or not np.isneginf(data[~mask]).all():
            raise ValueError('A menu changed')
        logits[(offsets[indices, None] + cols)[mask]] = data[mask]
    sha = hashlib.sha256(counts.tobytes())
    sha.update(values.tobytes())
    sha.update(logits.tobytes())
    return sha.hexdigest(), counts, values, logits


def differences(old, new):
    digest0, counts, v, logits = old
    digest1, other, w, after = new
    if not np.array_equal(counts, other):
        raise ValueError('Changed legal actions')
    offsets = counts.cumsum() - counts
    changed, tv = 0, 0.
    for n in np.unique(counts[counts > 1]):
        ix = offsets[counts == n, None] + np.arange(n)
        def probs(data):
            rows = data[ix].astype(np.float64)
            p = np.exp(rows - rows.max(1, keepdims=True))
            return p / p.sum(1, keepdims=True)
        a, b = probs(logits), probs(after)
        changed += int((a.argmax(1) != b.argmax(1)).sum())
        tv += float(np.abs(a-b).sum()) / 2
    return dict(exact=digest0 == digest1, changed=changed, mean_tv=tv/max(1, int((counts > 1).sum())),
                max_value_difference=float(np.abs(v-w).max()))


class Pipeline:
    """Stage one independent cohort while the prior cohort is on device.

    Keep two outstanding copies at most, all on one stream. The second
    submission uses a different host buffer. The previous frame must be
    completed and answered before the same simulator advances again.
    """

    def __init__(self, first, cohorts):
        from arena import _Readback
        from native_forward import Forward
        if not first.optimized:
            raise ValueError('Pipeline requires packed inference')
        self.workers = [first] + [
            Forward(first.model, first.graphs, first.games, optimized=True) for _ in range(cohorts-1)]
        self.copies = [_Readback(first.model.device) for _ in self.workers]
        self.wait_s = self.submit_s = 0.

    @torch.inference_mode()
    def submit(self, lane, batch):
        worker, copy = self.workers[lane], self.copies[lane]
        logits, value, _, ready = worker.step(batch, bf16=worker.graphs is not None)
        with torch.profiler.record_function('queue.submit') if worker.profile else _NO_TRACE:
            host = copy.start(torch.cat((logits.float(), value[:, None]), dim=1))
        self.submit_s += perf_counter() - ready
        return worker.shape, (copy, host)

    def finish(self, receipt):
        copy, host = receipt
        before = perf_counter()
        copy.wait()
        result = host.numpy().copy()
        self.wait_s += perf_counter() - before
        return result


@torch.inference_mode()
def execute(queues, exe, threads, cohorts=1, forward=None, sample=None, timeline=None, *, pipeline=False):
    if not 1 <= cohorts <= len(queues) or threads < cohorts or threads % cohorts:
        raise ValueError('Need a positive and equal number of threads per cohort')
    lengths = [len(d.choices) for q in queues for d in q.deals]
    starts = np.cumsum(lengths) - lengths
    frames, sizes, shapes = [], [], []
    read_s = send_s = 0.
    choices = incoming = outgoing = 0
    dispatch_hash = hashlib.sha256()
    begins, cpu = [], []
    peak = 0
    # Each dense seat is a view into a previous batch. Retire it as in
    # arena.play so a finished deal cannot pin the full batch indefinitely.
    # Packed history has fixed storage and unique, never reused global ids.
    memory = forward._memory if forward is not None and not forward.optimized else None
    gpu = forward is not None and forward.model.device.type == 'cuda'
    if gpu:
        torch.cuda.synchronize()
        torch.cuda.reset_peak_memory_stats()
    pipe = Pipeline(forward, cohorts) if pipeline else None
    quiet = _NO_TRACE
    if forward is not None:
        for worker in (pipe.workers if pipe else [forward]):
            worker.profile = timeline is not None

    def answer(job, sim, receipt=None):
        nonlocal outgoing, send_s
        if receipt is not None:
            order, menus, output = receipt
            with torch.profiler.record_function('queue.wait') if timeline is not None else quiet:
                scores = pipe.finish(output)
                outgoing += scores.nbytes
                frames.append((order, menus, scores))
        before = perf_counter()
        with torch.profiler.record_function('queue.send') if timeline is not None else quiet:
            answers = [job.deals[j].choices[len(sim.trace[j])] for j, _ in sim.pending]
            sim.send(0, answers)
        send_s += perf_counter() - before

    host_start = process_time()
    start = perf_counter()
    for i in range(0, len(queues), cohorts):
        with ExitStack() as stack:
            jobs = [(q, stack.enter_context(actor(exe, q, threads//cohorts))) for q in queues[i:i+cohorts]]
            lanes = {job.begin: lane for lane, (job, _) in enumerate(jobs)}
            stagers = {}
            if forward is not None and hasattr(forward, 'run_frame'):
                if pipe is not None:
                    raise ValueError('Frame staging requires synchronous readback')
                for job, sim in jobs:
                    sim.keep_frame = True
                    stagers[job.begin] = forward.stager(job.begin, len(job.deals))
            active, pending = list(jobs), None
            while active:
                for job, sim in active:
                    if pending is not None and pending[1] is sim:
                        answer(*pending)
                        pending = None
                    before = perf_counter()
                    with torch.profiler.record_function('queue.receive') if timeline is not None else quiet:
                        reply = sim.receive(0)
                        read_s += perf_counter() - before
                        for r in reply['results']:
                            j = r['i']
                            deal = job.deals[j]
                            if r['winner'] is None or sim.trace[j] != deal.choices:
                                raise ValueError(f'Unfinished or changed game {deal.seed}')
                            _verify(deal.expected['deal'], deal.expected, r, sim.hashes[j].hexdigest())
                            if memory is not None:
                                first = 2 * (job.begin + j)
                                memory.pop(first, None)
                                memory.pop(first + 1, None)
                    batch = reply['batch']
                    if not batch:
                        continue
                    n = len(batch)
                    # Driver validates metadata and digests with queue-local indices.
                    # The recurrent state table uses global indices across queues.
                    with torch.profiler.record_function('queue.hash') if timeline is not None else quiet:
                        for x in batch:
                            x['i'] += job.begin
                        sizes.append(n)
                        incoming += sum(len(x['row']) for x in batch)
                        menus = [m for _, m in sim.pending]
                        choices += sum(k > 1 for k in menus)
                        order = np.fromiter((int(starts[job.begin+j]) + len(sim.trace[j]) for j, _ in sim.pending),
                                            count=n, dtype=np.int64)
                        dispatch_hash.update(n.to_bytes(4, 'little'))
                        dispatch_hash.update(order)
                    if sample is not None:
                        sample.observe(batch)
                    if pipe is not None:
                        shape, receipt = pipe.submit(lanes[job.begin], batch)
                        shapes.append(shape)
                        if pending is not None:
                            answer(*pending)
                        pending = (job, sim, (order, menus, receipt))
                    elif forward is not None:
                        scores = (forward.run_frame(batch, stagers[job.begin], sim.frame)
                                  if stagers else forward.run(batch))
                        shapes.append(forward.shape)
                        outgoing += scores.nbytes
                        frames.append((order, menus, scores))
                    # Last successful sample before the process closes.
                    if sim.monitor and (len(sizes) % 128 < cohorts or sim.remaining[0] == 1):
                        try:
                            t = sim.monitor.cpu_times()
                            sim.cpu = t.user + t.system
                        except psutil.Error:
                            sim.monitor = None
                    if pipe is None:
                        answer(job, sim)
                    # Count submissions, including pipelines where a previous
                    # readback can finish inside the current frame.
                    if timeline is not None:
                        timeline.step()
                active = [(q, sim) for q, sim in active if sim.remaining[0]]
            if pending is not None:
                raise RuntimeError('Unanswered cohort')
            for job, sim in jobs:
                begins.append(job.begin)
                cpu.append(sim.cpu)
                if sim.trace != [d.choices for d in job.deals]:
                    raise ValueError('Queue transcript changed')
    if gpu:
        torch.cuda.synchronize()
        peak = torch.cuda.max_memory_allocated() // 2**20
    wall = perf_counter() - start
    driver_cpu = process_time() - host_start
    if memory or begins != [q.begin for q in queues] or sum(sizes) != sum(lengths):
        raise ValueError('Incomplete queue schedule')
    stats = statistics(sizes)
    expected = statistics([n for q in queues for n in dispatch([len(d.choices) for d in q.deals], q.width)])
    if stats != expected:
        raise ValueError('Refill pattern did not match archived lengths')
    report = dict(verified=len(lengths), wall_s=wall, driver_cpu_s=driver_cpu, read_s=read_s, send_s=send_s, payload_bytes=incoming,
                  scores_bytes=outgoing, decisions=choices, decisions_s=choices/wall, games_s=len(lengths)/wall,
                  rows_s=sum(sizes)/wall, dispatch=dispatch_hash.hexdigest(), peak_MiB=peak, **stats)
    if None not in cpu:
        report.update(sim_cpu_lower_s=sum(cpu), host_cores_lower=(sum(cpu)+driver_cpu)/wall)
    if forward is None:
        return report, None
    tensors = canonical(frames, sum(sizes))
    workers = pipe.workers if pipe is not None else [forward]
    report.update(scores=tensors[0], upload_bytes=sum(w.upload_bytes for w in workers),
                  pack_s=sum(w.pack_s for w in workers), shapes=estimate_shapes(shapes, compact=True))
    if pipe is None:
        report['forward_s'] = forward.forward_s
    else:
        report.update(submit_s=pipe.submit_s, wait_copy_s=pipe.wait_s)
    if timeline is not None:
        report['profiled'] = True
    return report, tensors


def emit(**row):
    print(json.dumps(row, allow_nan=False), flush=True)


def run(args):
    deals, ck = archive(args.lane)
    if 'rust' in args.modes:
        from frame_pack import FrameForward
        emit(stage='packer', sha256=digest(args.frame_library))
    if args.games:
        if args.games > len(deals):
            raise ValueError('Too few games')
        deals = deals[:args.games]
    if any(len(deals) % depth for depth in args.depths):
        raise ValueError('Choose depths dividing the number of games')
    if (set(args.modes) - {'forecast', 'ceiling'}
            and min(args.cohorts) > len(deals)//min(args.depths)):
        raise ValueError('No cohort fits these queues. Reduce --cohorts or --depths, or increase --games')
    emit(stage='source', profile=TEXT_PROFILE+'-pass', lane=args.lane.name, games=len(deals),
         source=digest(ck), binary=digest(args.exe), threads=args.threads, torch=str(torch.__version__),
         hardware=torch.cuda.get_device_name() if args.device == 'cuda' and 'forecast' not in args.modes else 'cpu',
         evidence=hashlib.sha256(json.dumps([[d.seed, d.expected] for d in deals], sort_keys=True).encode()).hexdigest())
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    model = graphs = lean = None
    if set(args.modes) - {'sim', 'forecast'}:
        from native_forward import Forward
        from ceiling import Frames
        spec = manual_schema(args.runtime, True, True, True, True)
        model, record = load(ck, spec, args.device)
        if record['metadata'].get('teacher_free') is not (args.lane.name == 'scratch'):
            raise ValueError('Wrong lineage')
        del record
        model.eval()
        if args.device == 'cuda':
            graphs = RolloutGraphs(model, True, compact=True)
            if 'lean' in args.modes:
                lean = RolloutGraphs(model, True, compact=True, lean=True)
    reference = None
    seen = set()
    for depth in args.depths:
        for slots in args.slots:
            width = min(depth, slots)
            if (depth, width) in seen:
                continue
            seen.add((depth, width))
            key = dict(depth=depth, slots=width, queues=len(deals)//depth)
            if 'forecast' in args.modes:
                lengths = [len(d.choices) for d in deals]
                sizes = [n for j in range(0, len(deals), depth) for n in dispatch(lengths[j:j+depth], width)]
                emit(stage='forecast', **key, **statistics(sizes))
                continue
            with TemporaryDirectory() as tmp:
                queues = plan_queues(Path(tmp), deals, depth, width)
                if 'ceiling' in args.modes:
                    sizes = [n for q in queues for n in dispatch([len(d.choices) for d in q.deals], q.width)]
                    sample = WidthSample(Frames(model, graphs, count=args.frames, seed=17), sizes)
                    execute(queues, args.exe, args.threads, sample=sample)
                    emit(stage='ceiling', **key, **sample.measure(repeat=args.ceiling_repeat))
                matched = {}
                for cohort in args.cohorts:
                    if cohort > len(queues):
                        continue
                    modes = [m for m in args.modes if m != 'ceiling']
                    for step in range(args.repeat+1):
                        for mode in (reversed(modes) if step % 2 else modes):
                            runner = lean if mode == 'lean' else graphs
                            if mode == 'lean':
                                runner.invalidate_catalog()
                            if mode == 'rust':
                                forward = FrameForward(model, runner, len(deals), args.frame_library)
                            elif mode == 'sim':
                                forward = None
                            else:
                                forward = Forward(model, runner, len(deals), optimized=mode in ('packed','lean','pipeline'))
                            captured_before = len(runner.entries) if runner else 0
                            row, scores = execute(queues, args.exe, args.threads, cohort, forward,
                                                  pipeline=mode == 'pipeline')
                            if scores is not None:
                                if reference is None:
                                    reference = scores
                                row.update(differences(reference, scores))
                                if runner:
                                    row.update(captured_before=captured_before, captured=len(runner.entries),
                                               oom=sorted(runner.oom))
                            dispatch_key = row['dispatch']
                            if matched.setdefault(('order', cohort), dispatch_key) != dispatch_key:
                                raise ValueError('Dispatch changed between repeats or packing modes')
                            if scores is not None and matched.setdefault('hash', scores[0]) != scores[0]:
                                raise ValueError('A repeat, alternate packing or cohort changed the same batch outputs')
                            emit(stage=mode, **key, cohorts=cohort, trial=step,
                                 first_trial=step == 0, warm=step > 0, cold=step == 0, **row)
                            del scores, forward
                if args.timeline is not None or getattr(args, 'nvtx', False):
                    trace(args, queues, model, lean or graphs, len(deals), matched)


def profile_windows(sizes, spread):
    """Eight submissions per range, with two unmeasured warmup frames."""
    start = 6
    if len(sizes) < start+8:
        raise ValueError('Too few frames for profile')
    if not spread:
        return (start,)
    # Inspect the first wave as it drains. Tail is the last window that
    # still contains a frame with >= 1/16th of peak occupancy, avoiding
    # thousands of lone final steps in games with a long stall.
    width = max(sizes)
    peak = sizes.index(width)
    end = next((i for i in range(peak, len(sizes)) if 16*sizes[i] < width), len(sizes))
    tail = end-8
    middle = (start + tail)//2
    if min(middle-start, tail-middle) < 11:
        raise ValueError('Too few distinct frames for three trace windows')
    return start, middle, tail


def cohort_sizes(queues, cohorts):
    """Forecast frame order when shorter queues retire from round robin."""
    from itertools import zip_longest
    sizes = []
    for i in range(0, len(queues), cohorts):
        lanes = [dispatch([len(d.choices) for d in q.deals], q.width) for q in queues[i:i+cohorts]]
        sizes.extend(n for step in zip_longest(*lanes) for n in step if n is not None)
    return sizes


class Ranges:
    """Bound completed, synchronous rollout calls for external GPU counters."""

    def __init__(self, starts, nvtx, sync):
        self.starts, self.nvtx, self.sync = starts, nvtx, sync
        self.completed = self.opened = 0
        self.active = False

    def step(self):
        self.completed += 1
        if self.active and self.completed == self.starts[self.opened - 1] + 8:
            self.close()
        if self.completed in self.starts:
            self.sync()
            self.nvtx.range_push(f'trace7-play-{self.opened}')
            self.active = True
            self.opened += 1

    def close(self):
        if self.active:
            try:
                self.sync()
            finally:
                self.active = False
                self.nvtx.range_pop()


def trace(args, queues, model, graphs, games, matched):
    from ceiling import Frames
    from native_forward import Forward
    mode = next(m for m in ('pipeline', 'lean', 'packed', 'dense') if m in args.modes)
    if mode == 'lean':
        graphs.invalidate_catalog()
    forward = Forward(model, graphs, games, optimized=mode != 'dense')
    cohorts = args.cohorts[0]
    sizes = cohort_sizes(queues, cohorts)
    starts = profile_windows(sizes, args.timeline_spread)
    def path(i, stage=''):
        suffix = (f'-{i}' if i else '') + stage
        p = args.timeline
        return p.with_name(p.stem + suffix + p.suffix)
    if args.timeline and any(path(i, suffix).exists() for i in range(len(starts)) for suffix in ('', '-staged')):
        raise FileExistsError('Trace output already exists')

    # Capture the actual rows in a separate unprofiled fixed-action pass.
    # A staged pass uses identical shapes and visible input, zero history.
    captures = {i: Frames(model, graphs, count=8) for i in starts}
    class Capture:
        def __init__(self):
            self.seen = 0

        def observe(self, batch):
            if len(batch) != sizes[self.seen]:
                raise ValueError('Unexpected profiler dispatch')
            for start, frames in captures.items():
                if start <= self.seen < start+8:
                    frames.observe(batch)
            self.seen += 1

    capture = Capture()
    archived, _ = execute(queues, args.exe, args.threads, cohorts, sample=capture)
    if capture.seen != len(sizes) or archived['dispatch'] != matched['order', cohorts]:
        raise ValueError('Staged sample used different inputs')

    if getattr(args, 'nvtx', False):
        # The blocking arm ends each step after readback and send. An
        # overlapped pipeline would have an outstanding submission here.
        ranges = Ranges(starts, torch.cuda.nvtx, torch.cuda.synchronize)
        try:
            row, _ = execute(queues, args.exe, args.threads, cohorts, forward, timeline=ranges)
            if (ranges.active or ranges.opened != len(starts) or ranges.completed != len(sizes)
                    or row['scores'] != matched['hash'] or row['dispatch'] != matched['order', cohorts]):
                raise ValueError('Incomplete or changed NVTX replay')
        finally:
            ranges.close()
        for i, (start, sample) in enumerate(captures.items()):
            sample.measure_range(f'trace7-staged-{i}')
            emit(stage='ranges', index=i, widths=sizes[start:start+8], verified=row['verified'],
                 scores=row['scores'], dispatch=row['dispatch'])
        return

    def schedule(step):
        action = torch.profiler.ProfilerAction
        for start in starts:
            if start-2 <= step < start:
                return action.WARMUP
            if start <= step < start+7:
                return action.RECORD
            if step == start+7:
                return action.RECORD_AND_SAVE
        return action.NONE

    written = []
    def save(profiler):
        target = path(len(written))
        profiler.export_chrome_trace(str(target))
        written.append(target)

    activities = [torch.profiler.ProfilerActivity.CPU]
    if args.device == 'cuda':
        activities.append(torch.profiler.ProfilerActivity.CUDA)
    with torch.profiler.profile(activities=activities, schedule=schedule, on_trace_ready=save) as profiler:
        row, _ = execute(queues, args.exe, args.threads, cohorts, forward, timeline=profiler,
                         pipeline=mode == 'pipeline')
    if row['scores'] != matched['hash'] or row['dispatch'] != matched['order', cohorts]:
        raise ValueError('Profiled scores or dispatch changed')
    if len(written) != len(starts) or not all(p.is_file() for p in written):
        raise ValueError('Incomplete integrated trace')
    for i, (start, frames) in enumerate(captures.items()):
        report = frames.measure(args.ceiling_repeat)
        if report['frames'] != 8 or report['rows'] != sum(sizes[start:start+8]):
            raise ValueError('Incomplete staged trace sample')
        report['sampled_indices'] = list(range(start, start+8))
        target = path(i, '-staged')
        frames.timeline(target)
        emit(stage='profile', timeline=str(written[i]), staged_timeline=str(target),
             widths=sizes[start:start+8], mode=mode, verified=row['verified'], staged=report)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('lane', type=Path)
    p.add_argument('--exe', type=Path, required=True)
    p.add_argument('--runtime', default='node')
    p.add_argument('--device', choices=['cpu', 'cuda'], default='cuda')
    p.add_argument('--games', type=positive)
    p.add_argument('--depths', type=positive, nargs='+', default=[432,864,1728,3456])
    p.add_argument('--slots', type=positive, nargs='+', default=[384,512,1024])
    p.add_argument('--threads', type=positive, default=6)
    p.add_argument('--cohorts', type=positive, nargs='+', default=[1])
    p.add_argument('--modes', nargs='+', choices=['forecast','sim','ceiling','dense','packed','lean','pipeline','rust'], default=['forecast'])
    p.add_argument('--frame-library', type=Path, help='trusted local frame packer build for --modes packed rust')
    p.add_argument('--repeat', type=int, default=1, help='Warm passes after the first')
    p.add_argument('--frames', type=positive, default=24)
    p.add_argument('--ceiling-repeat', type=positive, default=8)
    p.add_argument('--timeline', type=Path)
    p.add_argument('--timeline-spread', action='store_true', help='Profile initial, middle and draining frames')
    p.add_argument('--nvtx', action='store_true', help='Mark integrated and staged passes for external GPU profiling')
    opts = p.parse_args()
    if opts.nvtx and (opts.timeline or opts.device != 'cuda' or opts.modes != ['packed']
                      or len(opts.depths)*len(opts.slots)*len(opts.cohorts) != 1):
        p.error('Use --nvtx with --device cuda --modes packed and one queue configuration, without --timeline')
    if opts.timeline_spread and not (opts.timeline or opts.nvtx):
        p.error('Provide --timeline or --nvtx with --timeline-spread')
    if (opts.repeat < 0 or len(set(opts.modes)) != len(opts.modes)
            or ('forecast' in opts.modes and len(opts.modes) > 1)
            or any(c > opts.threads or opts.threads % c for c in opts.cohorts)):
        p.error('Use forecast alone, positive thread shares and nonnegative repeat count')
    if ('rust' in opts.modes) != bool(opts.frame_library) or ('rust' in opts.modes and 'packed' not in opts.modes):
        p.error('Use --modes packed rust with --frame-library')
    if 'pipeline' in opts.modes and ('packed' not in opts.modes or 'lean' in opts.modes):
        p.error('Compare the pipeline to packed inference separately from lean graphs')
    if 'lean' in opts.modes and (opts.device != 'cuda' or 'packed' not in opts.modes):
        p.error('Compare --modes packed lean on CUDA to check every output')
    if opts.timeline and (opts.timeline.exists() or not set(opts.modes) & {'dense','packed'}
                          or len(opts.depths)*len(opts.slots)*len(opts.cohorts) != 1):
        p.error('Use a new trace path with a single integrated configuration')
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    run(opts)
