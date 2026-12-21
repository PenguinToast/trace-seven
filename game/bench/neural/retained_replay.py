"""E974. Measure an append-only Rust actor against three existing transports.

Linux, operator game/, -IB retained_replay.py E900_ATTEMPT --round 201.
Retain an exact writable copy through actor exit and compare all bytes.
Development replay only. An inherited writer can still modify old pages,
so do not assume this transport creates immutable trusted observations.
"""
import argparse
import ctypes as ct
from contextlib import ExitStack
from pathlib import Path
import json
import os
import signal
import sys
from tempfile import TemporaryDirectory
from time import perf_counter

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mapped_transport as base
from mapped_transport import digest, require

BUILD = '8cb12a6ee73604240d5712ba0f997caa8733a3527ee54739c8ef118388111b38'
BINARY = Path('.neural/map-e974/trace7-sim')
MODES = dict(a='ordinary', b='direct', c='shared', d='append')


def replay(attempt, index):
    require(0 <= index < 240 and digest(BINARY.read_bytes()) == BUILD, 'Unexpected actor or batch')
    signal.signal(signal.SIGALRM, base.timeout)
    check = base.checker()
    data = base.batches(attempt.absolute(), index)
    print(json.dumps(dict(sources=[x[0] for x in data], threads=4, build=BUILD)), flush=True)
    with TemporaryDirectory() as tmp, ExitStack() as stack:
        start = perf_counter()
        fd, pool = base.channel(stack, {}, name='trace7-e974', capacity=2 << 30)
        # All arms retain full writable inputs. Only append gives the
        # actor access to the final buffer. Pre-fault its pages once.
        pool[::4096] = bytes(len(pool)//4096)
        print(json.dumps(dict(setup=perf_counter()-start, bytes=len(pool))), flush=True)
        proofs = {}
        for delay in (0, 5):
            for i, batch in enumerate(data):
                path = Path(tmp)/'course.json'
                path.write_bytes(batch[1])
                for token in base.ORDERS[i][::(-1 if delay else 1)]:
                    # Poison the pool before every arm, outside timing,
                    # so stale frames cannot borrow a prior valid replay.
                    ct.memset(ct.addressof(ct.c_char.from_buffer(pool)), 0xa5, len(pool))
                    row = base.trial(path, batch, MODES[token], 4, delay, pool, check, binary=BINARY,
                                     pin=BUILD, channel_name='trace7-e974', retained=(fd, pool))
                    require(proofs.setdefault(i, row['proof']) == row['proof'], 'Different final storage')
                    print(json.dumps(dict(tape=i, **row), allow_nan=False), flush=True)
        require(os.fstat(fd).st_size == len(pool) and digest(BINARY.read_bytes()) == BUILD, 'Modified run')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--round', required=True, type=int)
    args = parser.parse_args()
    replay(args.attempt, args.round)
