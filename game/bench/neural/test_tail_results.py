"""Offline paired-curve checks. No GPU, training or checkpoint deserialization."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import duplex_evidence
from scorecard import FINAL, load
import tail_repair
import tail_results as results
from test_dual_pair_report import write_tar
from test_duplex_evidence import fixture
from test_scorecard import fixtures


def pair(slot):
    panels, files = {}, {}
    for i in (0, 1):
        enabled = i != slot
        lane = f'lane{i}'
        files[lane+'-workload.json'] = b'shared'
        files[lane+'/0000.choices.json'] = json.dumps([[0], [i], [1]])
        for n in range(40):
            audit = dict(verified=432, native_s=1., audit_s=.5, recovery_s=.125,
                         replayed=[0] if n == i else [], disputed=[])
            timer = dict(total_s=4., ordered_ppo=dict(passes=[dict(forward=3)]*2),
                         tail_policy=enabled, tail_calls=[8, 3, 3] if enabled else [0, 0, 0])
            files[f'{lane}/{n:04d}.ready.json'] = json.dumps(dict(log=[audit, timer]))
        for n in (16, 40):
            settings, games, _ = load(list(fixtures(12, FINAL, transfer_loss=enabled == (n == 16))),
                                      0, 12, False)
            if enabled and n == 40:
                key = ('medium', 'net')
                games[1].winners[key] = None
                games[1].capped[key] = 601
            panels[f'{lane}-{n}'] = settings, games
    return files, panels


class TailResults(unittest.TestCase):
    def test_terminal_authenticates_repaired_b_only_after_window_validation(self):
        import queue_tail
        args = [tail_repair.WORKER.with_name('native_trial.py').as_posix(), '.neural/tail-b',
                '--window-curve', '40', '--scratch', '.neural/long-f/horizon-scratch.pt',
                '--past', '.neural/long-d/horizon-past.pt', '--exe', '.neural/progress-e459']
        job = queue_tail.job(args)
        previous, choices = b'{"segment":1}', b'[[1,2]]'
        recorded = {'.json': tail_repair.REPAIR['workload'], '.choices.json': results.digest(choices)}
        log = [dict(verified=432), dict(iteration=19), dict(tail_policy=True)]
        marker = tail_repair.encode(dict(segment=2, files=recorded, log=log))
        runs = [dict(start_iteration=n) for n in (19, 18)]
        study = dict(resumed=True, clock=dict(start=2, runs=runs))
        files = {'study.json': json.dumps(study), 'lane0/0018.ready.json': previous,
                 'lane0/0019.ready.json': marker, 'lane0/0019.choices.json': choices,
                 'lane1/0017.ready.json': previous, 'lane1/0018.ready.json': b'{"segment":2}'}
        path = Path(self.enterContext(tempfile.TemporaryDirectory()))/'tail-b.tar.gz'
        omitted = {'lane0/0000.pt': 'a'*64}
        window = self.enterContext(patch.object(results.window_results, 'terminal', return_value=omitted))
        self.assertIs(results._terminal(path, {'name': 'tail-a'}, {}, {}), omitted)
        window.side_effect = ValueError('bad window')
        with self.assertRaisesRegex(ValueError, 'bad window'):
            results._terminal(path, job, {}, {})
        window.side_effect = None
        self.enterContext(patch.dict(tail_repair.REPAIR, previous=results.digest(previous)))
        announcement = tail_repair.encode(dict(tail_repair=tail_repair._receipt(marker)))
        write_tar(path, {'reports/tail-b.log': announcement})
        with self.assertRaisesRegex(ValueError, 'live E477 commit'):
            results._terminal(path, job, files, {})
        self.enterContext(patch.object(results, 'REPAIRED_MARKER', results.digest(marker)))
        self.assertIs(results._terminal(path, job, files, {}), omitted)
        with self.assertRaisesRegex(ValueError, 'repair job'):
            results._terminal(path, dict(job, args=args+['--smoke']), files, {})
        for edited, error in [
            ({'study.json': json.dumps(dict(study, resumed=False))}, 'resume'),
            ({'lane1/0018.ready.json': previous}, 'segment boundary'),
            ({'lane0/0019.choices.json': choices+b' '}, 'reroll'),
        ]:
            with self.subTest(error=error), self.assertRaisesRegex(ValueError, error):
                results._terminal(path, job, files | edited, {})
        runs[1]['start_iteration'] = 19
        with self.assertRaisesRegex(ValueError, 'resume'):
            results._terminal(path, job, files | {'study.json': json.dumps(study)}, {})
        write_tar(path, {'reports/tail-b.log': b'ordinary output only'})
        with self.assertRaisesRegex(ValueError, 'announcement'):
            results._terminal(path, job, files, {})

    def test_pinned_treatment_and_pair_specific_namespaces(self):
        import tail_plan
        self.assertEqual(results.protocol().seeds, results.SEEDS)
        with patch.dict(tail_plan.WORKLOADS, {'tail-b-1': tail_plan.WORKLOADS['tail-a-1']}):
            with self.assertRaises(ValueError):
                results.protocol()
        with patch.dict(tail_plan.TREATMENT, {'tail-b': 1}):
            with self.assertRaises(ValueError):
                results.protocol()

    def test_both_attempt_names_use_the_checked_curve_archive_reader(self):
        with tempfile.TemporaryDirectory() as folder:
            for name in results.SEEDS:
                root = '.neural/'+name
                job = dict(name=name, outputs=[root, root+'-controls'])
                tar = Path(folder)/(name+'.tar.gz')
                sha = write_tar(tar, {'reports/'+name+'.log': b'ok', root+'/window.json': b'{}'})
                files, _ = results.heads.read_archive(tar, job, sha, extended=True, curve=True)
                self.assertEqual(files['window.json'], b'{}')
                with self.assertRaisesRegex(ValueError, 'digest'):
                    results.heads.read_archive(tar, job, '0'*64, extended=True, curve=True)

    def test_reversed_lane_order_clustered_intervals_and_cap_nonwins(self):
        rows = []
        for slot in (0, 1):
            files, panels = pair(slot)
            detail = results.detail(files, panels, slot=slot)
            self.assertEqual(detail['opening_changed_unrepaired'], 1)
            train = detail['training']
            self.assertEqual(train['control']['lane'], f'lane{slot}')
            self.assertEqual(train['tail']['calls'], [320, 120, 120])
            self.assertEqual(train['control']['recovery_s'], 5.)
            self.assertEqual(train['control']['repairs'][0]['update'], slot+1)
            rows.append({(x['update'], x['seat'], x['opponent']): x for x in detail['rows']})
        self.assertEqual(rows[0], rows[1])
        row = rows[0]
        self.assertEqual(len(row), 24)
        field = row[40, 'runner', 'medium+guarded']
        self.assertEqual((field['openings'], field['games'], field['tail_caps']), (12, 24, 1))
        self.assertEqual((field['gains'], field['losses'], field['tail']), (15, 0, 15))
        self.assertAlmostEqual(field['pp'], 62.5)
        self.assertEqual(row[16, 'corp', 'transfer']['losses'], 24)
        self.assertEqual(row[40, 'corp', 'transfer']['paired95_pp'], row[40, 'corp', 'past']['paired95_pp'])
        self.assertEqual(row[40, 'runner', 'hard']['pp'], 0)
        self.assertIsNone(row[40, 'runner', 'hard']['paired95_pp'])

    def test_same_training_seed_within_pair_but_distinct_actions_and_behavior(self):
        devices = []
        for i, (job, seeds) in enumerate(results.SEEDS.items()):
            ids = {k: job+k for k in results.base.LANES}
            devices.append(dict(slot=i, job=job, seeds=seeds, initial='common', resumed=False,
                                controls={k: job+k for k in FINAL}, endpoints=ids,
                                midpoints={k: v+'-16' for k, v in ids.items()},
                                openings={k: dict.fromkeys(('rollout', 'actions', 'behavior'), v)
                                          for k, v in ids.items()},
                                training={k: dict(decisions=100) for k in ids},
                                totals=dict(games=34560, seconds=1800),
                                detail=results.detail(*pair(i), slot=i)))
        report = results.summarize(devices)
        self.assertEqual(report['pooled']['games_per_gpu_hour'], 69120)
        self.assertEqual(len(report['summary']), 24)
        devices[1].update(resumed=True, totals=None)
        self.assertIsNone(results.summarize(devices)['pooled'])
        opening = devices[1]['openings']
        for key in ('actions', 'behavior', 'rollout'):
            original = opening['lane0'][key]
            opening['lane0'][key] = opening['lane1'][key]
            with self.assertRaises(ValueError):
                results.summarize(devices)
            opening['lane0'][key] = original

    def test_reject_wrong_treatment_unmatched_schedule_or_only_repair_differences(self):
        files, panels = pair(0)
        with self.assertRaises(ValueError):
            results.detail(files, panels, slot=1)
        for name, value in [('lane1-workload.json', b'other'),
                            ('lane1/0000.choices.json', '[[1],[0],[1]]'),
                            ('lane1/0039.ready.json', files['lane0/0039.ready.json'])]:
            with self.subTest(name=name), self.assertRaises(ValueError):
                results.detail({**files, name: value}, panels, slot=0)
        panels['lane1-16'][1][0].winners['hard', 'hard'] = 'corp'
        with self.assertRaisesRegex(ValueError, 'Unmatched'):
            results.detail(files, panels, slot=0)

    def test_same_workload_requires_explicit_matched_mode_and_same_seed(self):
        case = fixture(recovery=True)
        files, hashes = case['files'], case['hashes']
        with self.assertRaises(ValueError):
            duplex_evidence.verify_lane(**case, matched=True)
        case['seeds'] = {'duplex-a': (457, 457)}
        files['lane1-workload.json'] = files['lane0-workload.json']
        hashes['lane1-workload.json'] = hashes['lane0-workload.json']
        experiment = json.loads(files['experiment.json'])
        experiment['seeds'] = [457, 457]
        experiment['workloads']['duplex-a-1'] = hashes['lane0-workload.json']
        files['experiment.json'] = json.dumps(experiment).encode()
        hashes['experiment.json'] = results.digest(files['experiment.json'])
        for i in range(4):
            key = f'lane0/{i:04d}.ready.json'
            row = json.loads(files[key])
            row['identity']['experiment'] = hashes['experiment.json']
            files[key] = json.dumps(row).encode()
        stats, _ = duplex_evidence.verify_lane(**case, matched=True)
        self.assertEqual(stats['disputed'], 1)
        with self.assertRaises(ValueError):
            duplex_evidence.verify_lane(**case)
        case['seeds']['duplex-a'] = (457, 461)
        with self.assertRaises(ValueError):
            duplex_evidence.verify_lane(**case, matched=True)


if __name__ == '__main__':
    unittest.main()
