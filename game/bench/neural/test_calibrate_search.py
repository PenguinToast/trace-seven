"""Keep the calibration split honest and the proposal set independent."""
from dataclasses import replace
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import calibrate_search as study
from generative import AGENDA, Group, marginal


def row(game, target, age=0):
    slots = np.zeros((1, 16), dtype=np.int16)
    slots[0, [0, 5, 8]] = [2, age, 1]
    return Group(f'validation/{game}', 'play', np.zeros(48, np.int16), np.zeros((2, 32), np.int16),
                 slots, np.array([[target], [1], [2]], np.int16))


def scorer(state, board, slots, assignments):
    # An artificial preference for the first proposed card.
    return torch.where(assignments[..., 0] == 1, 1., -1.), None


class CalibrationTest(unittest.TestCase):
    def test_fit_never_uses_the_reporting_deals_even_if_interleaved(self):
        info = dict(seed='validation', games=5)
        rows = [row(3, 2), row(1, 1), row(0, 1), row(2, 2), row(0, 1), row(4, 2)]
        fitting, heldout = study.split(rows, info)
        self.assertEqual({r.game for r in fitting}, {'validation/0', 'validation/1'})
        self.assertEqual({r.game for r in heldout}, {'validation/2', 'validation/3', 'validation/4'})
        self.assertEqual(study.fit(scorer, fitting)['beta'], 1.)
        self.assertEqual(study.fit(scorer, heldout)['beta'], 0.)
        with self.assertRaisesRegex(ValueError, 'all registered'):
            study.split(rows[:-1], info)
        with self.assertRaisesRegex(ValueError, 'all registered'):
            study.split([*rows, row(5, 2)], info)

    def test_study_fits_once_on_first_half_and_locks_selection_for_all_zones(self):
        info = dict(seed='validation', games=4, digest='new', checkpoint='frozen', teacher_free=True,
                    version=2, proposals=2, reference='code', inconsistent=0)
        model = dict(training={**info, 'seed': 'train', 'digest': 'old'}, validation=info)
        rows = [row(0, 1), row(1, 1), row(2, 2), row(3, 2, age=2)]
        with patch.object(study, 'load_data', return_value=(rows, info)), \
                patch.object(study.Generative, 'restore') as restore, \
                patch.object(Path, 'read_bytes', return_value=json.dumps(model).encode()):
            restore.return_value.cpu.return_value = scorer
            result = study.study('scratch', Path(), Path())
        self.assertEqual(result['fit']['beta'], 1.)
        for zone in ('all', 'new_remote', 'older_remote'):
            score = result['heldout'][zone]['card']
            self.assertEqual(score['calibrated'], score['raw'])
            self.assertGreater(score['calibrated'], score['uniform'])
        with self.assertRaisesRegex(ValueError, 'ancestry'):
            study.validate(model, info, 'imitation')
        with self.assertRaisesRegex(ValueError, 'unverified'):
            study.validate(model, {**info, 'digest': 'replaced'}, 'scratch')
        with self.assertRaisesRegex(ValueError, 'separate seed'):
            study.validate({**model, 'training': info}, info, 'scratch')

    def test_truth_is_removed_before_scoring_and_duplicate_proposals_remain(self):
        rows = [replace(row(0, 3), assignments=np.array([[truth], [1], [1], [2]], np.int16))
                for truth in (3, 2)]
        expected = [[1, 1, 2]] * 2

        def inspect(state, board, slots, assignments):
            self.assertEqual(assignments.device.type, 'cpu')
            self.assertEqual(assignments[..., 0].tolist(), expected)
            return scorer(state, board, slots, assignments)

        first, second = study.scores(inspect, rows)
        np.testing.assert_array_equal(first[1], second[1])
        uniform = study.weights(first[1], np.array([0.]))[0]
        np.testing.assert_allclose(uniform, [1/3] * 3)

    def test_vectorized_losses_agree_with_multiset_reference(self):
        a = int(np.flatnonzero(AGENDA)[0])
        b, c = np.flatnonzero(~AGENDA)[1:3]
        values = np.array([[a, b, b], [b, b, c], [a, c, b], [a, a, b]])
        mass = study.weights(np.array([.5, -.3, .2]), study.GRID)
        expected = [marginal(values, p) for p in mass]
        np.testing.assert_allclose(np.stack(study.brier(values, mass), 1), expected)
        np.testing.assert_allclose(study.brier(values[:, ::-1], mass), np.array(expected).T)

    def test_intervals_use_game_differences_not_decision_count(self):
        metric = study.Means()
        metric.add('short', np.array([.5, 1., .3]))
        self.assertIsNone(study.paired(metric)['calibrated_uniform']['ci95'])
        for _ in range(100):
            metric.add('long', np.array([.1, .5, .5]))
        result = study.paired(metric)
        self.assertEqual((result['games'], result['observations']), (2, 101))
        diff = result['calibrated_uniform']
        self.assertAlmostEqual(diff['delta'], .1)
        np.testing.assert_allclose(diff['ci95'], [.1 - 1.96*.3, .1 + 1.96*.3])


if __name__ == '__main__':
    unittest.main()
