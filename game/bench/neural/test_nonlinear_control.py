"""E801. Exact correction identity and out-of-sample fitting boundaries."""
from itertools import product
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import nonlinear_control as control


class NonlinearControl(unittest.TestCase):
    def test_exact_energy_with_action_dependent_second_menu(self):
        # Enumerate all actual choices, then independent draws on those menus.
        # The later state, legal choices, credit and Q all depend on the first move.
        predicted = np.zeros(3)
        actual = np.zeros(3)
        for i, j, u, v in product(range(2), repeat=4):
            p = np.array([[.75, .25], [.3, .7] if i == 0 else [.6, .4]])
            q = np.array([[1., -2.], [.3, .5] if i == 0 else [-1.2, .1]])
            x = np.array([[[1., .5], [-1., .2]], [[.5, .6], [i-.5, 1.]]])
            x -= (p[:, :, None]*x).sum(1, keepdims=True)
            a, b = ([0, 1], [i, j]), ([0, 1], [u, v])
            y = np.array([j-.5*i, i+j-.2])
            chance = p[a].prod()*p[b].prod()
            g = y @ x[a]
            d = q[a] @ x[a] - np.einsum('ta,ta,taw->w', p, q, x)
            actual += chance * np.array([g @ g, g @ d, d @ d])
            predicted += chance * control.moments(np.array([2]), x[a], x[b], y, q[a], q[b])[0, :3]
        np.testing.assert_allclose(predicted, actual, rtol=1.e-12, atol=1.e-14)

    def test_folds_keep_registration_together(self):
        keys, folds = control.assignments()
        self.assertEqual(len(set(keys)), len(folds))
        roles = np.tile(folds, len(control.PINS)*2)
        for k in range(control.FOLDS):
            masks = control.split(roles, k)
            self.assertTrue(np.all(sum(masks) == 1))
            for mask, lane in zip(masks[1:], [(k+1) % 2, k % 2], strict=True):
                self.assertTrue(np.isin(keys[mask[:len(keys)]], control.reply.games(lane)).all())
            for mask, expected in zip(masks, [72, 18, 18], strict=True):
                repeated = mask.reshape(-1, len(keys))
                self.assertEqual(repeated[0].sum(), expected)
                self.assertTrue((repeated == repeated[0]).all())

    def test_future_labels_cannot_change_held_out_predictions(self):
        rng = np.random.default_rng(801)
        rows = {k: rng.normal(size=(20, 5)) for k in ('chosen', 'draw', 'context')}
        train = np.arange(20) < 14
        rows['credit'] = rng.normal(size=20)
        original = control.predict(rows, train, 123)
        rows['credit'][~train] = np.nan
        rows['chosen'][~train], rows['draw'][~train] = rows['draw'][~train], rows['chosen'][~train]
        swapped = control.predict(rows, train, 123)
        for key in original:
            self.assertTrue(np.isfinite(original[key]).all())
            np.testing.assert_array_equal(original[key], swapped[key][::-1])


if __name__ == '__main__':
    unittest.main()
