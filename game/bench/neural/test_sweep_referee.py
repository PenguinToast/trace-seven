"""E1100. CPU-only end-to-end TS verifier exercise from the Windows operator game/.

Run python -IB PATH/test_sweep_referee.py with the pinned local E859
source archive, E1054 Windows simulator and Bun on PATH. Every deliberate
invalid choice must produce a dispute and require a fresh valid replay.
"""
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from span_window import _bind
import sweep_gate
import sweep_referee as trial
import sweep_registration as registration
import test_cache_referee as prior
from test_verified_referee import unpack
from verified_referee import AUDIT, BASE, NATIVE, PRIVATE, digest, require


EXE = Path('.neural/actor-e1054.exe')
PIN = '1aa65ed990c7126c707e2cdb174a8303e4ec1f2750ba43155943eb7aade80980'


def run(folder, *, group='sweep', trial=trial, registration=registration, actor=EXE, pin=PIN):
    initial = unpack(Path('.neural/cloud-relay-e859').absolute(), folder)
    files = trial.stage(folder, initial)
    checks = unittest.TestCase()
    for key in (NATIVE, PRIVATE+AUDIT, BASE+AUDIT):
        with checks.assertRaises(ValueError):
            trial.verify(files | {key: 'changed'})
    bun = str(prior.BUN.absolute())
    make_tape = _bind(prior.tape, EXE=actor)
    require(digest(actor.read_bytes()) == pin and subprocess.check_output([bun, '--version']).strip() == b'1.4.4',
            'Changed test actor or runtime')
    sys.path.insert(0, str((folder/NATIVE).parent))
    import native_audit as client
    require(Path(client.__file__) == folder/NATIVE and Path(sys.modules['collect'].__file__)
            == (folder/NATIVE).with_name('collect.py'), 'Unpinned sweep test client')
    for seed in ('cache-a-0/0/0', f'{group}-a-1/240/0', f'{group}-b-0/01/0', f'{group}-b-0/1/0\n'):
        with checks.assertRaises(ValueError):
            client.projection(seed)
    table = json.loads(registration.table())
    modes = []
    with client.AuditWorkers() as pool:
        for j, number in enumerate((0, 1, 15, 16, 31, 32, 63, 64, 119, 120, 238, 239)):
            device, slot = divmod(j % 4, 2)
            key = f'{tuple(registration.SEEDS)[device]}-{slot}'
            mode = sweep_gate.compact(device, number)
            pair = table['registrations'][number][j+2]
            work = dict(seed=f'{key}/{number}/0', games=1, parallel=1,
                        pairs=[[table['decks'][i] for i in pair]], forced_passes=True,
                        live_ice=True, subroutines=True, captions=True, access_links=True,
                        current_links=True, run_history=True, mode='policy', warmup=0)
            path = folder/f'{key}.json'
            path.write_text(json.dumps(work), encoding='utf8')
            results, moves, hashes = make_tape(path, 1100+j)
            baseline = client.audit_games(path, bun, 1, results, moves, hashes)
            for invalid in (False, True):
                replies = [[999999]] if invalid else moves.copy()
                repairs = []

                def repair(disputed):
                    repairs.append(disputed)
                    replies[0] = moves[0]

                with client.StreamAudit(path, bun, 1, session=pool, report_mismatch=True) as audit:
                    require(audit.command[-3] == folder/PRIVATE/AUDIT and audit.direct and audit.compact is mode
                            and client._schedule(path, bun, 1)[3][-2] == folder/BASE/AUDIT,
                            'Wrong sweep verifier or mode')
                    audit.submit(0, replies[0])
                    checked = audit.finish(results, replies, hashes, repair=repair)
                require(checked == baseline and repairs == ([{0: dict(deal=0, mismatch=0)}] if invalid else []),
                        'Different sweep verdict or recovery')
            modes.append(mode)
            print(key, number, mode, results[0]['steps'], flush=True)
    require(set(modes) == {False, True}, 'Only one verifier exercised')


if __name__ == '__main__':
    with TemporaryDirectory(dir=Path('.neural').absolute()) as temp:
        run(Path(temp)/'overlay')
