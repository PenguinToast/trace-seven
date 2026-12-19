"""Compare per-deal registration reuse with ordinary shadow frames on a fixed action tape.

The wire mode checks the complete uncompressed stream against a prevalidated
SHA-256 on Linux without Torch. The default mode uses the actual training
driver and checks the independently audited deal receipts.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
from statistics import median
from struct import Struct
import sys
from time import perf_counter
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from bridge_bench import HEADER, launch_shadow, trial
from lists_wire import MAGIC_OFFSET, Registrations

ROW = Struct('<II')
END = Struct('<IIII')


def restore(head, body, cache, games):
    """Recreate the ordered frame including terminal records and row headers."""
    magic, size, rows, done = HEADER.unpack(head)
    if bool(magic & MAGIC_OFFSET) != (cache is not None) or size != len(body) or END.size * done > size:
        raise ValueError('Invalid registration frame')
    if cache is not None:
        for i in range(done):
            cache.retire(END.unpack_from(body, i * END.size)[0])
    pos = done * END.size
    parts = [body[:pos]]
    for _ in range(rows):
        if pos + ROW.size > size:
            raise ValueError('Truncated row header')
        deal, count = ROW.unpack_from(body, pos)
        if deal >= games or not 52 <= count <= (1 << 28):
            raise ValueError('Invalid row descriptor')
        parts.append(body[pos:pos+ROW.size])
        pos += ROW.size
        if cache is not None:
            data, pos = cache.read(body, pos, deal, count)
        else:
            data = body[pos:pos+2*count]
            pos += 2*count
        if len(data) != 2*count:
            raise ValueError('Truncated row')
        parts.append(data)
    if pos != size:
        raise ValueError('Extra payload in frame')
    payload = b''.join(parts)
    return HEADER.pack(magic & ~MAGIC_OFFSET, len(payload), rows, done), payload


def wire_trial(path, exe, transport, reuse, expected):
    spec = json.loads(path.read_bytes())
    tape = path.with_suffix('.inputs').read_bytes()
    if spec.get('forced_passes') is not True or not tape or len(tape) % 4:
        raise ValueError('Expected forced-pass shadow replay with complete answers')
    digest = sha256()
    cache = Registrations() if reuse else None
    received = expanded = offset = batches = total_done = 0
    start = perf_counter()
    with launch_shadow(transport, path, exe) as proc:
        try:
            while True:
                head = proc.stdout.read(HEADER.size)
                if len(head) != HEADER.size:
                    raise ValueError('Truncated header')
                _, size, rows, done = HEADER.unpack(head)
                stop = offset + 4*rows
                total_done += done
                if (size > 1 << 29 or rows > spec['parallel'] or stop > len(tape)
                        or total_done > spec['games']):
                    raise ValueError('Frame exceeds tape or workload bounds')
                body = proc.stdout.read(size)
                received += HEADER.size + size
                for block in restore(head, body, cache, spec['games']):
                    digest.update(block)
                    expanded += len(block)
                if not rows:
                    break
                proc.stdin.write(tape[offset:stop])
                proc.stdin.flush()
                offset = stop
                batches += 1
            proc.stdin.close()
            if proc.stdout.read(1) or proc.wait() or offset != len(tape) or total_done != spec['games']:
                raise ValueError('Incomplete tape or extra output')
        finally:
            if proc.poll() is None:
                proc.kill()
    elapsed = perf_counter() - start
    if digest.hexdigest() != expected:
        raise ValueError('Changed ordered observation stream')
    proof = dict(batches=batches, games=total_done, rows=offset//4, bytes=expanded, sha256=expected)
    return proof, elapsed, received


def compare(path, exe, repeat, expected=None, sockets=False):
    labels = {'pipe': (None, False), 'pipe-lists': (None, True)}
    if sockets:
        labels.update({'socket': ('socket', False), 'socket-lists': ('socket', True)})
    n = len(labels)
    if repeat < n or repeat % n:
        raise ValueError('Use complete rotations of all transports')
    suffixes = ['.inputs'] if expected else ['.choices.json', '.audit.json']
    files = [exe, path, *(path.with_suffix(s) for s in suffixes)]

    def pins():
        return {str(f): sha256(f.read_bytes()).hexdigest() for f in files}

    inputs = pins()
    ref = None
    seconds = {k: [] for k in labels}
    wire = {}
    # Balanced order. Each mode visits every position once per rotation.
    order = (0, 1, 3, 2) if sockets else (0, 1)
    for i in range(repeat):
        for j in order:
            name = tuple(labels)[(i+j) % n]
            transport, reuse = labels[name]
            with patch.dict(os.environ, TRACE7_WIRE_LISTS=str(int(reuse))):
                if expected:
                    proof, elapsed, size = wire_trial(path, exe, transport, reuse, expected)
                    if wire.setdefault(str(int(reuse)), size) != size:
                        raise ValueError('Wire length changed across repetitions')
                else:
                    proof, elapsed = trial(path, exe, transport)
            if ref is None:
                ref = proof
            if proof != ref:
                raise ValueError('Changed trajectory, terminal or dispatch')
            seconds[name].append(elapsed)
    if expected and not wire['1'] < wire['0'] == ref['bytes']:
        raise ValueError('Missing registration savings')
    if pins() != inputs:
        raise ValueError('Benchmark inputs changed')
    return dict(inputs=inputs, threads=os.getenv('TRACE7_POLICY_THREADS', '1'), proof=ref,
                seconds=seconds, wire=wire, median_s={k: median(v) for k, v in seconds.items()})


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('rounds', type=Path, nargs='+')
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--repeat', type=int, default=4)
    parser.add_argument('--sockets', action='store_true')
    parser.add_argument('--wire-sha256', help='Check one canonical .inputs tape without Torch')
    args = parser.parse_args()
    if args.wire_sha256 and len(args.rounds) != 1:
        parser.error('Select a single action tape and its expected output hash')
    for workload in args.rounds:
        print(json.dumps(compare(workload, args.exe, args.repeat, args.wire_sha256, args.sockets),
                         allow_nan=False), flush=True)
