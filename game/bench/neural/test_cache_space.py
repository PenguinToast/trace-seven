"""E1027. The lease follows E1010 and the four optimizer states follow E991."""
from contextlib import chdir
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import anchor_plan
import anchor_results
import cache_parents
import cache_plan as plan
import cache_results
import cache_window as window
import credit_live_plan as credit
import span_retire
import stream_space as space
import terminal_pair
import test_span_window


class CacheSpace(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.enterContext(patch.multiple(plan, PLAN='1'*64, LAUNCH='2'*64))
        self.folder = plan.TARGET.absolute()/('attempt-'+'c'*32)
        self.folder.mkdir(parents=True)
        self.after = anchor_plan.TARGET.absolute()/space.ANCHOR_ATTEMPT
        self.after.mkdir(parents=True)
        self.earlier = credit.TARGET.absolute()/space.CREDIT_ATTEMPT
        self.earlier.mkdir(parents=True)
        self.lease = dict(id=space.shared_failed.INSTANCE, gpus=2)
        self.receipt = self.after/'lease.json'
        self.receipt.write_text(json.dumps(self.lease))
        self.enterContext(patch.object(space.shared_failed, 'LEASE', space.d.digest(self.receipt)))
        for attempt, prior, pin in ((self.after, anchor_plan, 'ANCHOR_SELECTION'),
                                    (self.earlier, credit, 'CREDIT_SELECTION')):
            selection = attempt/'selection.json'
            selection.write_text(json.dumps(dict(plan=prior.LAUNCH, attempt=attempt.name)))
            self.enterContext(patch.object(space, pin, space.d.digest(selection)))

    def evidence(self):
        anchors, sources, self.parents = [], [], {}
        for slot, name in enumerate(plan.SEEDS):
            job = 'credit-'+name[-1]
            archive = 'ef'[slot]*64
            pair = self.parents[name] = {}
            for i in range(2):
                pair[f'lane{i}'] = dict(job=job, archive=archive, checkpoint='abcd'[slot*2+i]*64,
                                        initial=str(slot*2+i)*64, initial_steps=400_000+i, adam_steps=500_000+i)
            original = pair[f'lane{slot}']
            start = dict(checkpoint=original['initial'], adam_steps=original['initial_steps'])
            anchors.append(dict(job='anchor-'+name[-1], detail=dict(parent=start)))
            sources.append(dict(job=job, archive=archive,
                                endpoints={k: row['checkpoint'] for k, row in pair.items()},
                                training={k: dict(steps=row['adam_steps']) for k, row in pair.items()}))
        self.proof = self.after/'anchor.verified.json'
        self.trial = dict(games=69120, devices=anchors)
        self.proof.write_text(json.dumps(self.trial))
        self.verify = self.enterContext(patch.object(anchor_results, 'report', return_value=self.trial))
        result = dict(games=414720, devices=sources)
        self.report = self.earlier/'credit.verified.json'
        self.report.write_text(json.dumps(result))
        self.enterContext(patch.object(cache_parents, 'REPORT', space.d.digest(self.report)))
        self.manifest = self.folder.parent/'origins.json'
        self.manifest.write_bytes(cache_parents.canonical(dict(report=cache_parents.digest(
            cache_parents.canonical(result)), parents=self.parents)))
        self.sealed = dict(origins=space.d.digest(self.manifest))
        self.enterContext(patch.object(plan, '_sealed', return_value=(
            self.sealed, SimpleNamespace(parents=self.parents), {})))

    def prepare(self):
        space.prepare(None, self.folder, plan.LAUNCH, self.after, self.receipt, self.lease,
                      ['left', 'right'], None, lambda: None, None)

    def test_admission_checks_both_experiments_without_retiring_either(self):
        self.evidence()
        with patch.object(space.d, 'credentials', side_effect=AssertionError('unexpected retirement')):
            self.prepare()
            (self.folder/'deployed.json').touch()
            self.prepare()
        self.assertEqual(self.verify.call_count, 2)
        self.assertEqual(list(self.folder.iterdir()), [self.folder/'deployed.json'])
        for pair in self.parents.values():
            for row in pair.values():
                for key, value in [('checkpoint', row['initial']), ('adam_steps', row['initial_steps']),
                                   ('archive', '0'*64)]:
                    with patch.dict(row, {key: value}), self.assertRaisesRegex(RuntimeError, 'E991 optimizer'):
                        self.prepare()
        self.trial['devices'][1]['detail']['parent']['adam_steps'] += 1
        self.proof.write_text(json.dumps(self.trial))
        with self.assertRaisesRegex(RuntimeError, 'E900 baseline'):
            self.prepare()

    def test_receipt_or_selection_drift_stops_handoff(self):
        self.evidence()
        for path, message in [(self.proof, 'Changed streaming predecessor'), (self.report, 'E991 terminal'),
                              (self.manifest, 'E991 training proof'), (self.after/'selection.json', 'Wrong stream'),
                              (self.earlier/'selection.json', 'E991 training attempt')]:
            original = path.read_bytes()
            path.write_bytes(b'{}')
            with self.assertRaisesRegex(RuntimeError, message):
                self.prepare()
            path.write_bytes(original)
        self.proof.unlink()
        with self.assertRaises(FileNotFoundError):
            self.prepare()

    def test_only_a_sealed_successor_can_queue_and_both_reserves_are_required(self):
        self.evidence()

        def scope(after):
            return space.scope(self.folder, plan.LAUNCH, after, self.receipt, self.lease['id'],
                               verify_archive=False)
        self.assertEqual(scope(self.after), (anchor_plan, 'anchor.verified.json'))
        with patch.object(plan, 'PLAN', None), self.assertRaisesRegex(RuntimeError, 'sealed E1027'):
            scope(self.after)
        with self.assertRaisesRegex(RuntimeError, 'Wrong stream'):
            scope(self.earlier)
        minimum = space.LIVE_BYTES+space.upload_limit(self.folder.parent.name)
        self.assertEqual(minimum, 9_000_000_000)
        schedule = SimpleNamespace(queue=Mock(pending_bytes=0))
        with patch.object(space.d, 'execute', return_value=str(minimum-1)), self.assertRaisesRegex(
                RuntimeError, 'Insufficient space'):
            space.follow.wait_for_space(None, lambda: None, schedule, minimum=minimum)
        with patch.object(space.d, 'execute', return_value=str(minimum)):
            space.follow.wait_for_space(None, lambda: None, schedule, minimum=minimum)


class CacheRecovery(unittest.TestCase):
    def test_refuse_wrong_prefix_before_writing_or_unlinking_weights(self):
        case = test_span_window.SpanWindow()
        self.addCleanup(case.doCleanups)
        case.setUp()
        for name in window.NAMES:
            case.worker(name, 'e1007')
            for i in range(7):
                case.commit(i)
            prefix = window._committed(case.root, 7, rounds=240, mid=120)
            stale = dict(prefix, version=2, job_sha256='0'*64, terminal=False)
            with self.assertRaisesRegex(ValueError, 'Unverified span prefix'):
                span_retire.retire(case.job, 7, False, sha256(window.encode(stale)).hexdigest())
            self.assertTrue((case.root.parent/('.'+name+'.lock')).is_file())
            self.assertFalse((case.root/'retired.span').exists())
            self.assertEqual(len(list(case.root.rglob('*.pt'))), 8)
            if sys.platform.startswith('linux'):
                proof = dict(stale, job_sha256=case.sha)
                pin = sha256(window.encode(proof)).hexdigest()
                self.assertEqual(span_retire.retire(case.job, 7, False, pin)['files'], 5)
                self.assertEqual(span_retire.retire(case.job, 7, False, pin)['files'], 0)
                self.assertEqual({p.relative_to(case.root).as_posix() for p in case.root.rglob('*.pt')},
                                 window.retention(7))
            self.assertEqual(window.retention(479), {'scratch.pt', 'lane0/0119.pt', 'lane1/0119.pt',
                                                     'lane0/0239.pt', 'lane1/0238.pt'})

    def test_parallel_verifier_binds_the_local_cache_reader(self):
        attempt = Path('.neural')/space.CACHE/'attempt'
        self.assertIs(terminal_pair._reader(attempt), cache_results)
        with patch.object(cache_results, '__file__', __file__), self.assertRaisesRegex(
                ValueError, 'Unexpected terminal reader'):
            terminal_pair._reader(attempt)


if __name__ == '__main__':
    unittest.main()
