"""E1351. With --audit replay Outlook through the original oracle and paired worker.

Run in an isolated interpreter from the trusted game/ with Bun 1.4.4 on PATH.
The paired training stream always uses direct mode. Repairs use the frozen
reference and must reproduce all original observations and results.
"""
import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import outlook_referee as ref
import outlook_registration as field
from test_summit_referee import DRIVER
from test_verified_referee import unpack
from verified_referee import AUDIT, BASE, NATIVE, PRIVATE, digest, identity, read, require


INVALID = ('outlook-a-1/0/0', 'outlook-b-0/40/0', 'outlook-c-0/3/0', 'outlook-a-0/00/0',
           'outlook-a-0/2/1', 'outlook-b-0/0/0\n', 'sequence-b-0/3/0')


class OutlookReferee(unittest.TestCase):
    def test_wrong_worker_or_extra_source_rejected(self):
        pins = {NATIVE: ref.SCRIPTS['native_audit.py'], PRIVATE+AUDIT: 'a'*64}
        with patch.object(ref, 'reference'), patch.object(ref, 'CANDIDATE', identity({AUDIT: 'a'*64})):
            ref.verify(pins)
            for key in (*pins, PRIVATE+'extra'):
                with self.assertRaisesRegex(ValueError, 'Unexpected Outlook'):
                    ref.verify(pins | {key: 'b'*64})


def schedules(folder):
    doc = json.loads(field.table(generate=True))
    decks = doc['decks']
    for i in (0, 1, field.MID-1, field.MID, field.ROUNDS-1):
        pairs = [[decks[c], decks[r]] for c, r in doc['registrations'][i]]
        for job in field.SEEDS:
            spec = dict(seed=f'{job}-0/{i}/0', games=432, parallel=128, pairs=pairs, forced_passes=True,
                        live_ice=True, subroutines=True, captions=True, run_history=True, access_links=True,
                        current_links=True)
            path = folder/f'{job}-{i}.json'
            path.write_bytes(json.dumps(spec, separators=(',', ':')).encode())
            yield path


def repair(folder, bun, client, first):
    """Make the real client request a corrected move on the first deal of each schedule."""
    ctor = client.StreamAudit
    with patch.object(client, 'StreamAudit', lambda *a, **kw: ctor(*a, **kw)), client.AuditWorkers() as pool:
        for path, item in first:
            # Deal 0 keeps its exact seed and pair in the one-game recovery probe.
            spec = json.loads(path.read_bytes())
            spec.update(games=1, parallel=1, pairs=spec['pairs'][:1])
            path.write_bytes(json.dumps(spec).encode())
            row = item['result']
            result = dict(i=0, winner=row['winner'], steps=row['steps'], forced_passes=row['passes'])
            require(client._schedule(path, bun, 1)[3][-2] == folder/BASE/AUDIT, 'Wrong recovery oracle')
            choices, repairs = [[999999]], []

            def correct(disputed):
                repairs.append(disputed)
                choices[0] = item['request']['choices']

            with client.StreamAudit(path, bun, 1, session=pool, report_mismatch=True) as trial:
                require(trial.direct is True and trial.command[-3] == folder/PRIVATE/AUDIT, 'Wrong direct mode')
                trial.submit(0, choices[0])
                verdict = trial.finish([result], choices, [row['digest']], repair=correct)
                require(verdict == [row] and repairs == [{0: dict(deal=0, mismatch=0)}], 'Wrong recovery')


def audit():
    require('native_audit' not in sys.modules and 'collect' not in sys.modules, 'Use an isolated interpreter')
    bun = shutil.which('bun')
    require(bun and subprocess.check_output([bun, '--version']).strip() == b'1.4.4', 'Wrong Bun version')
    with TemporaryDirectory() as tmp:
        folder = Path(tmp).resolve()/'overlay'
        old = unpack(Path('.neural/cloud-relay-e859').resolve(), folder)
        files = ref.stage(folder, old)
        require({k for k in old if files[k] != old[k]} == {NATIVE}, 'Changed original oracle')
        ref.verify({k: digest(read(folder/k, pin)) for k, pin in files.items() if (folder/k).is_file()})
        sys.path.insert(0, str((folder/NATIVE).parent))
        import native_audit as client
        require(Path(client.__file__) == folder/NATIVE, 'Wrong audit client')
        for name in field.SEEDS:
            for i in range(field.ROUNDS):
                require(client.projection(f'{name}-0/{i}/0') is True, 'Wrong paired seed or mode')
        driver = folder/BASE/'outlook_trial.ts'
        driver.write_text(DRIVER, encoding='utf8')
        paths = list(schedules(folder))
        cmd = [bun, '--no-env-file', '--no-install']
        stream = subprocess.check_output([*cmd, driver, *paths])
        records = iter(json.loads(row) for row in stream.splitlines())
        requests, expected, games, first = [], [], [], []
        for j, path in enumerate(paths, 1):
            requests.append(dict(open=j, workload=str(path)))
            expected.append(dict(opened=j, direct=True, schedule=digest(path.read_bytes())))
            for deal in (0, 161, 430, 431):
                item = next(records)
                require(item['request']['deal'] == item['result']['deal'] == deal, 'Wrong deal')
                if deal == 0:
                    first.append((path, item))
                requests.append(item['request'])
                expected.append(item['result'])
                games.append(item['result'])
            requests.extend([dict(deal=0, choices=[999999], complete=True), dict(seal=j)])
            expected.extend([dict(deal=0, mismatch=0), dict(sealed=j, direct=True, checked=5)])
        require(next(records, None) is None, 'Extra reference')
        wire = ''.join(json.dumps(row)+'\n' for row in requests).encode()
        worker = [*cmd, folder/PRIVATE/AUDIT, '--persistent', '--report-mismatch']
        received = subprocess.check_output(worker, input=wire)
        require([json.loads(raw) for raw in received.splitlines()] == expected, 'Changed direct receipts')
        repair(folder, bun, client, first)
        spec = json.loads(paths[0].read_bytes())
        for seed in INVALID:
            with unittest.TestCase().assertRaises(ValueError):
                client.projection(seed)
            paths[0].write_bytes(json.dumps(dict(spec, seed=seed)).encode())
            request = json.dumps(dict(open=1, workload=str(paths[0]))).encode()+b'\n'
            proc = subprocess.run(worker, input=request, capture_output=True, timeout=30)
            require(proc.returncode and not proc.stdout and b'Invalid verifier workload' in proc.stderr,
                    'Malformed seed admitted')
        return dict(games=len(games), steps=sum(r['steps'] for r in games), passes=sum(r['passes'] for r in games),
                    direct=len(paths), repaired=len(first), invalid=len(INVALID), receipts=digest(received))


if __name__ == '__main__':
    if sys.argv[1:] == ['--audit']:
        print(json.dumps(audit()))
    else:
        unittest.main()
