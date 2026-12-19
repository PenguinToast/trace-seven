"""Pin phase attribution between paired, staggered learner blocks."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from gpu_load import METRICS
import memory_phases as mp


class MemoryPhasesTest(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory()))
        ids = ['a', 'b']
        self.monitor = self.root / 'load.jsonl'
        rows = [dict(devices=ids, interval=1., start_unix=100., gated=True),
                dict(identity={x: dict(uuid=x) for x in ids})]
        for t in range(1, 101):
            # Both devices stay busy during the panel. No CPU delta may
            # include the large jump between the two training windows.
            util = [100, 100] if 41 <= t < 60 else [20, 30]
            rows.append(dict(t=t, busy=[True, True], container=dict(usage_usec=(t+500*(t >= 50))*1_000_000),
                             gpu={k: dict.fromkeys(METRICS, v) for k, v in zip(ids, util)}))
        self.monitor.write_text(''.join(json.dumps(row)+'\n' for row in rows))

    def job(self, slot, rollout):
        root = self.root / str(slot)
        root.mkdir()
        blocks, steps = [], []
        for i, start in enumerate([100, 160]):
            steps.append(dict(end=i+1))
            name = f'train-{i}.log'
            (root / f'scratch-{i+1}.json').write_text(json.dumps(dict(log=name)))
            clocks = [dict(ordinary_finishes={}, rollout_seconds=rollout),
                      dict(iteration_seconds=39., ppo_seconds=38-rollout, save_seconds=1.)]
            (root / name).write_text('\n'.join(map(json.dumps, clocks)))
            blocks.append(dict(start=start, end=start+41, completed=10, exercises=1, choices=50,
                               rollout_s=rollout, ppo_s=38-rollout, save_s=1.))
        (root / 'experiment.json').write_text(json.dumps(dict(steps=steps)))
        return root, dict(slot=slot, name=str(slot), blocks=blocks)

    def test_interior_counts_keep_unknown_phases_separate_from_panels(self):
        jobs, pieces = [], []
        for slot, rollout in enumerate([20, 10]):
            root, job = self.job(slot, rollout)
            jobs.append(job)
            for span in mp.phase_windows(root, job['blocks']):
                pieces.append(dict(slot=slot, name=str(len(pieces)), blocks=[span]))
        expected = mp.joint_load(self.monitor, jobs)
        actual = mp.coverage(self.monitor, jobs, pieces, expected)
        self.assertEqual((expected['samples'], expected['sampled_s']), (78, 76.))
        self.assertEqual([g['util_pct']['mean'] for g in expected['gpu']], [20, 30])
        self.assertEqual(expected['container']['mean_cpu_cores'], 1.)
        self.assertEqual({k: v['samples'] for k, v in actual['phases'].items()},
                         {'rollout/rollout': 10, 'rollout/ppo': 10, 'ppo/rollout': 0, 'ppo/ppo': 26})
        self.assertEqual(actual['unclassified'], 32)
        self.assertEqual(actual['slots'][0]['rollout']['samples'], 30)
        self.assertEqual(actual['slots'][1]['ppo']['samples'], 46)
        durations = mp.durations(jobs)
        self.assertEqual((durations['device_s'], durations['other_s'], durations['choices']), (164, 8, 200))
        with self.assertRaisesRegex(ValueError, 'telemetry'):
            mp.coverage(self.monitor, jobs, pieces, dict(expected, samples=79))

    def test_fail_closed_on_contradictory_clocks_and_allow_no_attribution(self):
        root, job = self.job(0, 20)
        for block in job['blocks']:
            block['end'] = block['start'] + 70
        self.assertEqual(mp.phase_windows(root, job['blocks']), [])
        job['blocks'][0]['end'] = 138
        with self.assertRaisesRegex(ValueError, 'Inconsistent'):
            mp.phase_windows(root, job['blocks'])


if __name__ == '__main__':
    unittest.main()
