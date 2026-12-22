"""Ensure alternate-list discovery cannot see the evaluated registration."""
import unittest
from unittest.mock import patch

import numpy as np

import variant_repeat as repeat
import variant_transfer as study


class Variants(unittest.TestCase):
    def test_predict_only_from_complementary_opponents(self):
        i, j = np.indices((12, 12)).reshape(2, -1)
        family = [study.transfer.indicators(a, 12) for a in (i, j)]
        deck = [study.transfer.indicators(k, 24) for k in (2*i+(j < 6), 2*j+(i < 6))]
        basis = family, deck, None
        x = i.astype(float) + 10*j
        for axis, a in enumerate((i, 10*j)):
            value = study.alternate(x, basis, axis)
            np.testing.assert_allclose(value, (a-a.mean())*12/11)
            # Replace every single source outcome in the six opposing
            # families seen with cell zero's list, for every focal family.
            changed = x.copy()
            changed[(j if axis == 0 else i) < 6] += np.arange(72)
            self.assertAlmostEqual(study.alternate(changed, basis, axis)[0], value[0])
            changed[143] += 66
            self.assertAlmostEqual(study.alternate(changed, basis, axis)[0], value[0]-1)

    def test_two_identical_rankings_have_zero_paired_difference(self):
        rng = np.random.default_rng(1445)
        a = rng.normal(size=144)
        sides = ('corp', 'runner')
        scores = {seat: (a, 13*a+6) for seat in sides}
        held = {seat: dict(transfer_gap=a, hard_gap=rng.normal(size=144)) for seat in sides}
        draws = rng.multinomial(144, np.full(144, 1/144), size=8000)/144
        result = study.compare(scores, held, draws)
        for k, v in result['effects'].items():
            if 'minus' in k:
                np.testing.assert_allclose([v['pp'], *v['family95']], 0, atol=1e-10)
                self.assertAlmostEqual(v['simultaneous95'][1], result['width'])

    def test_exactly_matched_reference_gives_zero_gap_on_every_draw(self):
        panels = np.zeros((3, 4, 144, 2, 4), dtype=np.int8)
        panels[:, :2, ::3] = 1
        panels[:, 2:, ::2] = 1
        # All learners and their same-seat controls agree in every
        # physical cell even though overall win rates vary by family.
        keys = [((i, j), None) for i in range(12) for j in range(12)]
        with patch.object(study.transfer, 'families', return_value=keys), patch.object(study.transfer, 'design'):
            report = repeat.strength({'runner': panels})['runner']['hard']
        self.assertGreater(report['win']['family95'][1], report['win']['family95'][0])
        for label in ('paired95', 'family95'):
            np.testing.assert_array_equal(report['vs_control'][label], 0)

    def test_same_seat_reference_is_counted_once_per_shuffle(self):
        panels = np.zeros((3, 4, 144, 2, 4), dtype=np.int8)
        panels[0, ::2, :, 0, 0] = 1
        panels[1, :, :, 1, :] = 1
        outcomes, counts = repeat.endpoint(panels)
        self.assertEqual(counts['hard']['wins'], [288, 0, 0])
        self.assertEqual(counts['hard']['controls'], [0, 288, 0])
        self.assertEqual(counts['transfer']['controls'], [0, 864, 0])
        np.testing.assert_allclose(outcomes['hard_gap'], 100/6)
        panels[1, 0, :, 1, 0] = 0
        self.assertRaises(ValueError, repeat.endpoint, panels)


if __name__ == '__main__':
    unittest.main()
