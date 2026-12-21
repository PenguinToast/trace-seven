"""E1022. Exercise the private verifier, full reference and recovery on CPU.

From the Windows operator game directory run this file with -IB.
Only uses a temporary source overlay. These random action tapes are
transport fixtures and cannot become training or evaluation games.
"""
from hashlib import sha256
import json
import os
from pathlib import Path
from random import Random
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache_referee
import cache_dual_referee
import cache_gate
import cache_registration as registration
from test_verified_referee import unpack
from verified_referee import AUDIT, BASE, NATIVE, PRIVATE, digest, require


BUN = Path('.neural/runtime/node_modules/@oven/bun-windows-x64/bin/bun.exe')
EXE = Path('bench/rust/target/release/trace7-sim.exe')
PIN = '3b109a0b476112e5e73bb9a7be0b22d40ee153f16ab65ff8f85fee77d051f383'


def tape(path, seed):
    """Record one legal Rust game with no policy code or training outputs."""
    rng, h, choices = Random(seed), sha256(), []
    env = {k:v for k,v in os.environ.items() if not k.startswith('TRACE7_')}
    with subprocess.Popen([EXE, 'shadow-policy', path], env=env, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as p:
        try:
            while True:
                magic, size, n, done = struct.unpack('<4I', p.stdout.read(16))
                require(magic == 0x37545022 and n+done == 1 and 0 < size < 2**22, 'Wrong frame')
                frame = p.stdout.read(size)
                require(len(frame) == size and len(choices) < 24000, 'Invalid game length')
                if done:
                    i, seat, steps, passes = struct.unpack('<4I', frame)
                    require(i == 0 and seat in (0, 1) and steps == len(choices)+passes, 'Incomplete game')
                    result = dict(i=0, winner=('corp','runner')[seat], steps=steps, forced_passes=passes)
                    break
                i, words, b, a, chosen, reward = struct.unpack_from('<II4h', frame)
                require(i == 0 and a > 0 and b > 0 and words == 52+33*b+36*a and size == 8+2*words
                        and chosen == -1 and reward == 0, 'Wrong manual observation')
                choices.append(rng.randrange(a))
                reply = struct.pack('<I', choices[-1])
                h.update(struct.pack('<I', size-8))
                h.update(frame[8:])
                h.update(reply)
                p.stdin.write(reply)
                p.stdin.flush()
            p.stdin.close()
            require(p.wait(timeout=10) == 0 and not p.stdout.read(1), 'Incomplete actor run')
        except BaseException:
            p.kill()
            raise
    return [result], [choices], [h.hexdigest()]


def run(folder, *, combined=False):
    trial = cache_dual_referee if combined else cache_referee
    original = unpack(Path('.neural/cloud-relay-e859').absolute(), folder)
    files = trial.stage(folder, original)
    checks = unittest.TestCase()
    for key in (NATIVE, PRIVATE+AUDIT, BASE+AUDIT):
        with checks.assertRaises(ValueError):
            trial.verify(files | {key:'changed'})
    require(digest(EXE.read_bytes()) == PIN and subprocess.check_output([BUN, '--version']).strip() == b'1.4.4',
            'Different test actor or runtime')
    sys.path.insert(0, str((folder/NATIVE).parent))
    import native_audit as client
    require(Path(client.__file__) == folder/NATIVE and Path(sys.modules['collect'].__file__)
            == (folder/NATIVE).with_name('collect.py'), 'Unpinned client')
    for seed in ('credit-a-0/0/0', 'cache-a-1/240/0', 'cache-b-0/01/0', 'cache-b-0/1/0\n'):
        with checks.assertRaises(ValueError):
            client.projection(seed)
    table = json.loads(registration.table())
    bun = str(BUN.absolute())
    with client.AuditWorkers() as pool:
        numbers = (0, 119, 120, 239, 31, 32, 16, 64) if combined else (0, 119, 120, 239)
        for i, number in enumerate(numbers):
            key = list(registration.WORKLOADS)[i % 4]
            pair = table['registrations'][number][i+2]
            work = dict(seed=f'{key}/{number}/0', games=1, parallel=1,
                        pairs=[[table['decks'][j] for j in pair]], forced_passes=True,
                        live_ice=True, subroutines=True, captions=True, access_links=True,
                        current_links=True, run_history=True, mode='policy', warmup=0)
            path = folder/f'{key}.json'
            path.write_text(json.dumps(work), encoding='utf8')
            results, choices, hashes = tape(path, 1022+i)
            reference = client.audit_games(path, bun, 1, results, choices, hashes)
            for bad in (False, True):
                moves = [[999999]] if bad else choices.copy()
                replacements = []
                def repair(disputed):
                    replacements.append(disputed)
                    moves[0] = choices[0]
                with client.StreamAudit(path, bun, 1, session=pool, report_mismatch=True) as worker:
                    require(worker.command[-3] == folder/PRIVATE/AUDIT and worker.direct
                            and client._schedule(path, bun, 1)[3][-2] == folder/BASE/AUDIT,
                            'Unexpected reference or persistent client')
                    if combined:
                        mode = cache_gate.compact(int(key.startswith('cache-b-')), number)
                        require(worker.compact is mode, 'Incorrect client projection')
                    worker.submit(0, moves[0])
                    verified = worker.finish(results, moves, hashes, repair=repair)
                require(reference == verified and replacements == ([{0:dict(deal=0, mismatch=0)}] if bad else []),
                        'Changed verdict or unverified correction')
            print(key, number, results[0], hashes[0], flush=True)


if __name__ == '__main__':
    with TemporaryDirectory(dir=Path('.neural').absolute()) as temp:
        run(Path(temp)/'overlay', combined='--combined' in sys.argv)
