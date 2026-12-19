"""Boundary, integrity and restart checks for the paired rotation monitor."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rotation_activity as activity


class RotationActivity(unittest.TestCase):
    def test_train_panel_and_gap_charge_each_sample_once(self):
        runs = [dict(start=0, end=9, train=[1, 8], panel=[4, 6]),
                dict(start=10, end=14, panel=[10, 14])]
        clock = dict(elapsed_s=14, train_s=7, overlap_s=2, panel_s=6)
        samples = [(i, i) for i in range(-1, 15)]
        result = activity.measure(runs, samples, clock, 7)
        self.assertEqual([result[k]['seconds'] for k in ('train_only', 'both', 'panel_only', 'outside')],
                         [5, 2, 4, 3])
        self.assertEqual(result['both']['active_pct'], 4.5)
        self.assertEqual(result['panel_only']['active_pct'], 11.5)
        self.assertEqual(result['through_panels']['samples'], 14)
        self.assertEqual(result['through_panels']['games_h'], 1800)
        self.assertEqual(result['training']['games_h'], 3600)
        peer = [dict(train=[5, 10], panel=[5, 13])]
        self.assertEqual(activity.concurrent([runs, peer]), dict(both_training_s=3, both_evaluating_s=4))
        with self.assertRaisesRegex(ValueError, 'phase totals'):
            activity.measure(runs, samples, dict(clock, overlap_s=3), 7)
        with self.assertRaisesRegex(ValueError, 'coverage'):
            activity.measure(runs, samples[2:], clock, 7)

    def test_classification_requires_the_whole_receipt_interval(self):
        updates = [dict(span=(x, x+2), games=432, decisions=90, seconds=1.5, rollout_s=.6, ppo_s=.8)
                   for x in range(0, 10, 2)]
        result = activity.breakdown(updates, [(2, 6), (9, 12)])
        self.assertEqual(result['alone']['updates'], 2)
        self.assertEqual(result['panel']['updates'], 2)
        self.assertEqual(result['panel']['decisions_s'], 60)
        self.assertEqual(result['boundary']['updates'], 1)

    def test_swapped_device_drop_and_restart_are_not_rates(self):
        ids = ['A', 'B']
        path = Path('attempt')
        header = dict(devices=ids, start_unix=100, interval=2)
        deployment = dict(devices=ids, key=activity.PROTOCOL.launch, attempt=path.name)
        devices = {k: dict(index=i, uuid=k, name='RTX 4090') for i, k in enumerate(ids)}
        gpu = {k: dict(util_pct=i) for i, k in enumerate(ids)}
        rows = [dict(t=0, identity=devices), dict(t=1, gpu=gpu), dict(t=3, gpu=gpu), dict(t=6, end='stop')]
        self.assertEqual(activity.trace(header, rows, deployment, path)[1], [(1, 1), (3, 1)])
        with self.assertRaisesRegex(ValueError, 'deployment'):
            activity.trace(header, rows, dict(deployment, devices=ids[::-1]), path)
        rows[2]['t'] = 5
        with self.assertRaisesRegex(ValueError, 'samples'):
            activity.trace(header, rows, deployment, path)
        with self.assertRaisesRegex(ValueError, 'resumed'):
            activity.schedule({'study.json': b'{"resumed":true}'}, dict(resumed=False), [])


if __name__ == '__main__':
    unittest.main()
