"""Synthetic terminal windows, fake R2 and a simulated worker. No worker code runs."""
from copy import deepcopy
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import retire_tapes as tapes
import test_retire_rounds
import window_results


class RangeTapeTests(unittest.TestCase):
    def test_verification_releases_the_shared_hook_after_a_failed_report(self):
        def check_hook(folder):
            self.assertTrue(tapes._report_lock.locked())
            if folder == 'bad':
                raise ValueError('invalid receipt')
            return dict(source=folder)

        reader = Mock()
        reader.report.side_effect = check_hook
        with self.assertRaisesRegex(ValueError, 'invalid receipt'):
            tapes._verified_report(reader, 'bad')
        self.assertFalse(tapes._report_lock.locked())
        self.assertEqual(tapes._verified_report(reader, 'next'), dict(source='next'))

    def test_four_lane_reports_and_archives_are_study_specific(self):
        import credit_live_plan
        import cache_plan
        import sweep_plan
        import sustain_plan
        pairs = [(credit_live_plan, 'credit'), (cache_plan, 'cache'), (sweep_plan, 'sweep'),
                 (sustain_plan, 'sustain')]
        for i, (plan, label) in enumerate(pairs):
            other = pairs[i-1][0]
            reader, filename = tapes._training_reader(plan.TARGET.name)
            self.assertIs(reader.plan, plan)
            self.assertEqual(filename, label+'.verified.json')
            self.assertEqual(tapes._protocol(plan.TARGET.name, plan.LAUNCH).seeds, plan.SEEDS)
            with self.assertRaisesRegex(ValueError, 'Unknown launch'):
                tapes._protocol(plan.TARGET.name, other.LAUNCH)
            with self.assertRaisesRegex(ValueError, 'training deployment'):
                tapes._archive(plan.TARGET/'attempt'/'job.tar.gz', other.jobs()[0], None, {}, 240)

    def test_each_planning_wave_excludes_its_sibling_and_original(self):
        import fork_plan
        first, second = (fork_plan.course(i) for i in (0, 1))
        for source, sibling, label in ((first, second, 'forkfirst'), (second, first, 'forksecond')):
            root = source.TARGET.name
            self.assertEqual(tapes._protocol(root, source.LAUNCH).root, root)
            self.assertEqual(tapes._training_reader(root)[1], label+'.verified.json')
            for other in (sibling, fork_plan.original):
                with self.assertRaisesRegex(ValueError, 'Unknown launch'):
                    tapes._protocol(root, other.LAUNCH)
                with self.assertRaisesRegex(ValueError, 'training deployment'):
                    tapes._archive(source.TARGET/'attempt'/'job.tar.gz', other.jobs()[0], None, {}, 240)

    def test_long_studies_cannot_borrow_each_others_launch_or_jobs(self):
        import range_plan
        import span_plan
        for plan, other in ((range_plan, span_plan), (span_plan, range_plan)):
            spec = tapes._protocol(plan.TARGET.name, plan.LAUNCH)
            self.assertEqual((spec.rounds, spec.seeds), (240, plan.SEEDS))
            with self.assertRaisesRegex(ValueError, 'Unknown launch'):
                tapes._protocol(plan.TARGET.name, other.LAUNCH)
        job = range_plan.jobs()[0]
        with patch.object(tapes.heads, 'read_archive') as read:
            with self.assertRaisesRegex(ValueError, 'E712'):
                tapes._archive(None, dict(job, args=span_plan.jobs()[0]['args']), None, {}, 240)
            with self.assertRaisesRegex(ValueError, 'Unknown sustained job'):
                tapes._archive(None, dict(job, name='unknown'), None, {}, 240)
            read.assert_not_called()

    def test_both_range_archives_cover_only_committed_tapes(self):
        import range_plan
        import range_results
        from test_dual_pair_report import write_tar
        from test_span_results import evidence
        directory = Path(self.enterContext(TemporaryDirectory())).resolve()
        archive, digest = tapes.window_archive, tapes.digest
        inputs = {}
        for slot in (0, 1):
            job, files, _, manifest = evidence(slot, range_plan, range_results.RANGE)
            root, controls = job['outputs']
            name = job['name']
            for k in archive._required(True, 240, 120):
                files.setdefault(k, k.encode())
            manifest['initial'] = digest(files['scratch.pt'])
            for stem in manifest['markers']:
                lane, i = stem.split('/')
                files[lane+'/args.json'] = b'{}'
                identity = dict(initial=manifest['initial'], experiment=digest(files['experiment.json']),
                                workload=digest(files[lane+'-workload.json']))
                receipt = json.loads(files[stem+'.ready.json'])
                receipt['identity'] = identity
                receipt['files']['args.json'] = digest(b'{}')
                if int(i) in (119, 239):
                    files[stem+'.pt'] = (name+stem).encode()
                for suffix in tapes.SUFFIXES:
                    files[stem+suffix] = (stem+suffix).encode()
                    receipt['files'][suffix] = digest(files[stem+suffix])
                raw = archive.encode(receipt)
                files[stem+'.ready.json'] = raw
                manifest['markers'][stem] = digest(raw)
            files['window.json'] = archive.encode(manifest)
            members = {root+'/'+key: value for key, value in files.items()}
            members.update({f'{controls}/dev/{i:064d}.json': b'{}' for i in range(4)})
            members[f'reports/{name}.log'] = b'closed'
            path = directory/(name+'.tar.gz')
            sha = write_tar(path, members)
            window = dict(manifest=digest(files['window.json']), omitted_commitments=manifest['omitted'],
                          measured={k: digest(v) for k, v in files.items() if k.endswith('.pt')})
            device = dict(job=name, archive=sha, window=window)
            rows = tapes._archive(path, job, sha, device, 240)
            self.assertEqual(len(rows), 240)
            for i, (targets, protected, size) in enumerate(rows):
                stems = [f'{root}/lane{n}/{i:04d}' for n in (0, 1)]
                self.assertEqual(set(targets), {s+ext for s in stems for ext in tapes.SUFFIXES})
                self.assertEqual(set(protected), {s+'.ready.json' for s in stems})
                self.assertEqual(size, sum(len(members[k]) for k in targets))
            inputs[str(slot)] = rows
        batches = list(tapes._batches(inputs, 240))
        self.assertEqual(len(batches), 10)
        self.assertEqual(sum(len(group) for t, _, _ in batches for group in t.values()), 2880)


