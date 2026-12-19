"""Offline E513 assignment, counterfactual, paired strength and throughput checks."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import trace_results as results
from test_dual_pair_report import write_tar
from test_tail_results import pair


def data(slot):
    files, panels = pair(slot)
    for i, lane in enumerate(results.base.LANES):
        enabled = slot != i
        files[lane+'/0000.choices.json'] = b'[[1],[2]]'
        files[lane+'/0000.audit.json'] = b'{"checked":["a","b"]}'
        for j in range(40):
            info = dict(enabled=enabled, rate=.865, gain=.847, games=2, runner_rows=18, voluntary=13,
                        active_games=2, changed=13, flips=3, base_squared=3., trace_squared=4.)
            update = dict(iteration=j, teacher_free=True, runner_trace=info, decisions=20, games=2,
                          baseline_behavior_sha256='1'*64, behavior_sha256=('2' if enabled else '1')*64,
                          rollout_sha256='3'*64)
            files[f'{lane}/{j:04d}.ready.json'] = json.dumps(dict(log=[update]))
    return files, panels


class TraceResults(unittest.TestCase):
    def test_pinned_protocol_and_curve_archives(self):
        plan = results.plan
        self.assertEqual(results.base.study_for(plan.TARGET), results.protocol())
        with patch.dict(plan.TREATMENT, {'trace-b': 1}), self.assertRaises(ValueError):
            results.protocol()
        with patch.dict(plan.WORKLOADS, {'trace-b-1': plan.WORKLOADS['trace-a-1']}), self.assertRaises(ValueError):
            results.protocol()
        with tempfile.TemporaryDirectory() as folder:
            for name in plan.SEEDS:
                root = '.neural/'+name
                job = dict(name=name, outputs=[root, root+'-controls'])
                tar = Path(folder)/(name+'.tar.gz')
                sha = write_tar(tar, {'reports/'+name+'.log': b'ok', root+'/window.json': b'{}'})
                files, _ = results.heads.read_archive(tar, job, sha, extended=True, curve=True)
                self.assertEqual(files['window.json'], b'{}')

    def test_reversed_treatment_and_separate_paired_panels(self):
        devices = []
        for i, (job, seeds) in enumerate(results.protocol().seeds.items()):
            detail = results.detail(*data(i), slot=i)
            self.assertEqual(detail['training']['control']['lane'], f'lane{i}')
            self.assertEqual(detail['training']['trace']['lane'], f'lane{1-i}')
            for arm in detail['training'].values():
                self.assertEqual((arm['voluntary'], arm['flips']), (520, 120))
                self.assertAlmostEqual(arm['rms_ratio'], (4/3)**.5)
            device = dict(slot=i, job=job, seeds=seeds, initial='common', resumed=False,
                          controls={k: job+k for k in results.base.FINAL}, detail=detail,
                          openings={k: dict.fromkeys(('rollout', 'actions', 'behavior'), job)
                                    for k in results.base.LANES},
                          training={k: dict(decisions=100) for k in results.base.LANES},
                          totals=dict(games=34560, seconds=1800))
            for t in ('midpoints', 'endpoints'):
                device[t] = {k: job+k+t for k in results.base.LANES}
            devices.append(device)
        report = results.summarize(devices)
        self.assertEqual(report['pooled']['games_per_gpu_hour'], 69120)
        rows = {(r['update'], r['seat'], r['opponent']): r for r in report['summary']}
        self.assertEqual(len(rows), 24)
        field = rows[40, 'runner', 'medium+guarded']
        self.assertEqual((field['games'], field['gains'], field['losses']), (48, 30, 0))
        self.assertEqual((field['trace'], field['trace_caps'], field['mean_pp']), (30, 2, 62.5))
        self.assertEqual(len(field['by_grid_paired95_pp']), 2)
        self.assertEqual(rows[16, 'corp', 'transfer']['losses'], 48)
        self.assertEqual(rows[40, 'runner', 'hard']['by_grid_pp'], [0, 0])
        devices[1]['resumed'] = True
        self.assertIsNone(results.summarize(devices)['pooled'])
        devices[1]['openings']['lane1']['actions'] = 'other'
        with self.assertRaises(ValueError):
            results.summarize(devices)

    def test_matching_openings_and_uninterrupted_treatment(self):
        files, _ = data(1)
        key = 'lane0/0000.ready.json'
        for field in ('baseline_behavior_sha256', 'rollout_sha256', 'flips'):
            row = json.loads(files[key])
            update = row['log'][0]
            if field == 'flips':
                update['runner_trace']['flips'] += 1
            else:
                update[field] = '4'*64
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, 'opening'):
                results.training(files | {key: json.dumps(row)}, 1, 40)
        key = 'lane0/0039.ready.json'
        for annotation in ('runner_trace', 'actor_mix'):
            row = json.loads(files[key])
            row['log'].append({annotation: {}})
            with self.subTest(annotation=annotation), self.assertRaisesRegex(ValueError, 'misplaced'):
                results.training(files | {key: json.dumps(row)}, 1, 40)
        for key, replacement in [('lane1/0000.audit.json', '{"checked":["b","a"]}'),
                                 ('lane1/0000.choices.json', '[[2],[1]]'),
                                 ('lane0-workload.json', 'other'),
                                 ('lane0/0039.ready.json', files['lane1/0039.ready.json'])]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                results.training(files | {key: replacement}, 1, 40)


if __name__ == '__main__':
    unittest.main()
