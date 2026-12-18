"""Offline evidence checks with tiny opaque checkpoint bodies."""
from contextlib import chdir
import gzip
from hashlib import sha256
import json
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import endpoint_rescue as rescue


def digest(body):
    return sha256(body).hexdigest()


def write(path, value):
    p = Path(path)
    p.parent.mkdir(exist_ok=True, parents=True)
    raw = value if isinstance(value, bytes) else json.dumps(value).encode()
    p.write_bytes(raw)
    return digest(raw)


def trial(job):
    root = Path('.neural') / job
    cache = Path(str(root) + '-controls')
    args = ['scope/bench/neural/native_trial.py', root.as_posix(), '--iterations', '16']
    spec = dict(name=job, args=args, outputs=[root.as_posix(), cache.as_posix()])
    pin = write('jobs.json', dict(jobs=[spec]))
    write(f'reports/{job}.exit', b'0\n')
    write(f'reports/{job}.log', b'run complete')
    for i in range(4):
        write(cache / 'dev' / (f'{i:064x}.json'), {})
    rate = job == 'rate-c'
    arms = ('control', 'higher') if rate else ('access', 'current')
    initial = {k: write(root / (k + '.pt'), k.encode()) for k in (('scratch',) if rate else arms)}
    checkpoints = {'full': digest(b'anchor')}
    for k, h in initial.items():
        checkpoints['direct' if rate else k + '-before'] = h
    worker = digest(b'worker')
    write(root / 'queue.json', dict(parent=checkpoints['full'], worker=worker, args=args[1:]))
    schedule = write(root / 'workload.json', {'rounds': list(range(16))})
    exp = write(root / 'experiment.json', dict(transferred=initial, workload=schedule,
                                              frozen=dict(scratch=checkpoints['full'])))
    for a in arms:
        write(root / (a + '.log'), b'updates')
        config = write(root / a / 'args.json', {})
        identity = dict(initial=initial['scratch' if rate else a], worker=worker,
                        experiment=exp, workload=schedule, args=['workload', (root / a).as_posix()])
        for i in range(16):
            stem = f'{i:04d}'
            bodies = {'.json': {}, '.choices.json': [[1]], '.audit.json': {}, '.pt': (a + stem).encode()}
            if i == 8:
                bodies.update({'.disputed.json': [], '.retry.json': []})
            files = {'args.json': config}
            for suffix, value in bodies.items():
                key = stem + suffix if suffix == '.retry.json' else suffix
                files[key] = write(root / a / (stem + suffix), value)
            write(root / a / (stem + '.ready.json'), dict(identity=identity, files=files))
        checkpoints[a if rate else a + '-after'] = files['.pt']
    for label, h in checkpoints.items():
        folder = root / (label + '-after' if label in arms else label)
        write(folder / 'plan.json', dict(checkpoint=h))
        write(folder / 'report.json', dict(settings=dict(checkpoint=h)))
        for rival in ('hard', 'past', 'medium', 'guarded'):
            write(folder / (rival + '.jsonl'), b'{}\n')
            write(folder / (rival + '.log'), b'timing')
    write(root / 'study.json', dict(checkpoints=checkpoints, lane='scratch', workload=schedule,
                                    performance={a: {} for a in arms}))
    return pin


class RescueTests(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.enterContext(patch.dict(rescue._PLANS, {}))

    def test_deterministic_and_incomplete_by_design(self):
        for job in ('rate-c', 'links-a', 'links-b'):
            with self.subTest(job=job):
                rescue._PLANS[job] = trial(job)
                info = rescue.pack(job)
                self.assertTrue(info['partial'])
                self.assertNotIn('complete', info)
                target = Path(info['name'])
                self.assertEqual(info, rescue.verify(target, job, info['sha256']))
                self.assertEqual(len(info['checkpoints']), 3 if job == 'rate-c' else 4)
                with tarfile.open(target) as tar:
                    names = tar.getnames()
                    self.assertEqual(sum(name.endswith('.ready.json') for name in names), 32)
                    self.assertEqual(sum(name.endswith('/0015.pt') for name in names), 2)
                    self.assertFalse(any(name.endswith('/0014.pt') for name in names))
                    self.assertEqual(sum(name.endswith('/0008.retry.json') for name in names), 2)
                    self.assertEqual(sum(name.endswith('.jsonl') for name in names), 16 if job == 'rate-c' else 20)
                    self.assertEqual(sum(name.endswith('.pt') for name in names), len(info['checkpoints']))
                target.rename('first-' + job)
                Path(f'reports/{job}.log').touch()
                self.assertEqual(rescue.pack(job), info)
                write(f'reports/{job}.log', b'changed after rescue')
                with self.assertRaisesRegex(ValueError, 'SHA-256'):
                    rescue.pack(job)
                self.assertEqual(digest(target.read_bytes()), info['sha256'])
                self.assertFalse(Path('snapshot.tar.gz').exists())

    def test_exit_scope_and_evidence_required(self):
        job = 'links-b'
        rescue._PLANS[job] = trial(job)
        root = Path('.neural/links-b')
        for p in (Path('reports/links-b.exit'), Path('jobs.json'), root / 'current.pt',
                  root / 'access/0015.pt', root / 'access/0008.retry.json', root / 'access/0001.audit.json',
                  root / 'current/0003.choices.json', root / 'current/0004.ready.json',
                  root / 'access-after/guarded.jsonl'):
            with self.subTest(path=p):
                old = p.read_bytes()
                if p.name.endswith(('.ready.json', '.jsonl')):
                    p.unlink()
                else:
                    p.write_bytes(b'1')
                with self.assertRaises(ValueError):
                    rescue.pack(job)
                p.write_bytes(old)
        write(root / 'other.json', {'foreign': True})
        with self.assertRaises(ValueError):
            rescue.pack(job)
        self.assertFalse(list(Path().glob('snapshot*')))

    def test_operator_rechecks_endpoint_even_when_given_new_archive_digest(self):
        rescue._PLANS['rate-c'] = trial('rate-c')
        info = rescue.pack('rate-c')
        path = Path(info['name'])
        with self.assertRaisesRegex(ValueError, 'SHA-256'):
            rescue.verify(path, 'rate-c', '0' * 64)
        with self.assertRaises(ValueError):
            rescue.verify(path, 'links-a', info['sha256'])
        # Match the forged manifest's file hashes too. The study and ready
        # receipts are independent of the transport checksums.
        raw = gzip.decompress(path.read_bytes())
        for previous in (b'higher0015', b'scratch'):
            new = b'X' * len(previous)
            forged = raw.replace(previous + b'\0', new + b'\0', 1)
            self.assertNotEqual(forged, raw)
            forged = forged.replace(digest(previous).encode(), digest(new).encode(), 2)
            sha = write('tampered.gz', gzip.compress(forged))
            with self.assertRaises(ValueError):
                rescue.verify('tampered.gz', 'rate-c', sha)

    def test_study_identity_cannot_be_swapped_between_arms(self):
        rescue._PLANS['rate-c'] = trial('rate-c')
        path = Path('.neural/rate-c/study.json')
        study = json.loads(path.read_bytes())
        points = study['checkpoints']
        points['control'], points['higher'] = points['higher'], points['control']
        write(path, study)
        with self.assertRaisesRegex(ValueError, 'study checkpoints'):
            rescue.pack('rate-c')


if __name__ == '__main__':
    unittest.main()
