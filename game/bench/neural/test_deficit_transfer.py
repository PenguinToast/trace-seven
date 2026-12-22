"""Respect discovery boundaries, physical list rotations and paired effects."""
import unittest

import numpy as np

import deficit_planning as planning
import deficit_transfer as study


class Transfer(unittest.TestCase):
    def test_no_discovery_on_hard_or_later_comparisons(self):
        t = np.zeros((10, 4, 3, 144, 2, 4), dtype=np.int8)
        t[:5, :2, :, :, 1, 1:] = 1
        gap, original = study.scores(t)
        np.testing.assert_array_equal(gap, 50)
        t[:5, :, :, :, 1, 0] = 1
        t[5:, :, -1, :, 0, :] = 1
        held, outcomes = study.scores(t)
        np.testing.assert_array_equal(gap, held)
        np.testing.assert_array_equal(outcomes['transfer_mean_gain'], 100)
        np.testing.assert_array_equal(original['hard_mean_gain'], 0)
        np.testing.assert_allclose(outcomes['hard_gap'], -100/3)
        t[5, 0, :, 0, 1, 2] = 1
        with self.assertRaisesRegex(ValueError, 'Controls'):
            study.scores(t)

    def test_families_swap_but_list_and_pair_components_do_not(self):
        # Two list variants per family. Use disjoint groups of six
        # opposing families for each, as on the real grid.
        i, j = np.indices((12, 12)).reshape(2, -1)
        family = [study.indicators(a, 12) for a in (i, j)]
        deck = [study.indicators(k, 24) for k in (2*i+(j < 6), 2*j+(i < 6))]
        u, s, _ = np.linalg.svd(np.column_stack(deck), full_matrices=False)
        basis = family, deck, u[:, s > 1e-8]
        extra = (-1.)**i * np.where(j < 6, 1, -1)
        interaction = (-1.)**(i+j)
        gap = i+2*j+extra+interaction
        a, b = [study.split(gap, seat, basis) for seat in ('corp', 'runner')]
        np.testing.assert_allclose(a['own'], i-5.5)
        np.testing.assert_allclose(b['own'], 2*(j-5.5))
        np.testing.assert_array_equal(a['own'], b['opposing'])
        for row in (a, b):
            np.testing.assert_allclose(row['variants'], extra)
            np.testing.assert_allclose(row['pairing'], interaction)
        np.testing.assert_allclose(a['own_given_opposing'], b['opposing_given_own'])
        np.testing.assert_allclose(study.split(j.astype(float), 'corp', basis)['own_given_opposing'],
                                   0, atol=1e-10)

    def test_family_resampling_refits_intercept_at_original_scale(self):
        x = np.arange(144.)
        w = np.ones((3, 144))
        w[1, :91] = 0
        w[2, 70:] = 0
        out = study.slopes(x, {'y': 2*x+10}, w/w.sum(1, keepdims=True))
        np.testing.assert_allclose(out['estimates']['y'], 2*x.std())
        self.assertRaises(ValueError, study.slopes, x, {'y': x}, np.eye(144))

    def test_switches_never_change_matched_learning_gain(self):
        a = np.zeros((144, 4, 3, 10), dtype=np.int8)
        b = np.zeros((144, 4, 3, 8), dtype=np.int8)
        a[:, :, -1, 0] = 1
        b[:, :, :2, 4:] = 1
        v = planning.contrasts(a, b)
        np.testing.assert_array_equal(v['field_growth'], 50)
        np.testing.assert_array_equal(v['field_parts_first'], 100)
        np.testing.assert_array_equal(v['field_parts_later'], 0)
        np.testing.assert_array_equal(v['hard_growth'], -50)
        a[..., 2:] = 1
        b[..., 1:-1] = 1
        v = planning.contrasts(a, b)
        np.testing.assert_array_equal(v['field_growth'], 50)
        np.testing.assert_array_equal(v['hard_growth'], -50)


if __name__ == '__main__':
    unittest.main()
