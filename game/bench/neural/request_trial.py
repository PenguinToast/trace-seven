"""E870. Time compact request preparation on E852's fixed CPU replay.

Run from game/ with the training Python:
    python -IB bench/neural/request_trial.py

Use the local stock Windows simulator and frame_offsets.dll. Pin this
benchmark and its one-thread child to one logical CPU. CUDA stays hidden.
Both paths use ordinary CPU host memory. Time requests only, after
retirements and before consuming the batch. No play, training or network.
"""
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
from statistics import median
from struct import iter_unpack
import subprocess
import sys
from time import perf_counter
from types import SimpleNamespace


HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import board_transport as transport
from board_transport import digest, require


EXE = transport.ROOT/'stock.exe'
BIN = 'ddc893cc2adf3700295f0dbeea8b53409e9dcd346643d458e5b724760ea9b9ba'
LIBRARY = Path('.neural/frame_offsets.dll')
# E851 training sources. Primary also checks the decoder library.
PINS = {
    'stock_upload.py': '5887ca49636248380bd7dd3412f46ebf75dd5044b19c01439ebb4a7cdb8a681b',
    'compact_packet.py': 'f63711fc757b46a261f7acc5a73f75f57ffb038a53e723c6f753ce5511f17594',
}
# Stock packet stream and the ordered list of all 432 final per-game hashes.
REFERENCE = {
    'a': ('d9d6dc01b98e94f76294163fdb05491b50c1456d99769a35347881c9ef9a4a57',
          'b5ddf69b9193a144b89055abeae7db47f54f8b1bc71df4b126d83e0726de1958'),
    'b': ('f03d961235af365a771d13e8c6570ff283bb2362be6682b39cd1929ebf316639',
          '3b6ea84dadcc7db1c8476665247d61f0e6f2bb92a92bdab6c064c75310f91c80'),
}


def limit():
    import ctypes as ct
    require(os.name == 'nt', 'Expected the Windows CPU replay environment')
    k = ct.windll.kernel32
    process = ct.c_void_p(k.GetCurrentProcess())
    allowed, system = ct.c_size_t(), ct.c_size_t()
    require(k.GetProcessAffinityMask(process, ct.byref(allowed), ct.byref(system)), 'Unknown CPU set')
    mask = allowed.value & (1 << 6) or (allowed.value & -allowed.value)
    require(mask and k.SetProcessAffinityMask(process, ct.c_size_t(mask)), 'Could not limit benchmark')
    os.environ.update(OMP_NUM_THREADS='1', MKL_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1',
                      CUDA_VISIBLE_DEVICES='-1', TRACE7_POLICY_THREADS='1')
    return mask.bit_length()-1


