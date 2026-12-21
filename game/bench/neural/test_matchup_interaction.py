"""Focused safeguards for the E1133 historical pairing screen."""
from itertools import product
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import matchup_interaction as study


class TestInteraction(unittest.TestCase):
    def test_forward_holdout_excludes_both_identities(self):
        raw = np.array(list(product('abcdef', 'uvwxyz'))*2)
        assignments = [study.assignment(side)[0] for side in raw.T]
        visited = []
        for _, _, fit, held in study.splits(np.column_stack(assignments), 36):
            self.assertTrue(all(fit < 36))
            for side in raw.T:
                self.assertTrue(set(side[fit]).isdisjoint(side[held]))
            visited.extend(held.tolist())
        self.assertEqual(sorted(visited), list(range(36, 72)))

    def test_score_features_never_use_future_frequency(self):
        rng = np.random.default_rng(71)
        counts = rng.normal(size=(40, 20))
        earlier = np.arange(30)
        held = np.arange(40)
        pc = study.components(counts, earlier, held)
        counts[39] = 1.e6
        changed = study.components(counts, earlier, held)
        np.testing.assert_allclose(pc[:-1], changed[:-1])
        for old, new in zip(study.interactions(pc, pc, 30),
                            study.interactions(changed, changed, 30)):
            self.assertEqual(old.shape, (40, 256))
            np.testing.assert_allclose(old[:-1], new[:-1])

    def test_projection_removes_both_main_effects_and_controls(self):
        rng = np.random.default_rng(7)
        c, r, phase = np.array(list(product(range(7), range(6), range(3)))).T
        prediction = (c-3)*(r-2.5)
        controls = rng.random((2, len(c)))
        additive = c*.04-r*.03+phase*.002+.1*controls[0]-.2*controls[1]
        w, _ = study.balance(prediction+additive, [c, r, phase], controls)
        self.assertAlmostEqual(float(w @ additive), 0)
        self.assertAlmostEqual(float(w[w > 0].sum()), 1)
        self.assertGreater(float(w @ prediction), 0)
        for keys in (c, r, phase):
            np.testing.assert_allclose(np.bincount(keys, weights=w), 0, atol=1.e-9)
        with self.assertRaisesRegex(ValueError, 'pairing support'):
            study.balance(additive, [c, r, phase], controls)

    def test_later_replacements_allowed_only_after_exact_midpoint(self):
        markers = {'lane0/0000': 'abc', 'lane1/0000': 'def', 'lane0/0001': 'ghi'}
        window = dict(count=3, markers=markers)
        with patch.object(study, 'MID', 1), patch.object(study, 'PINS', {'x': study.digest(b'abcdef')}):
            study.verify_prefix(window, 'x')
            markers['lane0/0000'] = 'ghi'
            with self.assertRaisesRegex(ValueError, 'midpoint'):
                study.verify_prefix(window, 'x')

    def test_gate_needs_both_controls_directions_and_support(self):
        good = [dict(ess=[550, 610])]*2
        rounds = np.ones((2, 60, 3))
        self.assertTrue(study.judge(rounds, good)['pass_screen'])
        self.assertFalse(study.judge(rounds, [dict(ess=[499, 610]), good[0]])['pass_screen'])
        for i in range(3):
            trial = rounds.copy()
            trial[1, :, i] = -.1
            self.assertFalse(study.judge(trial, good)['pass_screen'])
        rounds[:, 0, 1] = -45
        self.assertFalse(study.judge(rounds, good)['pass_screen'])


if __name__ == '__main__':
    unittest.main()
