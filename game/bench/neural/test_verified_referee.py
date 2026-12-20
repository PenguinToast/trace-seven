"""E890. Test manifest admission and, with E859_ROOT, the frozen worker itself.

python -IB bench/neural/test_verified_referee.py PATH/TO/cloud-relay-e859
Uses only the input archive, two pinned E880 tapes and a temporary overlay.
"""
from hashlib import file_digest
import json
from pathlib import Path
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import verified_referee as candidate
from verified_referee import AUDIT, BASE, GAME, NATIVE, PRIVATE, digest, read, require


class Admission(unittest.TestCase):
    def test_no_missing_extra_or_replaced_worker_files(self):
        base, private = {AUDIT: 'existing'}, {AUDIT: 'direct'}
        manifest = {BASE+AUDIT: base[AUDIT], PRIVATE+AUDIT: private[AUDIT],
                    NATIVE: candidate.SCRIPTS['native_audit.py']}
        with patch.multiple(candidate, SOURCE=candidate.identity(base), CANDIDATE=candidate.identity(private)):
            candidate.verify(manifest)
            for name in (BASE+AUDIT, PRIVATE+AUDIT, NATIVE):
                with self.assertRaises(ValueError):
                    candidate.verify(manifest | {name: 'changed'})
                with self.assertRaises(ValueError):
                    candidate.verify({k: v for k, v in manifest.items() if k != name})
            for prefix in (BASE, PRIVATE):
                with self.assertRaises(ValueError):
                    candidate.verify(manifest | {prefix+'shadow.ts': 'extra'})

    def test_reject_changed_verdict_or_recovery_implementation(self):
        with self.assertRaisesRegex(ValueError, 'Changed E859 audit scheduler'):
            candidate.route(b'def audit_games(*args): return []')


def unpack(root, folder):
    """Read only pinned TS/JSON inputs plus the original two Python audit modules."""
    manifest = json.loads(read(root/'files.json', '26fc657803dee5256c6efd2d73cc83ed1c0eae30f22715adb333088a399a5379'))
    names = {BASE+k for k in candidate.reference(manifest)} | {NATIVE, BASE+'bench/neural/collect.py'}
    with (root/'inputs.tar.gz').open('rb') as stream:
        require(file_digest(stream, 'sha256').hexdigest()
                == 'a2350c6e3316d3ffbc4b6ccea18fc078e63a6983c545fbee9b047e35ac90f7e9', 'Unexpected E859 archive')
        stream.seek(0)
        with tarfile.open(fileobj=stream, mode='r|gz') as archive:
            for item in archive:
                if item.name not in names:
                    continue
                require(item.isreg() and item.size < 32 << 20, 'Unexpected frozen source')
                raw = archive.extractfile(item).read()
                require(digest(raw) == manifest[item.name], 'Wrong E859 worker input')
                path = folder/item.name
                path.parent.mkdir(parents=True, exist_ok=True)
                with path.open('xb') as out:
                    out.write(raw)
                names.remove(item.name)
    require(not names, 'Missing verifier inputs')
    return manifest


def simulate(folder):
    """Use the actual frozen client. Admission and repair never use a test implementation."""
    from persistent_probe import BUN, PINS, tape
    sys.path.insert(0, str((folder/NATIVE).parent))
    import native_audit as audit
    require(Path(audit.__file__) == folder/NATIVE
            and Path(sys.modules['collect'].__file__) == (folder/NATIVE).with_name('collect.py'),
            'Unexpected worker module')
    require(subprocess.check_output([BUN, '--version']).strip() == b'1.4.4', 'Unexpected runtime')
    runtime = str(BUN)
    proof = {}
    with audit.AuditWorkers() as session:
        for key in PINS:
            path, schedule, request, original = tape(key)
            trial = audit.StreamAudit(path, runtime, 1, session=session, report_mismatch=True)
            require(trial.command[-3:] == [folder/PRIVATE/AUDIT, '--persistent', '--report-mismatch']
                    and audit._schedule(path, runtime, 1)[3][-2] == folder/BASE/AUDIT
                    and audit.ChunkAudit(path, runtime, 1, chunk_size=128, session=session).command[-2]
                    == folder/BASE/AUDIT, 'Misrouted worker')
            processes, gen = session.acquire(trial.command, 1)
            proc, = processes
            exchange = audit._exchange
            # The original lengths, schedule, global deal index and repairs must round trip.
            require(exchange(proc, dict(open=gen, workload=str(path))) == dict(opened=gen, schedule=schedule)
                    and exchange(proc, request) == original
                    and exchange(proc, dict(seal=gen)) == dict(sealed=gen, checked=1), 'Changed original repair')
            session.release()
            # Deal zero is independent of games and parallel. Use a one-deal batch to
            # exercise the full original finish() without re-running all 432 games.
            single = folder/(key+'.json')
            single.write_text(json.dumps(dict(json.loads(path.read_bytes()), games=1, parallel=1)), encoding='utf8')
            reference = json.loads(path.with_suffix('.audit.json').read_bytes())['checked'][0]
            clean = json.loads(path.with_suffix('.choices.json').read_bytes())[0]
            result = dict(i=0, winner=reference['winner'], steps=reference['steps'], forced_passes=reference['passes'])
            digests = [reference['digest']]
            repairs = []

            def repair(disputed):
                repairs.append(disputed)
                choices[0] = clean

            for initial in (clean, [999999]):
                choices = [initial]
                with audit.StreamAudit(single, runtime, 1, session=session, report_mismatch=True) as worker:
                    worker.submit(0, initial)
                    rows = worker.finish([result], choices, digests, repair=repair)
                    require(rows == [reference], 'Changed accepted tape')
            require(repairs == [{0: dict(deal=0, mismatch=0)}], 'Unexpected recovery')
            proof[key] = dict(repaired=request['deal'], deal_zero=reference['digest'], generation=gen+2)

    # A bad replacement digest must still fail at the original one-shot oracle.
    with unittest.TestCase().assertRaisesRegex(ValueError, 'TS disagreement on deal 0'):
        with audit.AuditWorkers() as session:
            choices = [[999999]]
            with audit.StreamAudit(single, runtime, 1, session=session, report_mismatch=True) as worker:
                worker.submit(0, choices[0])
                worker.finish([result], choices, ['0'*64], repair=repair)
    return proof


def prove(root):
    with TemporaryDirectory(dir=GAME/'.neural') as tmp:
        folder = Path(tmp).resolve(strict=True)/'overlay'
        root = root.resolve(strict=True)
        manifest = unpack(root, folder)
        updated = candidate.stage(folder, manifest)
        require({k for k, v in manifest.items() if updated[k] != v} == {NATIVE}, 'Changed non-verifier input')
        candidate.verify({k: digest(read(folder/k)) for k in updated if (folder/k).is_file()})
        proof = simulate(folder)
        return dict(source=candidate.SOURCE, private=candidate.CANDIDATE, scripts=candidate.SCRIPTS,
                    added_files=len(updated)-len(manifest), evidence=proof)


if __name__ == '__main__':
    if len(sys.argv) == 2 and not sys.argv[1].startswith('-'):
        print(json.dumps(prove(Path(sys.argv[1])), sort_keys=True))
    else:
        unittest.main()