def capture(arm):
    work, source, frames, pin = transport.reference(transport.ROOT, arm)
    require(digest(EXE.read_bytes()) == BIN, 'Changed replay simulator')
    env = dict(os.environ)
    for key in ('TRACE7_WIRE_LISTS', 'TRACE7_FRAME_FD', 'TRACE7_REPLAY_REJECTIONS', 'TRACE7_BOARD_REUSE'):
        env.pop(key, None)
    tape = []
    with subprocess.Popen([EXE, 'shadow-policy', work], env=env,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
        try:
            for length, n, _, head, body, reply in frames:
                header = child.stdout.read(16)
                require(digest(header) == head, 'Changed replay header')
                raw = child.stdout.read(length)
                require(digest(raw) == body, 'Changed replay body')
                tape.append((header, raw, [x for x, in iter_unpack('<I', reply)]))
                if n:
                    require(child.stdin.write(reply) == len(reply), 'Short reply')
                    child.stdin.flush()
            child.stdin.close()
            require(child.wait(20) == 0 and not child.stdout.read(1), 'Unexpected simulator exit')
        except BaseException:
            child.kill()
            raise
    return tape, json.loads(work.read_bytes()), pin, source['arena']


def trial(arm, inputs, cls, *, check):
    import native
    from compact_packet import Hook
    tape, spec, pin, arena = inputs
    jobs = [dict(index=i, corp='net', runner='net') for i in range(432)]
    stream = iter(item for head, body, _ in tape for item in (head, body))
    proc = SimpleNamespace(stdin=BytesIO(), stdout=SimpleNamespace(read=lambda size: next(stream)))
    actor = cls(LIBRARY)
    driver = actor.driver(native.Driver)(proc, jobs, 384, True, shadow=True, defer_hashes=True,
                                         **native.manual_features(spec))
    # Both constructors normally allocate pinned tensors. Explicit CPU hooks
    # remove the one-time pilot check and pinning from both timed paths.
    actor.hook = Hook(actor.index, driver, pinned=False)
    invoke = actor.requests
    elapsed = [0., 0., 0.]
    calls = [0, 0, 0]

    def measured(driver, header, body, n):
        start = perf_counter()
        batch = invoke(driver, header, body, n)
        seconds = perf_counter()-start
        band = 0 if n <= 32 else 1 if n <= 192 else 2
        elapsed[band] += seconds
        calls[band] += 1
        return batch

    actor.requests = measured
    packets = sha256()
    coverage = []
    results = []
    for _, body, answers in tape:
        reply = driver.receive(0)
        results.extend(reply['results'])
        batch = reply['batch']
        require(len(batch) == len(answers), 'Changed active size')
        if batch:
            shape = actor.consume(batch)
            if check:
                require(actor.hook.stats[:3] == shape, 'Changed shape')
                coverage.append(actor.hook.stats)
                packets.update(actor.hook.raw[:actor.hook.packet.numel()])
                for item, (deal, row), (i, moves) in zip(batch, driver._unhashed, driver.pending, strict=True):
                    require(item['i'] == deal == i and item['row'] is row and row.obj is body
                            and item['pilot'] == 'net' and item['side'] == native.SEATS[row[8]]
                            and moves == int.from_bytes(row[2:4], 'little'), 'Changed request or deferred view')
            driver.drain_hashes()
            driver.send(0, answers)
        del batch, reply
    # The actor's wrapper and the driver's class both reference the actor.
    # Release all tape references before building the other 1.3 GB fixture.
    del actor.requests
    actor.hook = None
    require(next(stream, None) is None and not driver.remaining[0] and not driver.active
            and driver.started == len(results) == 432
            and actor.rows == arena['neural_steps'] and actor.frames == arena['batches'] == sum(calls),
            'Incomplete fixed replay')
    if check:
        hashes = digest(b''.join(h.digest() for h in driver.hashes))
        require((packets.hexdigest(), hashes) == REFERENCE[arm], 'Different packet or game histories')
        return coverage, results, driver.trace
    return dict(arm=arm, tape=pin, mode=cls.__name__, seconds=sum(elapsed), bands=elapsed, calls=calls)


def main():
    cpu = limit()
    import torch
    torch.set_num_threads(1)
    require(not torch.cuda.is_available(), 'Hide CUDA before starting the benchmark')
    for name, expected in PINS.items():
        require(digest((HERE/name).read_bytes().replace(b'\r\n', b'\n')) == expected, 'Changed E851 input')
    from request_stage import OnePass, Primary
    methods = (Primary, OnePass)
    for arm, order in (('a', '01101001'), ('b', '10010110')):
        inputs = capture(arm)
        # One warmup and parity check per mode before measuring either.
        require(trial(arm, inputs, Primary, check=True) == trial(arm, inputs, OnePass, check=True),
                'Changed descriptors, results or traces')
        times = []
        for index in order:
            row = trial(arm, inputs, methods[int(index)], check=False)
            print(json.dumps(row, allow_nan=False), flush=True)
            times.append(row)
        summary = {mode.__name__: median(row['seconds'] for row in times if row['mode'] == mode.__name__)
                   for mode in methods}
        print(json.dumps(dict(arm=arm, cpu=cpu, rows=inputs[-1]['neural_steps'], medians=summary)), flush=True)
        del inputs


if __name__ == '__main__':
    main()
