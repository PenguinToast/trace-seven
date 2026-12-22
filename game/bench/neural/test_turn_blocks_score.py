import unittest
from hashlib import sha256

import numpy as np

import turn_blocks_score as s


class CoordinationTest(unittest.TestCase):
    def test_one_winner_per_contrast_includes_both_orientations(self):
        cases = {'same': (.25, .5, 0), 'both': (.25, -.5, .5),
                 'opening': (-.25, 0, 0), 'follow': (-.25, 0, -.5)}
        rows = np.eye(len(s.b.ARMS))
        changes = s.effects(rows)
        for i, arm in enumerate(s.b.ARMS):
            self.assertEqual(tuple(changes[k][i] for k in ('within', 'across', 'boundary')),
                             cases.get(arm[:-1], (0,0,0)))
        np.testing.assert_array_equal(changes['growth'], [-1, 1]+[0]*8)
        self.assertRaises(ValueError, s.effects, rows[:, :-1])

    def test_reconstructs_assignment_and_rejects_reordered_actor_bytes(self):
        seed, index = 'independent', 37
        segments = [[0, 2], [1, 7], [2, 4], [4, 2], [5, 1], [7, 5]]
        for arm in s.b.ARMS:
            owner = []
            for turn, n in segments:
                a, b = s.b.roles(seed, index, arm, max(turn, 1))
                owner.extend([a]+[b]*(n-1))
            row = dict(arm=arm, index=index, segments=segments, tally={'late_rows':sum(owner)},
                       route=sha256(bytes(owner)).hexdigest())
            d = s.route(row, seed)
            self.assertEqual(d['within']+d['boundaries'], sum(i != j for i,j in zip(owner,owner[1:])))
            if len(set(owner)) == 2:
                row['route'] = sha256(bytes(owner[1:]+owner[:1])).hexdigest()
                self.assertRaises(ValueError, s.route, row, seed)

    def test_equal_margins_across_rivals_cannot_hide_a_missing_grid_effect(self):
        keys = [((f'c{i}',f'r{j}'), None) for i in range(12) for j in range(12)]
        x = np.zeros((144,4,3,10), dtype=np.int8)
        x[:, :2, :, 2:6] = 1  # keep a turn together on A only
        x[:, 2:, -1, 6:10] = 1  # opposite intervention on Hard in B
        out = s.analyze(x, keys)
        positive = out['transfer']['contrasts']['within']
        self.assertEqual(positive['pp'], 50)
        self.assertGreater(positive['paired95_pp'][0], 0)
        self.assertFalse(positive['supported'])
        self.assertEqual(out['hard']['contrasts']['within']['pp'], 0)
        self.assertEqual(out['all']['n_each'], 1728)
        self.assertRaises(ValueError, s.analyze, x[:-1], keys)


if __name__ == '__main__':
    unittest.main()
