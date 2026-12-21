"""E1113. Retire one batch of complete games while the remaining 96 play.

Windows operator game/ with CUDA hidden, Python -IB retired_stage.py E1027_ATTEMPT.
Replay the original TS-checked actions. Scores and memory are synthetic.
No PPO, live policy, simulator timing or new training games. The optional
delay is a synthetic tail-only gap after each frame, identical in both arms.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
import ctypes as ct
import gc
from hashlib import sha256
import json
import os
from pathlib import Path
from statistics import mean
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter, process_time, sleep, thread_time
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import actor_inbox
import completed_linux
import curve_replay
import peak_fusion
from stream_fixture import checked, require


def build(folder):
    """Use one E917 library for both arms, extending only its offline join ABI."""
    path = HERE.parent/'rust'/'completed_stream.rs'
    raw = path.read_bytes().replace(b'\r\n', b'\n')
    require(sha256(raw).hexdigest() == completed_linux.SOURCES[path.name], 'Changed E854 join')
    fuse = peak_fusion.fuse

    def combined(sources):
        files = fuse(sources)
        # Use the same fused peaks as the control. The joined handle is
        # only read through View, with peaks reduced separately by the caller.
        text = raw.decode()
        text = text[text.index('/// Pack one or more completed seats.'):]
        text = peak_fusion.edit(text, 'inbox_peaks(slice::from_raw_parts(rows, size))',
                                '(*handle.cast::<Tables>()).peaks')
        text = peak_fusion.edit(text, 'let mut out = Tables {', 'let mut out = Tables { peaks: [0; 2],')
        files['compact_stream.rs'] += '\n'+text
        return files

    with patch.object(peak_fusion, 'fuse', combined):
        return peak_fusion.build(folder, True)


def capture(task, arena):
    import numpy as np
    import descriptor_stage as base
    import native
    from span_window import _bind
    decoder = base.Index(base.INDEX, 432, 384)
    cursors = list(map(iter, json.loads(task[-2])))
    frames = []
    rng = np.random.default_rng(8)

    def observe(pipe, *args):
        class Capture:
            header = None

            def read(self, size):
                data = pipe.read(size)
                require(len(data) == size, 'Truncated frame')
                if self.header is None:
                    self.header = data
                    return data
                header, self.header = self.header, None
                _, _, n, done = base.HEADER.unpack(header)
                retired = np.frombuffer(data, '<u4', done*4).reshape(-1, 4)[:, 0].tolist()
                meta = decoder.rows(header, data).copy() if n else np.empty((0, 8), np.int32)
                meta[:, 2] -= 8*done
                seats = [(i, native.SEATS[s]) for i, s in meta[:, :2].tolist()]
                answers = [next(cursors[i]) for i, _ in seats]
                width = int(meta[:, 4].max(initial=0))
                output = rng.uniform(-1., 0., (n, width+193)).astype(np.float32)
                frames.append((retired, memoryview(data)[16*done:], meta, seats, answers, output, width))
                return data

        return curve_replay.check_frames(Capture(), *args)

    proof = _bind(curve_replay.replay, check_frames=observe)(task)
    require(proof['rows'] == arena['neural_steps'] and len(frames) == arena['batches']+1
            and not frames[-1][3] and all(next(c, None) is None for c in cursors), 'Wrong replay')
    results = [dict(i=r['deal'], winner=r['winner'], steps=r['steps'], forced_passes=r['passes'])
               for r in json.loads(task[-1])['checked']]
    require([r['i'] for r in results] == list(range(432)), 'Wrong terminal order')
    return frames, results


def intervals(ids):
    """Join sorted consecutive games in a shard. Never split either seat."""
    require(ids and list(ids) == sorted(set(ids)) and 0 <= ids[0] <= ids[-1] < 432, 'Invalid retirement')
    start = 0
    for i in range(1, len(ids)+1):
        if i == len(ids) or ids[i] != ids[i-1]+1:
            yield start, i
            start = i


def submission(histories, ids, storage):
    """Exclude every live history. Keep owners alive and freeze settled rows only."""
    import native
    require(all((i, s) in histories for i in ids for s in native.SEATS), 'Missing settled seat')
    seats = [histories[i, s] for i in ids for s in native.SEATS]
    require(all(t and t[-1][0][3] in (-1, 1) for t in seats)
            and all(a[-1][0][3] == -b[-1][0][3] for a, b in zip(seats[::2], seats[1::2])),
            'Incomplete rewards')
    return ids, tuple(storage.frames), seats


def pack(batch, build_shard, stack, free):
    """One queued job, retaining a Rust handle per consecutive run of deals."""
    import native
    import numpy as np
    start, cpu = perf_counter(), thread_time()
    ids, frames, seats = batch
    meta = np.concatenate([m for _, m, _ in frames])
    key = 2*meta[:, 0]+meta[:, 1]
    selected = np.flatnonzero(np.isin(meta[:, 0], ids))
    order = selected[np.argsort(key[selected], kind='stable')]
    lens = np.asarray([len(t) for t in seats], np.uintp)
    offsets = np.r_[0, lens.astype(np.int64).cumsum()[1::2]]
    require(np.array_equal(key[order], np.repeat((2*np.array(ids)[:, None]+[0, 1]).ravel(),
                                                  lens.astype(np.int64))), 'Missing seat rows')
    retained = [r for _, _, rows in frames for r in rows]
    pointers = [block.ctypes.data for block, _, _ in frames]
    counts = [len(rows) for _, _, rows in frames]
    descriptors = np.empty((len(order), 2), np.uintp)
    descriptors[:, 0] = np.repeat(np.asarray(pointers, np.uintp), counts)[order] + meta[order, 2].astype(np.uintp)*2
    descriptors[:, 1] = meta[order, 5]
    credited = (entry[0] for t in seats for entry in t)
    for j, row in zip(order.tolist(), credited, strict=True):
        require(retained[j] is row, 'Replaced trajectory row')
        row.flags.writeable = False
    require(np.all(meta[order, 5] == 52+33*meta[order, 3]+36*meta[order, 4]), 'Invalid widths')
    owners = {}
    peaks = np.zeros(2, np.uintp)
    for lo, hi in intervals(ids):
        desc = descriptors[offsets[lo]:offsets[hi]]
        local = np.zeros(2, np.uintp)
        owner = build_shard(desc, len(desc), lens[2*lo:2*hi], 2*(hi-lo), local)
        require(owner, 'Invalid shard')
        stack.callback(free, owner)
        owners[ids[lo]] = owner
        peaks = np.maximum(peaks, local)
    packed = perf_counter()
    sequences = {}
    for i, t in enumerate(seats):
        seq = native.Sequence([x[0] for x in t], int(t[-1][0][3]), [x[1:] for x in t])
        require(native.credit(seq, .8, .95) is None, 'Unexpected masks')
        sequences[2*ids[i//2]+i%2] = seq
    return dict(sequences=sequences, handles=owners, peaks=peaks, rows=len(order),
                pieces=int(meta[order, 3].sum()), moves=int(meta[order, 4].sum()),
                pack_s=packed-start, gae_s=perf_counter()-packed, cpu_s=thread_time()-cpu,
                end=perf_counter())


def trial(frames, results, builder, batch, delay, gold):
    import numpy as np
    import descriptor_stage as base
    import native
    import streaming_resident as stream
    from credit_stage import Flight
    gc.collect()
    metrics = {}
    pending, complete = {}, {}
    early = None
    cpu, start = process_time(), perf_counter()
    with ExitStack() as stack:
        storage = base.Frames()
        if batch:
            pool = ThreadPoolExecutor(max_workers=1)
            # The worker may own handles on failure. Drain before freeing any.
            handles = stack.enter_context(ExitStack())
            stack.enter_context(pool)
        else:
            flight = stack.enter_context(Flight(builder))
        for retired, data, meta, seats, moves, output, width in frames:
            for i in retired:
                for side in native.SEATS:
                    history = pending.pop((i, side))
                    history[-1][0][3] = 1 if results[i]['winner'] == side else -1
                    complete[i, side] = history
            if not seats:
                continue
            if 0 < len(seats) <= 96:
                if 'trigger' not in metrics:
                    metrics.update(trigger=len(seats), early_games=len(complete)//2)
                    if batch:
                        ids = sorted(i for i, side in complete if side == 'corp')
                        early = pool.submit(pack, submission(complete, ids, storage), builder.shard, handles, builder.free)
                if delay:
                    sleep(delay)
            rows = storage.retain(data, meta)
            base._record(pending, seats, rows, moves, output.copy(), width, False)
        require(not pending and len(complete) == 864 and 'trigger' in metrics, 'Incomplete rollout')
        histories = [complete[k] for k in sorted(complete)]
        recorded = perf_counter()
        if batch:
            late = pool.submit(pack, submission(complete, sorted(set(range(432))-set(ids)), storage),
                               builder.shard, handles, builder.free)
            # Canonical SHA starts with all terminal results, so it must wait.
            rollout = sha256(json.dumps(results, sort_keys=True).encode())
            count = 0
            for h in histories:
                for row, *_ in h:
                    rollout.update(row)
                    count += int(row[1] > 1)
            hashed = perf_counter()
            first, last = early.result(), late.result()
            groups = first['handles'] | last['handles']
            ordered = first['sequences'] | last['sequences']
            seqs = [ordered[i] for i in range(864)]
            behavior = native._hash_behavior(seqs, {})
            metrics.update(early_rows=first['rows'], early_ready_s=recorded-first['end'],
                           runs=len(groups), worker_cpu_s=first['cpu_s']+last['cpu_s'],
                           wait_s=max(0., last['end']-hashed), pack_s=first['pack_s']+last['pack_s'],
                           gae_s=first['gae_s']+last['gae_s'])
        else:
            flight.submit(storage, results, histories)
            seqs, masks, rollout, behavior, count, _ = native._prepare_credit(results, histories, 432, False, None)
            require(not masks, 'Unexpected credit')
        proof = dict(rollout=rollout.hexdigest(), behavior=behavior.hexdigest(), choices=count)
        require(all(proof[k] == v for k, v in gold.items() if k in proof), 'Changed training evidence')
        credited = perf_counter()
        if batch:
            view = stream._View()
            addresses = np.asarray([groups[i] for i in sorted(groups)], np.uintp)
            joined = builder.join(addresses, len(groups), ct.byref(view))
            require(joined, 'Invalid join')
            stack.callback(builder.free, joined)
            handles.close()
            lengths = [len(s.rows) for s in seqs]
            cache = stream._Cache(seqs, 'cpu', lengths)
            cache.ordered_peaks = np.maximum(first['peaks'], last['peaks']).tolist()
            layout = stream._Layout(cache, view, sum(lengths),
                                    first['pieces']+last['pieces'], first['moves']+last['moves'])
        else:
            layout = flight.admit(seqs, base.SPEC, verified=True)
            metrics.update(flight.timing)
    stop = perf_counter()
    metrics.update(record_s=recorded-start, credit_s=credited-recorded, stage_s=stop-credited,
                   after_s=stop-recorded, total_s=stop-start, cpu_s=process_time()-cpu)
    proof.update(peaks=layout.cache.ordered_peaks, tables=base.fingerprint(layout))
    return proof, metrics


def compare(attempt, path, pin, tapes, delay_ms, repeats):
    import numpy as np
    import torch
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    from credit_stage import Builder
    import descriptor_stage as base
    import streaming_resident as stream
    checked(actor_inbox.EXE, actor_inbox.PIN)
    checked(base.INDEX, '40e2c3c5345b3fc9335a6cdecd901dbd1bd18098f424e1c5d5d6bd184ca3f210')
    builder = Builder(path, pin)
    completed_linux.probe(path)
    lib = ct.CDLL(str(path))
    builder.shard = lib.trace7_completed_build_v1
    builder.join = lib.trace7_completed_join_v1
    array = np.ctypeslib.ndpointer(np.uintp, flags=('ALIGNED', 'C_CONTIGUOUS'))
    builder.shard.argtypes = [array, ct.c_size_t, array, ct.c_size_t, array]
    builder.join.argtypes = [array, ct.c_size_t, ct.POINTER(stream._View)]
    builder.shard.restype = builder.join.restype = ct.c_void_p
    logs = {}
    original = curve_replay._task

    def marked(exe, job, stem, files):
        logs[job+'/'+stem] = json.loads(files[stem+'.ready.json'])['log'][-4]
        return original(exe, job, stem, files)

    with patch.object(curve_replay, '_task', marked):
        for idx, (task, arena) in enumerate(actor_inbox.tasks(attempt, 120)):
            if idx not in tapes:
                continue
            frames, results = capture(task, arena)
            rec = logs[task[1]]
            gold = dict(rollout=rec['rollout_sha256'], choices=rec['decisions'])
            print(json.dumps(dict(library=pin, source=task[1], rows=arena['neural_steps'], **gold)), flush=True)
            timings = []
            order = ('stock', 'bulk')
            for k in range(2+2*repeats):
                arm = order[k%2 if k < 2 else (k%2) ^ (((k-2)//2+idx)%2)]
                proof, stats = trial(frames, results, builder, arm == 'bulk', delay_ms/1000, gold)
                if not k:
                    gold = proof
                require(gold == proof, 'Changed PPO table, peaks or digest')
                print(json.dumps(dict(tape=idx, arm=arm, warm=k < 2, delay_ms=delay_ms,
                                      **(proof if k == 0 else {}), **stats), allow_nan=False), flush=True)
                if k >= 2:
                    timings.append((arm, stats))
            fields = ('record_s', 'after_s', 'total_s', 'worker_cpu_s', 'cpu_s')
            print(json.dumps(dict(tape=idx, means={a: {k: mean(s[k] for m, s in timings if m == a)
                                                        for k in fields} for a in order})), flush=True)
            del frames, results


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--tapes', nargs='+', type=int, choices=range(4), default=[0])
    cli.add_argument('--delay-ms', type=float, default=2.)
    cli.add_argument('--repeats', type=int, choices=range(1, 9), default=2)
    args = cli.parse_args()
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and 0 <= args.delay_ms <= 10,
            'CPU only, tail delay 0-10 ms')
    from circuit_panels import place_scorer
    place_scorer(12)
    with TemporaryDirectory(prefix='e1113-') as temp:
        path = build(Path(temp).resolve()/'private')
        # The child exits before cleanup so no DLL remains mapped on Windows.
        script = """from pathlib import Path
import sys,json
sys.path.insert(0,sys.argv[1])
from circuit_panels import place_scorer
place_scorer(12)
from retired_stage import compare
compare(Path(sys.argv[2]),Path(sys.argv[3]),sys.argv[4],json.loads(sys.argv[5]),float(sys.argv[6]),int(sys.argv[7]))"""
        subprocess.run([sys.executable, '-IB', '-u', '-c', script, HERE, args.attempt.absolute(),
                        path, sha256(path.read_bytes()).hexdigest(), json.dumps(args.tapes),
                        str(args.delay_ms), str(args.repeats)], check=True)
