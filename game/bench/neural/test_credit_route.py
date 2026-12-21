"""E991 follows Tempo's lease, continuing all four original Stride streams."""
from contextlib import chdir
from copy import deepcopy
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_cloud
import cloud_queue as cloud
import credit_gate
import credit_live_plan as plan
import credit_results as reader
import credit_window
import curve_results
import dual_queue
import input_delta
import paired_transcripts
import peer_follow as peer
import stream_follow as follow
import stream_space as space
import tempo_plan
import tempo_results


LIBRARY = '.neural/libcredit_stream.so'


def package(root, jobs, *, library=LIBRARY, payload=b'\x7fELFfixture'):
    """Small real operator archive. The test never loads the fixture binaries."""
    script = jobs[0]['args'][0]
    data = {script: b'# trial'}
    if library:
        data[library] = payload
    for key, content in data.items():
        file = root/'overlay'/key
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_bytes(content)
    (root/'lanes.json').write_text(json.dumps([[job['name']] for job in jobs]))
    cloud.build(root, [dict(job, inputs=list(data)) for job in jobs], [], Path('bun'))
    return root/'inputs.tar.gz'


class CreditRoute(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        Path('bun').write_bytes(b'\x7fELFruntime')
        self.root = plan.TARGET.absolute()
        self.tar = package(self.root, plan.jobs())
        self.launch = dual_queue.plan(self.root)[1]
        self.enterContext(patch.object(plan, 'LAUNCH', self.launch))
        self.enterContext(patch.object(plan, 'PLAN', plan.fingerprint(plan.read_plan(self.root))))

    def test_library_roundtrip_requires_exact_path_elf_and_credit_pair(self):
        self.assertEqual(credit_gate.LIBRARY.as_posix(), LIBRARY)
        base = package(tempo_plan.TARGET, tempo_plan.jobs(), library=None)
        bundle, out = Path('inputs.delta'), Path('restored.tar.gz')
        stats = input_delta.prepare(self.tar, [base], bundle)
        self.assertEqual((stats['files'], stats['reused']), (3, 2))
        self.assertEqual(input_delta.apply(bundle, [base], out), stats)
        self.assertEqual(out.read_bytes(), self.tar.read_bytes())
        with self.assertRaisesRegex(ValueError, 'Linux executable'):
            package(Path('text'), plan.jobs(), payload=b'wrong library')
        with self.assertRaisesRegex(ValueError, 'Disallowed file'):
            package(Path('tempo'), tempo_plan.jobs())
        for n, path in enumerate(('.neural/study/libcredit_stream.so', '.neural/libcredit_stream2.so')):
            with self.subTest(path=path):
                with self.assertRaisesRegex(ValueError, 'Disallowed file'):
                    package(Path(f'bad-{n}'), plan.jobs(), library=path)
                with self.assertRaisesRegex(ValueError, 'Unexpected or unordered'):
                    input_delta._member(path, 8, 'bun')

    def test_signed_worker_order_simulator_and_snapshot_limits(self):
        jobs, files = follow.pinned(self.root, self.launch)
        self.assertEqual(jobs, plan.jobs())
        self.assertEqual(tuple(p.name for p in files[2:]), plan.WORKERS)
        self.assertIs(paired_transcripts.study(self.root.name), reader)
        self.assertEqual(curve_results.study_for(self.root).launch, self.launch)
        for spec in jobs:
            self.assertIs(cloud.window_validator(spec), credit_window)
            self.assertIn(cloud.digest(Path(credit_window.__file__)), cloud.window_loader(spec))
            job = SimpleNamespace(spec=spec, name=spec['name'], key=self.launch)
            self.assertEqual(async_cloud.freeze_bound(job), 768 << 20)
            for field, value in (('key', tempo_plan.LAUNCH), ('spec', jobs[1-jobs.index(spec)])):
                with patch.object(job, field, value), self.assertRaises(ValueError):
                    async_cloud.freeze_bound(job)
        with patch.object(plan, 'PLAN', None), self.assertRaises(ValueError):
            async_cloud.freeze_bound(job)
        with patch.object(plan, 'PLAN', 'f'*64), self.assertRaisesRegex(RuntimeError, 'sealed credit'):
            follow.pinned(self.root, self.launch)
        a, b = jobs
        stale = deepcopy(b)
        stale['args'][-1] = '.neural/progress-e869'
        doc = json.loads((self.root/'jobs.json').read_bytes())
        for pair in ((a, tempo_plan.jobs()[1]), (b, a), (a, stale)):
            (self.root/'jobs.json').write_text(json.dumps(dict(doc, jobs=pair)))
            with self.assertRaises(ValueError):
                dual_queue.plan(self.root)

    def handoff(self):
        self.folder = self.root/('attempt-'+'a'*32)
        self.after = tempo_plan.TARGET.absolute()/space.TEMPO_ATTEMPT
        self.after.mkdir(parents=True)
        self.receipt = self.after/'lease.json'
        self.lease = dict(id=space.shared_failed.INSTANCE, gpus=2, observed=True)
        self.receipt.write_text(json.dumps(self.lease))
        self.receipt.with_suffix('.project').touch()
        self.enterContext(patch.object(space.shared_failed, 'LEASE', cloud.digest(self.receipt)))
        selection = self.after/'selection.json'
        selection.write_text(json.dumps(dict(plan=tempo_plan.LAUNCH, lease=space.shared_failed.LEASE,
                                             project=tempo_plan.TARGET.name, attempt=self.after.name)))
        self.enterContext(patch.object(space, 'TEMPO_SELECTION', cloud.digest(selection)))
        self.proof = self.after/'tempo.verified.json'
        self.parents = {
            'credit-'+arm: {f'lane{j}': dict(job='stride-'+arm, lane=j, checkpoint='abcd'[2*i+j]*64,
                                             adam_steps=500_000+2*i+j) for j in (0, 1)}
            for i, arm in enumerate('ab')}
        # E983 used the two lower-rate parents. Its trained endpoints must never be substituted.
        devices = [dict(job='tempo-'+arm, detail=dict(parent=deepcopy(self.parents['credit-'+arm][f'lane{i}'])))
                   for i, arm in enumerate('ab')]
        self.result = dict(devices=devices, games=69_120)
        self.proof.write_text(json.dumps(self.result))
        self.enterContext(patch.object(tempo_results, 'report', return_value=self.result))
        self.sealed = self.enterContext(patch.object(plan, '_sealed', return_value=(
            None, SimpleNamespace(parents=self.parents), None)))

    def prepare(self):
        space.prepare(None, self.folder, self.launch, self.after, self.receipt, self.lease,
                      ['left', 'right'], None, lambda: None, None)

    def test_tempo_handoff_authenticates_both_original_optimizers_before_staging(self):
        self.handoff()
        self.folder.mkdir()
        self.assertEqual(peer.predecessor('credit'), (tempo_plan.TARGET, tempo_plan.LAUNCH, self.proof.name))
        self.assertTrue(peer.signed_off('credit', self.after, self.proof.name))
        self.assertEqual(space.LIVE_BYTES+space.upload_limit(space.CREDIT), 9_000_000_000)
        with patch.object(space.d, 'credentials', side_effect=AssertionError('unexpected retirement')):
            self.prepare()
            (self.folder/'deployed.json').touch()
            self.prepare()
        self.assertEqual(self.sealed.call_count, 2)
        for job, lane in (('credit-a', 'lane0'), ('credit-b', 'lane1')):
            for field, stale in (('adam_steps', 500_100), ('checkpoint', 'f'*64)):
                with self.subTest(job=job, field=field), patch.dict(self.parents[job][lane], {field: stale}):
                    with self.assertRaisesRegex(RuntimeError, 'Changed E900'):
                        self.prepare()

    def test_changed_tempo_receipt_or_attempt_blocks_new_work(self):
        self.handoff()
        self.proof.write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'Changed predecessor proof'):
            peer.signed_off('credit', self.after, self.proof.name)
        with self.assertRaisesRegex(RuntimeError, 'Changed streaming predecessor'):
            self.prepare()
        (self.after/'selection.json').write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'Wrong stream handoff'):
            self.prepare()
        self.sealed.assert_not_called()

    def test_preflight_uses_separate_package_and_reattachment_keeps_bound_reader(self):
        self.handoff()
        args = 'credit', self.folder, self.after, self.receipt, self.lease['id'], Path('unused')
        with self.assertRaisesRegex(RuntimeError, 'fresh continuation'):
            peer.launch(*args, prepare=True)
        with (patch.object(plan, 'build', return_value=dict(launch=self.launch)) as build,
              patch.object(follow, 'pinned'), patch.object(follow.d.v, 'watching', return_value=True),
              patch.object(follow.d.lease, 'available', return_value=True),
              patch.object(peer, 'room', return_value=20_000_000_000),
              patch.object(follow, 'run', side_effect=AssertionError('unexpected launch'))):
            peer.launch(*args)
        build.assert_called_once_with(check=True)
        self.assertFalse(self.folder.exists())
        self.folder.mkdir()
        with patch.object(reader, 'report', return_value=dict(games=414720)) as verify:
            publish = follow.terminal_reporter(self.folder)
        with patch.object(reader, 'report', side_effect=AssertionError('changed reader')):
            self.assertEqual(publish(), dict(games=414720))
        verify.assert_called_once_with(self.folder)
        self.assertEqual(json.loads((self.folder/'credit.verified.json').read_bytes()), dict(games=414720))


if __name__ == '__main__':
    unittest.main()
