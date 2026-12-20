"""E865. Physical registration holdout, ridge fit and paired test scoring."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import matchup_transfer as probe


def grid():
    def deck(side, i, j):
        return dict(identity=f'{side}{i%3}', format='standard' if j < 48 else 'open',
                    cards={side+str(k): 1+(i >> k & 1) for k in range(6)})
    return [[[deck('c', r*8+j//16, j), deck('r', j%16, j)] for j in range(128)] for r in range(5)]


class Transfer(unittest.TestCase):
    def test_both_physical_lists_absent_even_across_formats(self):
        with patch.multiple(probe, ORDINARY=128, STANDARD=48, TRAIN=3, TEST=2):
            pairs = grid()
            keys = probe._grid(pairs)
            held = set()
            for fit, hold in probe._split(keys, 384):
                known = {d for i in fit for d in keys[i]}
                self.assertTrue(all(i < 384 for i in fit))
                self.assertTrue(all(i >= 384 and known.isdisjoint(keys[i]) for i in hold))
                self.assertTrue(held.isdisjoint(hold))
                held.update(hold)
            self.assertEqual(held, {i for i in range(384, 640)
                                    if probe.fold(keys[i][0]) == probe.fold(keys[i][1])})
            pairs[-1][-1] = [dict(d, format='open', cards=dict(reversed(list(d['cards'].items()))))
                             for d in pairs[0][0]]
            with self.assertRaises(ValueError):
                probe._grid(pairs)

    def test_aggregated_ridge_equals_explicit_two_lane_regression(self):
        rng = np.random.default_rng(865)
        y = rng.integers(2, size=(48, 2, 2))
        p = rng.uniform(.1, .9, (48, 2, 2, 2))
        test = rng.uniform(.1, .9, (9, 2, 2, 2))
        design = np.column_stack((np.ones(57), np.arange(57) % 2, rng.normal(size=(57, 12))))
        x, query = design[:48], design[48:]
        ends = [2, 4, 10, 14]
        penalty = np.repeat([0., 20., 1000., 100.], [2, 2, 6, 4])
        result = probe._predict(x, query, ends, penalty, y, p, test)
        for origin in range(2):
            for seat in range(2):
                prior = p[:, origin, :, seat].ravel()
                target = test[:, 1-origin, :, seat].ravel()
                for j, end in enumerate(ends, 1):
                    features = np.column_stack((prior, x[:, :end].repeat(2, axis=0)))
                    regularized = np.vstack((features, np.diag(np.sqrt(np.r_[0., penalty[:end]]))))
                    residual = np.r_[y[:, origin].ravel()-prior, np.zeros(end+1)]
                    beta = np.linalg.lstsq(regularized, residual, rcond=None)[0]
                    adjustment = np.column_stack((target, query[:, :end].repeat(2, axis=0))) @ beta
                    np.testing.assert_allclose(result[:, origin, :, seat, j].ravel(),
                                               (target+adjustment).clip(0, 1), atol=1e-12)

    def test_opposite_origin_only_and_pair_weighted_score(self):
        with patch.multiple(probe, ORDINARY=128, STANDARD=48, TRAIN=3, TEST=2):
            rng = np.random.default_rng(866)
            y = rng.integers(2, size=(5, 128, 4))
            p = rng.uniform(.1, .9, (5, 128, 4, 2))
            pairs = grid()
            result = probe.summarize(y, p, pairs)
            self.assertEqual(result['all']['games'], 2*128*4)
            held = [i for i, (c, r) in enumerate(probe._grid(pairs)[384:])
                    if probe.fold(c) == probe.fold(r)]
            errors = (y[3:, :, 2:] - p[3:, :, 2:, 1])**2
            actual = result['unseen']['runner']['a_to_b']['brier']['raw']
            self.assertAlmostEqual(actual, errors.reshape(-1, 2)[held].mean())
            same = probe.summarize(y, p, pairs, own=True)
            self.assertAlmostEqual(actual, same['unseen']['runner']['b_to_b']['brier']['raw'])
            y[3:, :, :2] = 1-y[3:, :, :2]
            p[3:, :, :2] = 1-p[3:, :, :2]
            changed = probe.summarize(y, p, pairs)
            own = probe.summarize(y, p, pairs, own=True)
            for group in ('all', 'unseen'):
                for seat in ('corp', 'runner'):
                    self.assertEqual(result[group][seat]['a_to_b'], changed[group][seat]['a_to_b'])
                    self.assertEqual(same[group][seat]['b_to_b'], own[group][seat]['b_to_b'])


if __name__ == '__main__':
    unittest.main()
