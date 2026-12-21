"""E1027. Keep E991 training parents distinct from the E1010 lease handoff."""
from contextlib import chdir
from copy import deepcopy
from dataclasses import replace
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import anchor_plan
import async_cloud as uploads
import cache_gate
import cache_plan as plan
import cache_results as reader
import cache_window
import circuit_panels as panels
import cloud_queue as cloud
import credit_live_plan
import curve_results
import dual_queue
import gate_activity
import input_delta
import paired_transcripts
import peer_follow
import relay_reference
import stream_follow
from test_credit_route import package


LIBRARY = '.neural/libcredit_cache.so'


class CacheRoute(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        Path('bun').write_bytes(b'\x7fELFruntime')
        self.root = plan.TARGET.absolute()
        self.tar = package(self.root, plan.jobs(), library=LIBRARY)
        key = dual_queue.plan(self.root)[1]
        self.enterContext(patch.multiple(plan, LAUNCH=key, PLAN=plan.fingerprint(plan.read_plan(self.root))))

    def test_cache_library_scoped_to_new_pair_and_reconstructed_exactly(self):
        self.assertEqual(cache_gate.CACHE_LIBRARY.as_posix(), LIBRARY)
        base = package(credit_live_plan.TARGET, credit_live_plan.jobs(), payload=b'\x7fELFcontrol')
        delta, rebuilt = Path('members.delta'), Path('restored.tar.gz')
        expected = input_delta.prepare(self.tar, [base], delta)
        self.assertEqual(expected['reused'], 2)
        self.assertEqual(input_delta.apply(delta, [base], rebuilt), expected)
        self.assertEqual(rebuilt.read_bytes(), self.tar.read_bytes())
        for i, jobs in enumerate((anchor_plan.jobs(), credit_live_plan.jobs(), plan.jobs()[::-1])):
            with self.assertRaisesRegex(ValueError, 'Disallowed file'):
                package(Path('other'+str(i)), jobs, library=LIBRARY)
        with self.assertRaisesRegex(ValueError, 'Linux executable'):
            package(Path('text'), plan.jobs(), library=LIBRARY, payload=b'wrong')
        for i, name in enumerate(('.neural/libcredit_caches.so', '.neural/study/libcredit_cache.so')):
            with self.assertRaisesRegex(ValueError, 'Disallowed file'):
                package(Path('bad'+str(i)), plan.jobs(), library=name)
            with self.assertRaisesRegex(ValueError, 'Unexpected or unordered'):
                input_delta._member(name, 8, 'bun')

    def test_only_our_workers_and_paired_actor(self):
        jobs, files = stream_follow.pinned(self.root, plan.LAUNCH)
        self.assertEqual(jobs, plan.jobs())
        self.assertEqual(tuple(p.name for p in files[2:]), plan.WORKERS)
        self.assertIs(paired_transcripts.study(self.root.name), reader)
        self.assertEqual(curve_results.study_for(self.root).launch, plan.LAUNCH)
        self.assertEqual(gate_activity.course(self.root.name), (reader, 'cache', ('control', 'cache')))
        self.assertEqual(peer_follow.predecessor('cache'),
                         (anchor_plan.TARGET, anchor_plan.LAUNCH, 'anchor.verified.json'))
        self.assertEqual(plan.parents.LAUNCH, credit_live_plan.LAUNCH)
        for job in jobs:
            self.assertIs(cloud.window_validator(job), cache_window)
            self.assertIn(cloud.digest(Path(cache_window.__file__)), cloud.window_loader(job))
        with patch.object(plan, 'PLAN', 'f'*64), self.assertRaisesRegex(RuntimeError, 'sealed cache'):
            stream_follow.pinned(self.root, plan.LAUNCH)
        a, b = jobs
        stale = deepcopy(b)
        stale['args'][-1] = credit_live_plan.EXE
        doc = json.loads((self.root/'jobs.json').read_bytes())
        for pair in ((a, anchor_plan.jobs()[1]), (b, a), (a, stale)):
            (self.root/'jobs.json').write_text(json.dumps(dict(doc, jobs=pair)))
            with self.assertRaises(ValueError):
                dual_queue.plan(self.root)

    def test_snapshot_bound_on_host_worker_and_recovery(self):
        bound = 768 << 20
        folder = self.root/('attempt-'+'2'*32)
        for i, spec in enumerate(plan.jobs()):
            name = spec['name']
            scope = dict(job=name, plan_sha256=plan.LAUNCH, version=1, run=plan.TARGET.name)
            job = uploads.Job(plan.LAUNCH, i, i, spec, folder, SimpleNamespace(scope=scope))
            self.assertEqual(uploads.freeze_bound(job), bound)
            item = uploads.Item(job.key, name, 1, i, uploads.filename(name, 1), bound, 'f'*64, True,
                                dict(attempt=folder.name, count=480, md5='a'*32))
            job.check(item)
            with self.assertRaises(ValueError):
                job.check(replace(item, size=bound+1))
            with patch.object(plan, 'PLAN', None), self.assertRaises(ValueError):
                uploads.freeze_bound(job)
            for changed in (replace(job, key=anchor_plan.LAUNCH), replace(job, spec=dict(spec, args=[]))):
                with self.assertRaises(ValueError):
                    uploads.freeze_bound(changed)
            # Stop the real preflight before the first packer or lock.
            for limit in (bound, 4 << 30, 512 << 20):
                argv = ['-c', str(i), name, '1', 'fixture', 'partial', '0', 'wrong', 'wrong', str(limit)]
                error = 'Unrecognized deployment' if limit == bound else 'Invalid cache limit'
                with (patch.dict(sys.modules, fcntl=Mock()), patch.object(sys, 'argv', argv),
                      patch.object(Path, 'read_bytes', return_value=b'wrong deployment'),
                      self.assertRaisesRegex(ValueError, error)):
                    exec(uploads._FREEZE, {'Path': Path})

    def test_two_new_development_grids_and_control_caches(self):
        with patch.object(relay_reference, 'reference', return_value='frozen'):
            field = panels.study(cache=True)
            self.assertEqual(field.reference(stage=True), 'frozen')
            self.assertEqual(field.source, relay_reference.FIELD)
            self.assertEqual(field.root, Path('.neural/cache-field-e1027'))
            self.assertEqual((field.plan, field.results, field.receipt), (plan, reader, 'cache.verified.json'))
            with self.assertRaises(ValueError):
                panels.study(cache=True, credit=True)
            for name in plan.SEEDS:
                parent = field.root/name
                cmd = panels.command(parent/'lane0-0', Path('player.pt'), name, parent/'controls', field=field)
                self.assertEqual(cmd[cmd.index('--deals')+1], name+'-dev')
                self.assertEqual(cmd[cmd.index('--control-cache')+1], str((parent/'controls').resolve()))
                self.assertEqual(cmd[cmd.index('--past')+1], str((field.source/field.plan.PAST).resolve()))
                self.assertEqual(cmd[cmd.index('--games')+1], '144')


if __name__ == '__main__':
    unittest.main()
