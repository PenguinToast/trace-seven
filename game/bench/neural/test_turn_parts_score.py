from hashlib import sha256
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_parts_score as score


class Attribution(unittest.TestCase):
    def test_pure_later_and_nonmain_can_pull_in_opposite_directions(self):
        x = np.array([list(map(int, k)) for k in score.study.ARMS])
        values = score.effects(np.stack((x[:, 1], 1-x[:, 2])))
        np.testing.assert_allclose(values['later_minus_first'], [1, 0])
        np.testing.assert_allclose(values['other'], [0, -1])
        np.testing.assert_allclose(values['growth'], [1, -1])
        np.testing.assert_allclose(values['main_interaction'], [0, 0])

    def test_two_and_three_way_coordination_share_the_gain(self):
        scores = score.effects(np.array([[0,0,0,0,0,0,1,1], [0,0,0,0,0,0,0,1]]))
        for k in ('first', 'later'):
            np.testing.assert_allclose(scores[k], [.5, 1/3])
        np.testing.assert_allclose(scores['other'], [0, 1/3])
        np.testing.assert_allclose(scores['main_interaction'], [1, .5])
        np.testing.assert_allclose(scores['later_minus_first'], [0, 0])

    def test_overlapping_rescues_and_losses_keep_unchanged_games_in_denominator(self):
        # Two origins each rescue the same game under both earlier main roles.
        x = np.zeros((2, 4, 1, 8), dtype=np.int8)
        x[0, :2, 0, [3, 5]] = 1
        x[1, :3, 0, 7] = 1
        x[1, :3, 0, 5] = 1
        weights = np.array([[1,0],[.5,.5],[0,1]])
        data = score.swaps(x, (weights, weights))
        self.assertEqual((data['games'], data['late_wins'], data['any_rescue'], data['any_loss']),
                         (8, 3, 2, 3))
        a,b,c = [data['replacements'][k] for k in score.PHASES]
        self.assertEqual((a['mask'], a['rescued'], a['lost'], a['net_pp']), ('011', 2, 3, -12.5))
        self.assertEqual((b['mask'], b['rescued'], b['lost'], b['net_pp']), ('101', 2, 0, 25))
        self.assertEqual((c['mask'], c['rescued'], c['lost'], c['net_pp']), ('110', 0, 3, -37.5))

    def test_wrong_assignment_with_same_observation_counts(self):
        row = dict(steps=12, arm='101', phases='30122',
                   tally=dict(forced=1, first=1, later=1, other=2, late_rows=3),
                   route=sha256(bytes([0,1,0,1,1])).hexdigest())
        self.assertEqual(score.exposure(row)['late'], 3)
        with self.assertRaisesRegex(ValueError, 'Wrong controller'):
            score.exposure(dict(row, phases='31022'))


if __name__ == '__main__':
    unittest.main()
