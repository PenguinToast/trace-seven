"""Local-only fixtures. Run on Linux for the directory-descriptor safety tests."""
from contextlib import redirect_stdout
from io import StringIO
import json
import os
from pathlib import Path
import shlex
import sys
import tempfile
import unittest
from types import SimpleNamespace
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import retire_inputs as r
import retire_rounds


SCRIPT = '.neural/demo-source/bench/neural/native_trial.py'
FROZEN = '.neural/long-f/scratch-245760.pt'
EXTRA = '.neural/long-d/history.jsonl'


class Package(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.data = {'bun': b'\x7fELF runtime', '.neural/progress-e367': b'\x7fELF simulator',
                     FROZEN: b'plain bytes', SCRIPT: b'# inert', EXTRA: b'leave this evidence alone'}
        for name, body in self.data.items():
            dst = self.root / 'overlay' / name
            dst.parent.mkdir(parents=True, exist_ok=True)
            dst.write_bytes(body)
        jobs = [dict(name=j, args=[SCRIPT, '.neural/' + j, '--duplex', '--scratch', FROZEN],
                     inputs=list(self.data), outputs=['.neural/' + j]) for j in ('job-a', 'job-b', 'job-c')]
        r.d.queue.build(self.root, jobs, [], self.root / 'overlay/bun')
        self.lanes = [['job-a', 'job-c'], ['job-b']]
        (self.root / 'lanes.json').write_text(json.dumps(self.lanes))
        self.key = r.d.plan(self.root)[1]


class MakerTests(Package):
    def test_staged_training_copies_are_bound_to_the_original_parents_and_arm_order(self):
        import peer_plan
        import range_plan
        import span_plan
        from warm_plan import parent_file
        peer = peer_plan.study('cd')
        for plan, jobs in [(peer, peer_plan.jobs(peer)), (span_plan, span_plan.jobs()), (range_plan, range_plan.jobs())]:
            pins = {parent_file(k): plan.PARENTS[k] for k in plan.SEEDS}
            if plan is peer:
                pins.update({f'.neural/peers-e538/peer-{i}.pt': v for i, v in enumerate(peer_plan.PEERS)})
            files = {**pins, '.neural/study/other/parent.pt': '0'*64,
                     '.neural/peers-e538/peer-4.pt': '1'*64, jobs[0]['outputs'][0]+'/scratch.pt': '2'*64}
            lanes = [[k] for k in plan.SEEDS]
            read = r._training_inputs
            self.assertEqual(read(plan.TARGET, plan.LAUNCH, jobs, lanes, files), pins)
            self.assertEqual(read(self.root, plan.LAUNCH, jobs, lanes, files), {})
            for changed in (('0'*64, jobs, lanes, files), (plan.LAUNCH, jobs[::-1], lanes, files),
                            (plan.LAUNCH, jobs, lanes[::-1], files),
                            (plan.LAUNCH, jobs, lanes, {**files, next(iter(pins)): '3'*64})):
                with self.assertRaisesRegex(ValueError, 'Changed training'):
                    read(plan.TARGET, *changed)

    def test_numbered_copies_need_matching_receipts_and_keep_midpoint_and_end(self):
        job = dict(name='job-a', outputs=['.neural/job-a'], args=[SCRIPT, '.neural/job-a'])
        spec = SimpleNamespace(arms={'lane0': {}}, rounds=4)
        files, hashes = {}, {}
        for i in range(4):
            key = f'lane0/{i:04d}'
            hashes[key+'.pt'] = str(i)*64
            files[key+'.ready.json'] = json.dumps({'files': {'.pt': hashes[key+'.pt']}})
        self.assertEqual(retire_rounds._copies(files, hashes, spec, job), {
            '.neural/job-a/lane0/0000.pt': '0'*64, '.neural/job-a/lane0/0002.pt': '2'*64})
        hashes['lane0/0003.pt'] = '4'*64
        with self.assertRaisesRegex(ValueError, 'Unverified'):
            retire_rounds._copies(files, hashes, spec, job)

    def test_changed_terminal_etag_or_incomplete_marker_stops_retirement(self):
        path = self.root/'inputs.tar.gz'
        archive = Mock()
        record = dict(complete=True, sha256='a'*64, etag='checked', size=path.stat().st_size)
        archive._records.return_value = [record]
        head = dict(ETag='checked', ContentLength=record['size'])
        archive.client.head_object.return_value = head
        retire_rounds._verified(archive, path, 'a'*64)
        head['ETag'] = 'different'
        with self.assertRaisesRegex(ValueError, 'Changed R2'):
            retire_rounds._verified(archive, path, 'a'*64)
        record['complete'] = False
        with self.assertRaisesRegex(ValueError, 'terminal'):
            retire_rounds._verified(archive, path, 'a'*64)

    def test_pins_manifest_archive_and_preview(self):
        cmd = r.make(self.root, self.key)
        self.assertEqual(shlex.split(cmd)[:2], ['python', '-IBc'])
        with self.assertRaisesRegex(ValueError, 'launch'):
            r.make(self.root, '0' * 64)
        for token in ('', 'Z' * 64, 'x; echo'):
            with self.assertRaises(ValueError):
                r.make(self.root, self.key, commit=token)
        manifest = self.root / 'files.json'
        original = manifest.read_bytes()
        manifest.write_text(json.dumps({**json.loads(original), SCRIPT: '1' * 64}))
        with self.assertRaisesRegex(ValueError, 'Changed input'):
            r.make(self.root, self.key)
        manifest.write_bytes(original)
        with (self.root / 'inputs.tar.gz').open('ab') as f:
            f.write(b'changed')
        with self.assertRaisesRegex(ValueError, 'inputs have changed'):
            r.make(self.root, self.key)

    def test_no_output_alias_or_non_native_job(self):
        jobs = self.root / 'jobs.json'
        data = json.loads(jobs.read_bytes())
        data['jobs'][0]['args'].extend(['--control-cache', '.neural/long-d'])
        jobs.write_text(json.dumps(data))
        with self.assertRaisesRegex(ValueError, 'overlaps'):
            r.make(self.root, r.d.plan(self.root)[1])
        data['jobs'][0]['args'][0] = SCRIPT.replace('native_trial', 'different')
        jobs.write_text(json.dumps(data))
        with self.assertRaisesRegex(ValueError, 'native dual'):
            r.make(self.root, r.d.plan(self.root)[1])

    def test_pinned_replays_require_original_assignment_arguments_and_outputs(self):
        import eval_plan
        import gather_plan
        import guard_plan
        import integrated_plan
        import join_retry_plan
        import lean_plan
        import mps_plan
        import streams_plan
        import readout_plan
        import union_plan
        import encoder_graph_plan
        for study in (integrated_plan, eval_plan, guard_plan, gather_plan, mps_plan, join_retry_plan, lean_plan,
                      streams_plan, readout_plan, union_plan, encoder_graph_plan):
            root = self.root/study.TARGET.name
            jobs, lanes = study.jobs()
            self.assertTrue(r._pinned_pair(root, study.LAUNCH, dict(jobs=jobs), lanes, {}))
            with self.assertRaisesRegex(ValueError, 'Changed replay'):
                r._pinned_pair(root, '0'*64, dict(jobs=jobs), lanes, {})
            changes = [dict(name='unrelated'), dict(args=jobs[1]['args']),
                       dict(args=[Path(jobs[0]['args'][0]).with_name('queue_unknown.py').as_posix(),
                                  '--slot', '0']),
                       dict(outputs=[] if jobs[0]['outputs'] else ['.neural/result'])]
            if study is eval_plan:
                changes += [dict(args=study.jobs('paired-first')[0][0]['args']),
                            dict(outputs=['.neural/eval-b'])]
            for fields in changes:
                with self.subTest(root=root.name, fields=fields), self.assertRaisesRegex(ValueError, 'Changed replay'):
                    changed = [dict(jobs[0], **fields), jobs[1]]
                    r._pinned_pair(root, study.LAUNCH, dict(jobs=changed), lanes, {})
            with self.assertRaisesRegex(ValueError, 'Changed replay'):
                r._pinned_pair(root, study.LAUNCH, dict(jobs=jobs), lanes[::-1], {})

    def test_join_retry_does_not_admit_the_failed_deployment(self):
        import join_plan
        import join_retry_plan
        jobs, lanes = join_plan.jobs()
        self.assertEqual(jobs[0]['args'], join_retry_plan.jobs()[0][0]['args'])
        self.assertFalse(r._pinned_pair(join_plan.TARGET, join_plan.LAUNCH, dict(jobs=jobs), lanes, {}))
        with self.assertRaisesRegex(ValueError, 'Changed replay'):
            r._pinned_pair(join_retry_plan.TARGET, join_retry_plan.LAUNCH, dict(jobs=jobs), lanes, {})

    def test_archived_pairs_require_full_manifest_and_original_launch(self):
        import horizon_spec
        from index_replicates import STUDIES, fingerprint
        plan, lanes, files = r.segment_plan.read_plan(self.root)
        pin = fingerprint([plan, lanes, files])
        for name in ('cloud-catalogue-e200', 'cloud-clock-e217', 'cloud-horizon-e219'):
            root = self.root/name
            with self.subTest(name=name), patch.dict(STUDIES, {name: (pin, self.key)}), \
                    patch.multiple(horizon_spec, LONG_LAUNCH=self.key, LONG_PLAN=pin):
                self.assertTrue(r._pinned_pair(root, self.key, plan, lanes, files))
                for args in [('0'*64, plan, lanes, files), (self.key, plan, lanes[::-1], files),
                             (self.key, dict(plan, jobs=[]), lanes, files),
                             (self.key, plan, lanes, dict(files, bun='0'*64))]:
                    with self.assertRaisesRegex(ValueError, 'Changed archived'):
                        r._pinned_pair(root, *args)
        self.assertFalse(r._pinned_pair(self.root/'cloud-join-e491', self.key, plan, lanes, files))

    def test_pinned_inputs_exclude_evidence_and_refuse_either_panel_output(self):
        import eval_plan
        import integrated_plan
        for study, extra in ((integrated_plan, '.neural/study/integrated-e470/scratch.pt'),
                             (eval_plan, '.neural/bounded-ab-source/bench/neural/controls.py')):
            root = self.root/study.TARGET.name
            jobs, lanes = study.jobs()
            script = jobs[0]['args'][0]
            for name in (script, extra):
                path = root/'overlay'/name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b'{}')
            r.d.queue.build(root, [dict(j, inputs=[script, extra]) for j in jobs], [], self.root/'overlay/bun')
            (root/'lanes.json').write_text(json.dumps(lanes))
            key = r.d.plan(root)[1]
            with self.assertRaisesRegex(ValueError, 'Changed replay'):
                r.make(root, key)
            with patch.object(study, 'LAUNCH', key):
                self.assertEqual(set(r._inputs(root, key)[1]), {'bun', script})
                # The packager already refuses panel results. Test the
                # independent overlap guard even if packaging changes.
                for job in jobs:
                    for output in job['outputs']:
                        def overlap(folder, plan, files):
                            files[output+'/report.json'] = '0'*64
                        with patch.object(r.segment_plan, 'members', side_effect=overlap), \
                                self.assertRaisesRegex(ValueError, 'overlaps'):
                            r.make(root, key)

    def test_retiring_benchmarks_keeps_output_and_dispatch_evidence(self):
        source = '.neural/actor-a-source/'
        script = source+'bench/neural/submission_bench.py'
        timing = source+'bench/neural/bag_trial.py'
        workload = source+'workload.json'
        timeline = '.neural/long-f/scratch-245760.dispatch.jsonl'
        ordered = source+'bench/neural/ordered_trial.py'
        replay = '.neural/bounded-ab-source/bench/neural/actor_cuda.py'
        join = '.neural/bounded-ab-source/bench/neural/queue_join.py'
        names = [script, timing, ordered, workload, timeline, replay, join]
        target = self.root/'bench'
        for name in names:
            path = target/'overlay'/name
            path.parent.mkdir(exist_ok=True, parents=True)
            path.write_bytes(b'{}')
        jobs = [dict(name=key, args=[script, workload, '.neural/'+key],
                     inputs=names, outputs=['.neural/'+key]) for key in ('job-a', 'job-b')]
        r.d.queue.build(target, jobs, [], self.root/'overlay/bun')
        (target/'lanes.json').write_text(json.dumps([['job-a'], ['job-b']]))
        jobs = json.loads((target/'jobs.json').read_bytes())['jobs']

        def allowed():
            (target/'jobs.json').write_text(json.dumps(dict(
                json.loads((target/'jobs.json').read_bytes()), jobs=jobs)))
            return r._inputs(target, r.d.plan(target)[1])[1]

        self.assertIn(workload, allowed())
        self.assertNotIn(timeline, allowed())
        jobs[0]['args'][2] = '.neural/actor-a-source'
        with self.assertRaises(ValueError):
            allowed()
        jobs[0].update(args=[timing, '--order', 'menu-first'], outputs=[])
        self.assertIn(timing, allowed())
        jobs[0]['args'] = [ordered, '--order', 'control-first']
        self.assertIn(ordered, allowed())
        jobs[0]['args'] = [join, '--slot', '0']
        with self.assertRaisesRegex(ValueError, 'native dual'):
            allowed()
        jobs[0]['args'] = [replay, '--slot', '1']
        self.assertIn(replay, allowed())
        self.assertNotIn(timeline, allowed())
        jobs[0]['args'][-1] = '2'
        with self.assertRaises(ValueError):
            allowed()
        jobs[0].update(args=[replay, '--slot', '1'], outputs=['.neural/job-a'])
        with self.assertRaises(ValueError):
            allowed()
        jobs[0].update(args=[ordered, '--order', 'control-first'], outputs=[])
        self.assertNotIn(timeline, allowed())
        jobs[0]['outputs'] = ['.neural/job-a']
        with self.assertRaises(ValueError):
            allowed()
        jobs[0]['outputs'] = []
        jobs[0]['args'][-1] = 'unknown'
        with self.assertRaises(ValueError):
            allowed()


