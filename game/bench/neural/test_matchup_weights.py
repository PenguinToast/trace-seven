"""E1154. Verify balance, seat exposure and the forward comparison."""
from itertools import product
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import matchup_weights as study


class WeightTest(unittest.TestCase):
    def test_large_edges_do_not_override_deck_marginals(self):
        c, r, fmt = np.array(list(product(range(8), range(9), range(3)))).T
        controls = np.random.default_rng(1154).random((2, len(c)))
        interaction = (c-3.5)*(r-4)
        interaction[0] *= 30
        confound = 3*c-4*r+fmt+controls[0]-.3*controls[1]
        delta, x, _ = study.bounded(interaction+confound, [c, r, fmt], controls)
        clean = study.bounded(interaction, [c, r, fmt], controls)[0]
        self.assertGreater(delta @ interaction, 0)
        self.assertLessEqual(np.max(abs(delta)), .5000001)
        np.testing.assert_allclose(delta, clean, atol=1.e-8)
        np.testing.assert_allclose(x.T @ delta, 0, atol=1.e-8)
        with self.assertRaisesRegex(ValueError, 'support'):
            study.bounded(confound, [c, r, fmt], controls)

    def test_physical_aliases_share_constraints(self):
        deck = dict(side='runner', identity='i', cards={'b': 2, 'a': 1}, format='open')
        alias = dict(deck, cards={'a': 1, 'b': 2}, format='standard', name='alias')
        c, r, changed = study.lists([deck, alias, dict(alias, cards={'a': 1, 'b': 1})])
        self.assertEqual(c, r)
        self.assertNotEqual(c, changed)

    def test_effect_is_paired_across_devices_and_checked_by_format(self):
        base = np.ones((40, 432), dtype='<f4')
        base[:, [0, 161]] = 1.5
        base[:, [1, 162]] = .5
        labels = (base[:, :430].ravel() > 1).astype(float)
        forward = study.estimate(base, np.stack([labels]*2))
        self.assertTrue(forward['passes'])
        self.assertAlmostEqual(forward['balanced_gap_pp'], 100)
        self.assertAlmostEqual(forward['loss_pp'], 100/430)
        self.assertFalse(study.estimate(base, np.stack([labels, 1-labels]))['passes'])
        labels.reshape(40, 430)[:, 161] = 0
        self.assertFalse(study.estimate(base, np.stack([labels]*2))['passes'])
        base[:, 431] = .75
        with self.assertRaisesRegex(ValueError, 'Invalid comparison'):
            study.estimate(base, np.stack([labels]*2))

    def test_no_pair_can_be_in_fit_and_holdout(self):
        decks = [dict(side=seat, identity=seat, cards={'a': 1}) for seat in ('corp', 'runner')]
        future = [{**d, 'name': 'alias'} for d in decks]
        test = np.tile([0, 1], (study.BLOCK, 1))
        train = np.tile(test, (3, 1))
        with self.assertRaisesRegex(ValueError, 'Reused physical'):
            study.signals((decks, train, np.zeros((2, len(train)))), (future, test))


if __name__ == '__main__':
    unittest.main()
