"""Exercise both title schedules with the real persistent and full auditors.

Run with Python -IB from the Windows operator game directory. These small
one-deal workloads reindex the chosen pair to deal 0 in both arms. They
test the wire protocol and legality, without generating training results.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import context_referee as verifier
import context_registration as schedule
from test_cache_referee import BUN, EXE, PIN, tape
from test_verified_referee import unpack
from verified_referee import AUDIT, BASE, NATIVE, PRIVATE, digest, require


def fixtures():
    """Select the same physical slot with one real title exchange per pair."""
    with patch.dict(os.environ, PATH=str(BUN.absolute().parent)+os.pathsep+os.environ['PATH']):
        control, context = (schedule.records(json.loads(schedule.build(arm)), schedule.ROUNDS)
                            for arm in ('control', 'context'))
    for number in (0, schedule.ROUNDS-1):
        for fmt, start, stop in (('standard', 0, 161), ('open', 161, 430)):
            i = next(i for i in range(start, stop)
                     if schedule.titles(control[number][i][1]) != schedule.titles(context[number][i][1]))
            left, right = control[number][i], context[number][i]
            old, new = left[1], right[1]
            require(left[0] == right[0] and old['format'] == new['format'] == fmt
                    and old['identity'] == new['identity']
                    and len(old['cards'].keys() ^ new['cards'].keys()) == 2,
                    'Expected the same Corp registration and a changed Runner playset')
            for label in schedule.LABELS:
                yield f'{label}/{number}/0', fmt, i, (left, right)


def trajectory(path, client, pool, seed):
    bun = str(BUN.absolute())
    results, choices, hashes = tape(path, seed)
    reference = client.audit_games(path, bun, 1, results, choices, hashes)
    for bad in (False, True):
        moves = [[999999]] if bad else choices.copy()
        replacements = []

        def repair(disputed):
            replacements.append(disputed)
            moves[0] = choices[0]

        with client.StreamAudit(path, bun, 1, session=pool, report_mismatch=True) as worker:
            require(worker.command[-3] == path.parent/PRIVATE/AUDIT and worker.direct
                    and client._schedule(path, bun, 1)[3][-2] == path.parent/BASE/AUDIT,
                    'Wrong reference or persistent worker')
            worker.submit(0, moves[0])
            verified = worker.finish(results, moves, hashes, repair=repair)
        require(reference == verified and replacements == ([{0: dict(deal=0, mismatch=0)}] if bad else []),
                'Unmatched verdict or missed corruption')
    return reference[0]


def run(folder):
    checks = unittest.TestCase()
    original = unpack(Path('.neural/cloud-relay-e859').absolute(), folder)
    files = verifier.stage(folder, original)
    for key in (NATIVE, PRIVATE+AUDIT, BASE+AUDIT):
        with checks.assertRaises(ValueError):
            verifier.verify(files | {key: 'changed'})
    require(digest(EXE.read_bytes()) == PIN and subprocess.check_output([BUN, '--version']).strip() == b'1.4.4',
            'Changed test actor or runtime')
    sys.path.insert(0, str((folder/NATIVE).parent))
    import native_audit as client
    require(Path(client.__file__) == folder/NATIVE and Path(sys.modules['collect'].__file__)
            == (folder/NATIVE).with_name('collect.py'), 'Unpinned client')
    wrong = ('tempo-a-0/0/0', 'context-a-1/0/0', 'context-a-0/40/0', 'context-b-0/01/0', 'context-b-0/1/0\n')
    for label in schedule.LABELS:
        for i in range(40):
            checks.assertIs(client.projection(f'{label}/{i}/0'), True)
    for seed in wrong:
        with checks.assertRaises(ValueError):
            client.projection(seed)
    path = folder/'probe.json'
    rows = []
    with client.AuditWorkers() as pool:
        for index, (label, fmt, slot, pairs) in enumerate(fixtures()):
            for arm, pair in zip(('control', 'context'), pairs, strict=True):
                work = dict(seed=label, games=1, parallel=1, pairs=[pair], forced_passes=True,
                            live_ice=True, subroutines=True, captions=True, access_links=True,
                            current_links=True, run_history=True, mode='policy', warmup=0)
                path.write_text(json.dumps(work), encoding='utf8')
                result = trajectory(path, client, pool, 1047+index)
                print(label, fmt, slot, arm, result, flush=True)
                rows.append(result)
            require(rows[-1]['digest'] != rows[-2]['digest'], 'Stale registration in paired game')
    require(len(rows) == 16, 'Missing boundary cases')
    for seed in wrong:
        path.write_text(json.dumps(work | dict(seed=seed)), encoding='utf8')
        request = json.dumps(dict(open=1, workload=str(path)))+'\n'
        trial = subprocess.run([BUN, folder/PRIVATE/AUDIT, '--persistent'], input=request.encode(),
                               capture_output=True, timeout=20)
        require(trial.returncode and not trial.stdout and b'Invalid verifier workload' in trial.stderr,
                'Unexpected seed admission in the independent auditor')
    print('Verified', len(rows), 'games,', sum(r['steps'] for r in rows), 'steps,',
          sum(r['passes'] for r in rows), 'forced passes and', len(rows), 'corrections')


if __name__ == '__main__':
    with TemporaryDirectory(dir=Path('.neural').absolute()) as tmp:
        run(Path(tmp)/'overlay')
