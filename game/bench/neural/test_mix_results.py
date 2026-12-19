"""E465 must start from matched ordinary actor credit, even under reversed assignment."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mix_results as results
from test_tail_results import pair


def data(slot):
    files, panels = pair(slot)
    for i, lane in enumerate(results.base.LANES):
        use = slot != i
        files[lane+'/0000.choices.json'] = b'[[1],[2]]'
        files[lane+'/0000.audit.json'] = b'{"checked":["a","b"]}'
        for j in range(40):
            info = dict(enabled=use, mass=.05, gain=.905, games=2, runner_rows=18, voluntary=13,
                        active_games=2, changed=13, flips=3, base_squared=3., mixed_squared=4.)
            update = dict(iteration=j, teacher_free=True, actor_mix=info, decisions=20, games=2,
                          baseline_behavior_sha256='1'*64, behavior_sha256=('2' if use else '1')*64,
                          rollout_sha256='3'*64)
            files[f'{lane}/{j:04d}.ready.json'] = json.dumps(dict(log=[update]))
    return files, panels


class MatchedCreditTests(unittest.TestCase):
    def test_arm_order_and_restart(self):
        devices = []
        for i, (job, seeds) in enumerate(results.protocol().seeds.items()):
            detail = results.detail(*data(i), slot=i)
            self.assertEqual(detail['training']['mix']['lane'], f'lane{1-i}')
            self.assertEqual(detail['training']['mix']['voluntary'], 520)
            device = dict(slot=i, job=job, seeds=seeds, initial='common', resumed=False,
                          controls={k: job+k for k in results.FINAL}, detail=detail,
                          openings={k: dict.fromkeys(('rollout', 'actions', 'behavior'), job)
                                    for k in results.base.LANES},
                          training={k: dict(decisions=100) for k in results.base.LANES},
                          totals=dict(games=34560, seconds=1800))
            for t in ('midpoints', 'endpoints'):
                device[t] = {k: job+k+t for k in results.base.LANES}
            devices.append(device)
        result = results.summarize(devices)
        self.assertEqual(result['pooled']['games'], 69120)
        self.assertEqual(result['devices'][0]['detail']['rows'], result['devices'][1]['detail']['rows'])
        devices[1]['resumed'] = True
        self.assertIsNone(results.summarize(devices)['pooled'])
        devices[1]['openings']['lane1']['actions'] = 'other'
        with self.assertRaises(ValueError):
            results.summarize(devices)

    def test_nonmatching_openings_and_incomplete_treatment(self):
        files, _ = data(1)
        for field in ('baseline_behavior_sha256', 'rollout_sha256'):
            key = 'lane0/0000.ready.json'
            row = json.loads(files[key])
            row['log'][0][field] = '4'*64
            with self.assertRaises(ValueError):
                results.training(files | {key: json.dumps(row)}, 1, 40)
        for key, replacement in [('lane1/0000.audit.json', '{"checked":["b","a"]}'),
                                 ('lane1/0000.choices.json', '[[2],[1]]'),
                                 ('lane0-workload.json', 'other'),
                                 ('lane0/0039.ready.json', files['lane1/0039.ready.json'])]:
            with self.assertRaises(ValueError):
                results.training(files | {key: replacement}, 1, 40)


if __name__ == '__main__':
    unittest.main()
