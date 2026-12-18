"""Small terminal queue snapshots, including a repaired training round."""
import hashlib
import io
import json
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_handoff
import queue_rate
import queue_uncertainty


ROOT = '.neural/test'


def encoded(value):
    return value if isinstance(value, bytes) else json.dumps(value).encode()


def digest(value):
    return hashlib.sha256(encoded(value)).hexdigest()


def trial(rate=False):
    shim = queue_rate if rate else queue_uncertainty
    flag = '--rate' if rate else '--uncertainty-gae'
    arms = (dict(control=dict(lr=3e-6), higher=dict(lr=1e-5)) if rate
            else dict(control={}, uncertainty=dict(uncertainty_gae=True)))
    args = [ROOT, flag, 'scratch', '--iterations', '2']
    files = {'scratch.pt': b'anchor', 'workload.json': b'rounds'}
    initial, workload = digest(files['scratch.pt']), digest(files['workload.json'])
    files['queue.json'] = dict(args=args, worker=shim.WORKER, trial=shim.TRIAL,
                               parent='full', past='past', simulator='rust', torch='2')
    files['experiment.json'] = dict(frozen=dict(scratch='full', past='past', exe='rust'),
                                    transferred=dict(scratch=initial), workload=workload, rates=dict(scratch=3e-6))
    files['study.json'] = dict(initial=initial, workload=workload, lane='scratch', treatments=arms,
                               performance={arm: dict(games=864) for arm in arms}, checkpoints={})
    for arm, treatment in arms.items():
        output = ROOT + '/' + arm
        lr = treatment.get('lr', 3e-6)
        argv = [ROOT + '/workload.json', output, '--checkpoint', ROOT + '/scratch.pt',
                '--iterations', '2', '--epochs', '2', '--lr', str(lr)]
        if arm == 'uncertainty':
            argv.append('--uncertainty-gae')
        config = dict(workload=argv[0], output=output, checkpoint=argv[3], epochs=2, iterations=2, lr=lr,
                      workload_sha256=workload, checkpoint_sha256=initial, uncertainty_gae=arm == 'uncertainty')
        files[arm + '/args.json'] = config
        identity = dict(args=argv, worker=shim.WORKER, torch='2', workload=workload,
                        initial=initial, experiment=digest(files['experiment.json']))
        for i in range(2):
            base = f'{arm}/{i:04d}'
            hashes = {'args.json': digest(config)}
            for ext in ('.json', '.audit.json', '.choices.json', '.pt'):
                files[base + ext] = (base + ext).encode()
                hashes[ext] = digest(files[base + ext])
            if i == 1:
                files[base + '.combined.json'] = b'corrected'
                hashes['0001.combined.json'] = digest(b'corrected')
            files[base + '.ready.json'] = dict(
                identity=identity.copy(), files=hashes, cpu=[1, 2], cuda=[0, 255],
                log=[dict(iteration=i, games=432, teacher_free=True), dict(ppo={}), dict(ppo={}), dict(total_s=10)],
                shuffle=dict(bit_generator='PCG64', state=dict(state=1, inc=3), has_uint32=0, uinteger=20))
        files['study.json']['checkpoints'][arm] = hashes['.pt']
    return dict(args=['source/native_trial.py', *args], outputs=[ROOT]), files


class HandoffTest(unittest.TestCase):
    def check(self, job, files):
        with TemporaryDirectory() as folder:
            path = Path(folder) / 'result.tar.gz'
            with tarfile.open(path, 'w:gz') as tar:
                for name, value in files.items():
                    member = tarfile.TarInfo(ROOT + '/' + name)
                    data = encoded(value)
                    member.size = len(data)
                    tar.addfile(member, io.BytesIO(data))
            return check_handoff.validate(path, job)

    def test_arm_and_index_cannot_be_substituted_even_with_right_total(self):
        job, files = trial()
        self.assertEqual(self.check(job, files), 4)
        files['control/0002.ready.json'] = files.pop('uncertainty/0001.ready.json')
        with self.assertRaisesRegex(ValueError, 'arm/index'):
            self.check(job, files)

    def test_rejects_changed_intermediate_or_final_files_including_repair(self):
        for name in ('control/0000.pt', 'control/args.json', 'uncertainty/0001.combined.json',
                     'scratch.pt', 'workload.json', 'control/0001.audit.json'):
            with self.subTest(name=name):
                job, files = trial()
                files[name] = dict(corrupt=True)
                with self.assertRaises(ValueError):
                    self.check(job, files)

    def test_rejects_missing_or_invalid_resume_evidence_and_misindexed_log(self):
        for key, value in (('cuda', []), ('cpu', [256]), ('shuffle', {}), ('identity', {}),
                           ('log', [dict(iteration=0, games=432, teacher_free=True),
                                    dict(ppo={}), dict(ppo={}), dict(total_s=1)])):
            with self.subTest(key=key):
                job, files = trial()
                files['control/0001.ready.json'][key] = value
                with self.assertRaises(ValueError):
                    self.check(job, files)

    def test_rate_report_must_identify_verified_final_checkpoints(self):
        job, files = trial(rate=True)
        self.assertEqual(self.check(job, files), 4)
        report = files['study.json']['checkpoints']
        report['higher'] = report['control']
        with self.assertRaisesRegex(ValueError, 'higher final'):
            self.check(job, files)

    def test_submit_b_has_no_markers_but_requires_matching_abba_replicas(self):
        job = dict(args=['src/submission_bench.py', 'work', ROOT, '--lane', 'imitation',
                         '--checkpoint', 'parent'], outputs=[ROOT])
        report = dict(lane='imitation', games_per_run=432, parent='model', workload='schedule', runs=[])
        files = {'comparison.json': report}
        for i, queued in enumerate((False, True, True, False)):
            report['runs'].append(dict(queued=queued, games=432))
            files[f'{i}/args.json'] = dict(output=f'{ROOT}/{i}', iterations=1, resumable=True,
                                           checkpoint='parent', checkpoint_sha256='model', queued_ppo=queued,
                                           workload='work', workload_sha256='schedule')
            for ext in ('.json', '.audit.json', '.choices.json', '.pt'):
                files[f'{i}/0000{ext}'] = str(queued).encode() if ext == '.pt' else b'matched'
        self.assertEqual(self.check(job, files), 0)
        files['2/0000.pt'] = b'changed'
        with self.assertRaisesRegex(ValueError, 'checkpoints 1/2'):
            self.check(job, files)
