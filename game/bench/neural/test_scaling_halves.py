"""Equal-budget contrasts, paired redraws, shared controls and Reach evidence gates."""
from copy import deepcopy
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scaling_halves as halves


class ScalingTests(unittest.TestCase):
    def setUp(self):
        self.table = np.zeros((8, 4, 3, 16, 2, 4), dtype=bool)
        self.draws = (np.eye(16), np.full((3, 16), 1/16))

    def test_equal_training_then_stalled_progress(self):
        for i in range(8):
            for age in range(3):
                self.table[i, :, age, :2*i+age, 0, 0] = True
        item = halves.compare(self.table, self.draws)['hard']
        self.assertEqual((item['wins'][-1], item['games'], item['control_games']), ([56, 60, 64], 64, 32))
        raw = item['raw']
        for name in ('first_four', 'next_four', 'first_four_matched', 'next_four_matched'):
            self.assertEqual(raw[name]['family'], [50., 50., 50.])
        self.assertEqual(raw['fit_difference']['cell'][0], 0.)
        self.assertEqual(raw['all_matched']['cell'], [100., 100., 100.])
        self.assertEqual([p['cell'][0] for p in raw['redraws']], [0.]*7)
        self.table[4:] = self.table[3, :, -1:]
        flat = halves.compare(self.table, self.draws)['hard']['raw']
        self.assertEqual(flat['next_four']['cell'][0], 0.)
        self.assertEqual(flat['matched_difference']['cell'][0], -50.)
        self.assertAlmostEqual(flat['rate_change_per_100k']['cell'][0], -50*100_000/halves.HALF, places=4)

    def test_deal_shift_is_a_redraw_and_control_is_counted_once(self):
        self.table[5:, :2, :, :8, :, 1:] = True
        item = halves.compare(self.table, self.draws)['transfer']
        raw = item['raw']
        self.assertEqual(item['control_wins'][-1], 24)
        self.assertEqual(item['control_games'], 96)
        self.assertGreater(raw['next_four']['cell'][0], 0.)
        self.assertEqual(raw['all_matched']['cell'], [0., 0., 0.])
        self.assertEqual(raw['all_redraws']['cell'], [25., 0., 50.])
        self.assertEqual(raw['all_redraws']['family'], [25., 25., 25.])
        self.assertEqual(raw['all_redraws'], raw['endpoint'])
        self.assertEqual(raw['redraws'][4], raw['endpoint'])
        self.assertEqual(item['vs_control']['next_four']['cell'], [0., 0., 0.])
        self.table[6, 1, :, 1, 1, 2] = False
        with self.assertRaisesRegex(ValueError, 'shared reference'):
            halves.compare(self.table, self.draws)

    def test_draws_keep_both_siblings_and_both_halves_paired(self):
        # A cell-specific gain in both halves has a wide marginal interval
        # but a point-zero paired difference despite the intervening redraw.
        self.table[[3, 7], 0, 2, :8, 0, 0] = True
        row = halves.compare(self.table, self.draws)['hard']['raw']
        self.assertEqual(row['first_four_matched']['cell'], [12.5, 0., 25.])
        self.assertEqual(row['matched_difference']['cell'], [0., 0., 0.])
        self.assertEqual(row['all_redraws']['cell'][0], -12.5)
        self.assertEqual(row['endpoint']['cell'][0], 12.5)


class EvidenceTests(unittest.TestCase):
    def setUp(self):
        self.field = halves.panels.study(reach=True)
        self.attempt = halves._attempt(self.field)

    def test_distinct_explicit_pins_and_fixed_attempt(self):
        for bad in ('', 'A'*64, '1'*64, 'a'*63):
            with self.assertRaisesRegex(ValueError, 'independent Reach'):
                halves._reader('1'*64, '2'*64, bad)
        with self.assertRaisesRegex(ValueError, 'attempt'):
            halves._terminal(self.field, self.attempt.with_name('other'), {}, {})
        with self.assertRaisesRegex(ValueError, 'scope'):
            halves._attempt(SimpleNamespace(receipt=halves.REACH, root=Path('other'), plan=self.field.plan))

    def test_rejects_changed_controller_proof_or_prefix(self):
        jobs = self.field.rule.SEEDS
        panels = {job: {f'{lane}-{age}': dict(sha=lane) for lane in halves.LANES for age in (0, 120, 240)}
                  for job in jobs}
        proof = dict(panels=panels, controls={j: dict.fromkeys(halves.FINAL, j) for j in jobs},
                     reference='cpu', linux_reference='linux', growth={'0': {}}, mean_gpu_hours_per_learner=1.)
        trained = dict(pooled=dict(gpu_seconds=14400))
        verify = Mock(return_value=trained)
        with patch.object(halves, '_read', return_value=deepcopy(proof)), \
                patch.object(halves, 'regular', side_effect=lambda p: p), \
                patch.object(self.field.results, 'report', verify):
            halves._terminal(self.field, self.attempt, trained, proof)
            verify.assert_called_once_with(self.attempt, controller=self.attempt/'campaign.log')
            with self.assertRaisesRegex(ValueError, 'terminal verification'):
                halves._terminal(self.field, self.attempt, dict(trained, extra=True), proof)
            proof['panels']['reach-a']['lane0-0']['sha'] = 'another parent'
            with self.assertRaisesRegex(ValueError, 'prefix'):
                halves._terminal(self.field, self.attempt, trained, proof)

    def test_incomplete_learner_cannot_hide_in_course_total(self):
        jobs = self.field.rule.SEEDS
        devices = []
        for job, seeds in jobs.items():
            training = {lane: dict(epochs=2, updates=240, games=103680, seed=seeds[i],
                                   rate=self.field.rule.rate(job, i))
                        for i, lane in enumerate(halves.LANES)}
            devices.append(dict(job=job, games=207360, training=training))
        report = dict(games=414720, devices=devices, pooled=None)
        proof = dict(mean_gpu_hours_per_learner=None)
        halves._budget(self.field, report, proof)
        devices[1]['training']['lane0']['epochs'] = 1
        with self.assertRaisesRegex(ValueError, 'training budget'):
            halves._budget(self.field, report, proof)


if __name__ == '__main__':
    unittest.main()
