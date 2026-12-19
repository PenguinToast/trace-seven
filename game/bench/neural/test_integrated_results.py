"""Acceptance checks for matched end-to-end throughput, independent of machine speeds."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import integrated_results as result
import queue_integrated as trial


class Comparisons(unittest.TestCase):
    def test_drift_in_either_learner_or_device_cancels_the_paired_speedup(self):
        stock = [dict(tensors='a', ppo=[{}, {}]) for _ in range(8)]
        pairs = []
        for device in range(2):
            drift = {}
            for name, key in [('actor', 'actions'), ('submit', 'rng'), ('both', 'tensors')]:
                candidate = stock.copy()
                if device == 1 and name != 'submit':
                    candidate[6] = dict(candidate[6], **{key: 'b'})
                drift[name] = result.differences(stock, candidate)
            metrics = {k: dict(seconds=(120 if k == 'stock' else 80) + device*20) for k in trial.MODES}
            pairs.append(dict(slot=device, start=device, end=600, drift=drift, metrics=metrics))
        self.assertEqual(pairs[1]['drift']['both'], [dict(lane=1, update=2, fields=['tensors'])])
        outcomes = result.summarize(pairs)['comparisons']
        for k in ('actor', 'both'):
            self.assertIsNone(outcomes[k]['speedup'])
            self.assertIsNone(outcomes[k]['device_speedups'])
        self.assertAlmostEqual(outcomes['submit']['speedup'], 260/180)
        pairs[1]['start'] = 600
        with self.assertRaisesRegex(ValueError, 'concurrent'):
            result.summarize(pairs)

    def test_both_passes_and_all_learners_are_required(self):
        before = [dict(ppo=[{'steps': 3}, {'steps': 3}])]*2
        after = [before[0], dict(ppo=[{'steps': 3}])]
        self.assertEqual(result.differences(before, after), [dict(lane=1, update=0, fields=['ppo'])])
        with self.assertRaises(ValueError):
            result.differences(before, after[:1])

    def test_opposed_orders_and_only_one_actor_or_submission_switch(self):
        self.assertEqual(trial.order(0, False), tuple(reversed(trial.order(1, False))))
        self.assertEqual(trial.order(0, True), ('stock', 'submit'))
        self.assertEqual(trial.flags('stock'), [])
        self.assertEqual(trial.flags('actor'), ['--ordered-actor'])
        self.assertEqual(trial.flags('submit'), ['--queued-ppo'])
        self.assertEqual(trial.flags('both'), trial.flags('actor') + trial.flags('submit'))
        with self.assertRaises(ValueError):
            trial.flags('typo')


if __name__ == '__main__':
    unittest.main()
