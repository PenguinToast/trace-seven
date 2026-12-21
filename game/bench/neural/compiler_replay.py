"""E993. Benchmark three Linux builds of the very same E979 simulator.

Use -IB compiler_replay.py E900_ATTEMPT --profile HASH under Ubuntu 24.04.
No calibration updates enter the measured sample. Ordinary 64 KiB pipe,
four Rust threads and full frame retention. Includes verification of
each ordered observation and the final TS outcome against the archive.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import signal
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from gnu_actor import EXE, GNU, ORIGINAL, SOURCE, STOCK, TARGET, VERSION, check, regular, source
from profile_actor import LLVM, TAPE
import mapped_transport as base

ABI = '876a2f22e4c419faaff69acdd07c167e8adcaf50355ae69e26ba6602a4a467a3'
PGO = Path('.neural/pgo-e993')
HOLDOUT = 213


def actors(pin):
    source()
    check(len(pin) == 64 and pin not in (ABI, ORIGINAL), 'Expected distinct profiled binary')
    builds = {'stock': (STOCK, ORIGINAL), 'gnu': (GNU/EXE, ABI), 'pgo': (PGO/EXE, pin)}
    for name, (path, expected) in builds.items():
        data = regular(path)
        check(sha256(data).hexdigest() == expected, 'Changed comparison executable')
        if name == 'stock':
            continue
        stamp = json.loads(regular(path.parent/'build.json'))
        check(stamp['target'] == TARGET and stamp['source'] == SOURCE and stamp['rustc'] == VERSION
              and stamp['sha256'] == expected and stamp['bytes'] == len(data), 'Changed build provenance')
        if name == 'pgo':
            check(stamp['tools'] == LLVM and stamp['calibration'] == TAPE, 'Unexpected calibration')
    return builds


def replay(attempt, pin, delay):
    builds = actors(pin)
    signal.signal(signal.SIGALRM, base.timeout)
    verify = base.checker()
    check(HOLDOUT != 117 and 0 <= HOLDOUT < 240 and delay in (0, 5), 'Changed timing split')
    data = base.batches(attempt.absolute(), HOLDOUT)
    print(json.dumps(dict(sources=[t[0] for t in data], pins={k: v[1] for k, v in builds.items()},
                          cpus=sorted(os.sched_getaffinity(0)), delay_ms=delay, threads=4)), flush=True)
    results = []
    names = tuple(builds)
    with TemporaryDirectory() as tmp:
        path = Path(tmp)/'timed.json'
        for i, batch in enumerate(data):
            path.write_bytes(batch[1])
            # Each arm's two executions have the same average order.
            # Rotate the central pair across tapes. Time only the replay.
            order = names[i%3:]+names[:i%3]
            proof = None
            for name in order+order[::-1]:
                binary, expected = builds[name]
                row = base.trial(path, batch, 'ordinary', 4, delay, None, verify,
                                 binary=binary, pin=expected)
                signature = row['proof'], row['frames'], row['size']
                check(proof is None or proof == signature, 'Trajectory or dispatch changed')
                proof = signature
                results.append(dict(tape=i, build=name, **row))
                print(json.dumps(results[-1], allow_nan=False), flush=True)
    check(actors(pin) == builds and len(results) == 24, 'Changed builds or incomplete timings')
    for name in names:
        stats = {k: sum(row[k] for row in results if row['build'] == name)/8
                 for k in ('wall', 'rust', 'cpu', 'head', 'receive', 'retain', 'sleep')}
        print(json.dumps(dict(build=name, means=stats), allow_nan=False), flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--profile', required=True)
    cli.add_argument('--delay-ms', type=int, choices=(0, 5), default=0)
    args = cli.parse_args()
    replay(args.attempt, args.profile, args.delay_ms)