@unittest.skipUnless(sys.platform == 'linux', 'Worker requires Linux /proc, flock and openat')
class WorkerTests(Package):
    def setUp(self):
        super().setUp()
        self.archive = (self.root / 'inputs.tar.gz').read_bytes()
        self.a, self.b, self.seed = [self.root / Path(r.d.directory_for(self.key, slot)).name
                                    for slot in ('0', '1', 'inputs')]
        for slot in (self.a, self.b, self.seed):
            slot.mkdir()
            (slot / 'inputs.tar.gz').write_bytes(self.archive)
        for folder, jobs in zip((self.a, self.b), self.lanes):
            (folder / 'reports').mkdir()
            for job in jobs:
                (folder / 'reports' / (job + '.exit')).write_bytes(b'0\n')
            for name, body in self.data.items():
                path = folder / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(body)
            (folder / SCRIPT).with_name('untracked.py').write_bytes(b'# inert')

    def run_worker(self, copies=None, **kwargs):
        # Never run the generated command against real worker paths, even on a developer host.
        worker = r._WORKER.replace("'/tmp/trace7-'", repr(str(self.root / 'trace7-')))
        self.assertNotIn('/tmp/', worker.replace(str(self.root), ''))
        def local(_, cmd):
            code = shlex.split(cmd)[2]
            self.assertIn(str(self.root), code)
            out = StringIO()
            with redirect_stdout(out):
                exec(code, {})
            return out.getvalue()
        with patch.object(r, '_WORKER', worker), patch.object(r.d, 'execute', local):
            if copies is not None:
                token = kwargs.get('commit')
                cmd = r._command([self.key, self.lanes, copies, None, False, token])
                return r._execute(None, cmd, self.key, False, token)
            return r.retire(None, self.root, self.key, **kwargs)

    def test_round_cleanup_checks_both_slots_and_leaves_other_files_intact(self):
        relative = '.neural/job-a/lane0/0000.pt'
        for folder in (self.a, self.b):
            path = folder/relative
            path.parent.mkdir(parents=True)
            path.write_bytes(b'committed')
        copies = {'0': {relative: r.d.digest(self.a/relative)}, '1': {}}
        preview = self.run_worker(copies)
        self.assertEqual(preview['total_bytes'], len(b'committed'))
        active = self.b/'active1'
        active.touch()
        with self.assertRaisesRegex(RuntimeError, 'Active'):
            self.run_worker(copies, commit=preview['token'])
        active.unlink()
        self.run_worker(copies, commit=preview['token'])
        self.assertFalse((self.a/relative).exists())
        self.assertTrue((self.b/relative).exists())
        self.assertTrue((self.a/'inputs.tar.gz').exists())

    def test_preview_then_exact_inputs_only_and_seed_opt_in(self):
        checkpoint = self.a / '.neural/job-a/0000.pt'
        checkpoint.parent.mkdir()
        checkpoint.write_bytes(self.data[FROZEN])
        preview = self.run_worker()
        self.assertEqual(preview, self.run_worker())
        self.assertEqual(preview['total_bytes'],
                         2 * (len(self.archive) + sum(len(b) for k, b in self.data.items() if k != EXTRA)))
        with self.assertRaisesRegex(RuntimeError, 'Stale preview'):
            self.run_worker(seed=True, commit=preview['token'])
        result = self.run_worker(commit=preview['token'])
        self.assertEqual(result, dict(preview, committed=True))
        self.assertEqual(self.run_worker()['total_bytes'], 0)
        for folder in (self.a, self.b):
            self.assertFalse((folder / 'inputs.tar.gz').exists())
            self.assertFalse((folder / SCRIPT).exists())
            self.assertTrue((folder / SCRIPT).with_name('untracked.py').is_file())
            self.assertTrue((folder / EXTRA).is_file())
            self.assertTrue((folder / FROZEN).parent.is_dir())
        self.assertEqual(checkpoint.read_bytes(), self.data[FROZEN])
        seed = self.run_worker(seed=True)
        self.assertEqual(seed['total_bytes'], len(self.archive))
        self.run_worker(seed=True, commit=seed['token'])
        self.seed.rmdir()
        self.assertEqual(self.run_worker(seed=True)['total_bytes'], 0)

    def test_all_jobs_terminal_and_idle_on_both_slots(self):
        token = self.run_worker(seed=True)['token']
        for folder in (self.b, self.seed):
            active = folder / 'active1'
            active.symlink_to('dangling')
            with self.assertRaisesRegex(RuntimeError, 'Active'):
                self.run_worker(commit=token, seed=True)
            active.unlink()
        marker = self.a / 'reports/job-c.exit'
        marker.unlink()
        with self.assertRaisesRegex(RuntimeError, 'Missing terminal'):
            self.run_worker(commit=token, seed=True)
        marker.write_bytes(b'1\n')
        with self.assertRaisesRegex(RuntimeError, 'digest'):
            self.run_worker(commit=token, seed=True)
        self.assertTrue((self.b / 'bun').is_file())

    def test_reject_alias_changed_or_missing_member_after_preview(self):
        token = self.run_worker()['token']
        p = self.b / FROZEN
        os.link(p, self.root / 'extra')
        with self.assertRaisesRegex(RuntimeError, 'single-link'):
            self.run_worker(commit=token)
        (self.root / 'extra').unlink()
        p.write_bytes(b'new input')
        with self.assertRaisesRegex(RuntimeError, 'digest'):
            self.run_worker(commit=token)
        p.unlink()
        p.parent.rmdir()
        with self.assertRaisesRegex(RuntimeError, 'Stale preview'):
            self.run_worker(commit=token)
        self.assertTrue((self.a / 'bun').is_file())
        new = self.run_worker()
        self.assertEqual(new['slots']['1']['missing'], 1)
        p.parent.symlink_to((self.a / FROZEN).parent, target_is_directory=True)
        with self.assertRaises(OSError):
            self.run_worker(commit=new['token'])
        p.parent.unlink()
        self.run_worker(commit=new['token'])
        self.assertFalse((self.a / 'bun').exists())


if __name__ == '__main__':
    unittest.main()