class TapeTests(unittest.TestCase):
    def setUp(self):
        self.fixture = f = test_retire_rounds.WindowRetirement()
        self.addCleanup(f.doCleanups)
        f.prepare()
        self.report = f.attempt/'window.verified.json'
        self.report.write_text(json.dumps(window_results.report(f.attempt)))
        (f.attempt/'selection.json').write_text(json.dumps(
            dict(attempt=f.attempt.name, project=f.spec.root, plan=f.spec.launch)))
        self.guard = Mock()
        self.removed = set()
        self.fail_readback = False

        def worker(ssh, command, launch, seed, pin):
            self.assertLess(len(command), 60000)
            payload, = f.command.call_args.args
            _, jobs, targets, archive, _, _, *protected = payload
            self.assertIsNone(archive)
            self.assertFalse(seed)
            if pin:
                self.assertTrue(protected)
            slots = {}
            for slot, target in targets.items():
                root = '.neural/'+jobs[int(slot)][0]
                for path in target:
                    self.assertRegex(path, '^'+root+r'/lane[01]/\d{4}(?:[.](?:choices|audit))?[.]json$')
                if protected:
                    self.assertEqual(set(protected[0][slot]), {p.rsplit('/',1)[0]+'/'+p.split('/')[-1][:4]
                                                              +'.ready.json' for p in target})
                present = set(target)-self.removed
                n = sum(len((str(2*int(p.split('/')[-1][:4])+int(p.split('/')[-2][-1]))
                             +p.split('/')[-1][4:]).encode()) for p in present)
                slots[slot] = dict(files=len(present), missing=len(target)-len(present), bytes=n)
                if pin and not self.fail_readback:
                    self.removed.update(target)
            token = tapes.digest(json.dumps(targets, sort_keys=True).encode())
            self.assertIn(pin, (None, token))
            return dict(launch=launch, seed=False, committed=pin is not None, token=token, slots=slots,
                        total_bytes=sum(v['bytes'] for v in slots.values()))
        f.dispatch.side_effect = worker

    def run_study(self, preview=None):
        f = self.fixture
        return tapes.retire(None, f.attempt, f.spec.launch, f.store, devices=['a', 'b'],
                            report=self.report, guard=self.guard, preview=preview)

    def test_exact_scope_and_all_batches_rechecked_before_commit(self):
        preview = self.run_study()
        self.assertEqual(preview['files'], 480)
        self.assertEqual(len(preview['batches']), 2)
        stale = deepcopy(preview)
        stale['batches'][-1]['token'] = '1'*64
        with self.assertRaisesRegex(ValueError, 'Stale'):
            self.run_study(stale)
        self.assertFalse(self.removed)
        self.assertEqual(self.run_study(preview), dict(preview, committed=True))
        self.assertEqual(len(self.removed), 480)

    def test_early_campaign_report_must_match_its_study_and_both_archives(self):
        original = self.report
        self.report = original.parent.parent/original.name
        self.report.write_bytes(original.read_bytes())
        with self.assertRaisesRegex(ValueError, 'standalone'):
            self.run_study()
        original.unlink()
        self.assertEqual(self.run_study()['files'], 480)
        proof = json.loads(self.report.read_bytes())
        proof['devices'][1]['archive'] = '0'*64
        self.report.write_text(json.dumps(proof))
        with self.assertRaisesRegex(ValueError, 'Wrong sparse'):
            self.run_study()
        self.report = self.report.with_name('tail.verified.json')
        with self.assertRaisesRegex(ValueError, 'standalone'):
            self.run_study()
        self.assertFalse(self.removed)

    def test_require_report_commitments_and_physical_readback(self):
        self.fail_readback = True
        with self.assertRaisesRegex(ValueError, 'readback'):
            self.run_study(self.run_study())
        proof = json.loads(self.report.read_bytes())
        proof['devices'][0]['window']['manifest'] = '0'*64
        self.report.write_text(json.dumps(proof))
        with self.assertRaisesRegex(ValueError, 'commitments'):
            self.run_study()
        self.assertFalse(self.removed)

    def test_archive_marker_mismatch_prevents_even_preview(self):
        original = tapes.heads.read_archive

        def changed(*args, **kwargs):
            files, hashes = original(*args, **kwargs)
            hashes['lane0/0013.choices.json'] = '0'*64
            return files, hashes

        with patch.object(tapes.heads, 'read_archive', side_effect=changed):
            with self.assertRaisesRegex(ValueError, 'committed evidence'):
                self.run_study()
        self.fixture.dispatch.assert_not_called()


if __name__ == '__main__':
    unittest.main()
