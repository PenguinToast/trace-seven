"""Synthetic factorial effects on a full paired registration cross."""
import unittest
from unittest.mock import patch

import numpy as np

import list_effects as study


KEYS = [((i, j), None) for i in range(12) for j in range(12)]


class ListEffects(unittest.TestCase):
    def test_visibility_synergy_anonymous_control_and_learner_order(self):
        x = np.zeros((144, 4, 4, 5), dtype=np.uint8)
        x[:, :, :3, 0] = 1
        x[:, 0, :3, 4] = 1
        x[:, :, 3, [0, 2]] = 1
        result = study.analyze(x, KEYS)
        field = result['transfer']
        self.assertEqual(field['n_each'], 1728)
        self.assertEqual(field['wins']['anonymous'], 432)
        effects = field['effects']
        self.assertEqual(effects['interaction']['pp'], 100)
        self.assertEqual(effects['open_minus_anonymous']['by_learner'], [0, 100, 100, 100])
        for key in ('own', 'opposing'):
            np.testing.assert_allclose(effects[key]['paired95'], 50)
            np.testing.assert_allclose(effects[key]['family95'], 50)
        hard = result['hard']['effects']
        self.assertEqual(hard['own_minus_opposing']['pp'], -100)
        self.assertEqual(hard['open_minus_neither']['pp'], 100)
        self.assertEqual(hard['interaction']['pp'], 0)

    def test_slopes_use_corresponding_scores_and_original_scale(self):
        i, j = np.indices((12, 12)).reshape(2, -1)
        own = (i+j) % 2
        opposing = (i+j//2) % 2
        x = np.zeros((144, 4, 4, 5), dtype=bool)
        x[:, :, :3, 0] = x[:, :, :3, 1] = own[:, None, None]
        x[:, :, 3, 0] = x[:, :, 3, 2] = (1-opposing)[:, None]
        with patch.object(study.transfer, 'design'):
            result = study.analyze(x, KEYS, (2+own*10, opposing))
        for field, key, target in [('transfer', 'own', 50), ('hard', 'opposing', -50)]:
            value = result[field]['slopes'][key]
            np.testing.assert_allclose([value['pp'], *value['paired95'], *value['family95']], target)

    def test_reject_missing_arm_invalid_outcome_and_wrong_order(self):
        x = np.zeros((144, 4, 4, 5), dtype=int)
        self.assertRaises(ValueError, study.analyze, x[..., :-1], KEYS)
        self.assertRaises(ValueError, study.analyze, x, KEYS[::-1])
        x[-1, -1, -1, -1] = -1
        self.assertRaises(ValueError, study.analyze, x, KEYS)


if __name__ == '__main__':
    unittest.main()
