"""E1122 tests for actor-only smoothing and paired registration controls."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import median_transfer as study


def reference(v, result):
    """Reconstruct the complete .8 return independently for each start."""
    scores = []
    for i in range(len(v)):
        scores.append(sum(.8**(k-i-1)*.2*v[k] for k in range(i+1, len(v)))
                      +.8**(len(v)-1-i)*result)
    return np.array(scores)


class MedianStudy(unittest.TestCase):
    def test_only_interior_bootstraps_change_no_baseline_or_terminal_leakage(self):
        v = np.array([-.25, .8, -.05, .01, -.5, -.6, .7])
        filtered = v.copy()
        filtered[1:-1] = [np.median(v[j-1:j+2]) for j in range(1, len(v)-1)]
        for result in (-1, 1):
            delta = reference(filtered, result)-reference(v, result)
            np.testing.assert_allclose(study.correction(v), delta, rtol=1e-10, atol=1e-12)
        self.assertEqual(study.correction(v)[-2:].tolist(), [0., 0.])
        for monotone in ([], [.7], [.3, -.1], [.6, .5, .5, .2, -.3], [-.3, 0, .5, .9]):
            np.testing.assert_array_equal(study.correction(monotone), np.zeros(len(monotone)))
        with self.assertRaises(ValueError):
            study.correction([0., float('nan')])

    def test_unchanged_corp_and_returns_scale_uses_only_sampled_fit_rows(self):
        def sequence(side):
            v = np.linspace(-.4, .4, 38)
            v[16], v[17] = .9, -.9
            return SimpleNamespace(rows=[(1, 1 if i == 17 else 2, 0, 0, side) for i in range(len(v))],
                                   advantages=np.ones(len(v), np.float32), returns=v.copy(),
                                   behavior=[(0., x, None) for x in v])
        corp, runner = sequence(0), sequence(1)
        runner.advantages[33] = 5000.
        original = runner.advantages.copy()
        batches = [[(corp, 0), (runner, 16)], [(runner, 0)]]
        trials, info = study.arms(batches)
        self.assertEqual(info['rows'], 31)
        self.assertIs(trials['ordinary'], batches)
        norms = []
        for k in ('median', 'scale'):
            self.assertIs(trials[k][0][0][0], corp)
            trial = trials[k][0][1][0]
            self.assertIs(trial, trials[k][1][0][0])
            self.assertIs(trial.returns, runner.returns)
            self.assertIs(trial.behavior, runner.behavior)
            self.assertEqual(trial.advantages[17], original[17])
            self.assertNotEqual(trial.advantages[15], original[15])
            norms.append(np.linalg.norm(np.delete(trial.advantages[:32], 17)))
        self.assertAlmostEqual(*norms, places=5)
        np.testing.assert_array_equal(runner.advantages, original)
        with self.assertRaises(ValueError):
            study.arms(batches+batches)

    def test_indirect_registration_links_and_joint_resampling(self):
        decks = [dict(side='corp' if i%2 == 0 else 'runner', identity=f'ID{i}', cards={'one': 1})
                 for i in range(6)]
        decks.append(dict(decks[2], name='cosmetic name'))
        doc = dict(decks=decks, registrations=[[]]*16+[[[0, 1], [6, 3], [2, 1], [4, 5]]])
        groups = study.groups(doc, range(4))
        self.assertEqual(len(set(groups[:3])), 1)
        self.assertNotEqual(groups[0], groups[3])
        entries = {0: [2, 2., 4., 6., 8.], 1: [1, 2., 1., 1., 1.]}
        rows = study.pooled(entries)
        self.assertEqual(rows['score'], [4/3, 5/3, 7/3, 3.])
        self.assertEqual(rows['interval'], [[1., 1., 1., 1.], [2., 2., 3., 4.]])

    def test_previously_seen_lists_not_just_pairs_are_excluded(self):
        decks = [dict(side=('corp', 'runner')[i%2], identity=str(i), cards={str(i): 1}) for i in range(860)]
        pairs = [[i, i+1] for i in range(0, len(decks), 2)]
        decks[256] = dict(decks[2], name='seen only in E1015')
        decks[261] = dict(decks[601], name='seen only in E1063')
        selected = study.sample(dict(decks=decks, registrations=[[]]*16+[pairs]))
        self.assertNotIn(128, selected)
        self.assertNotIn(130, selected)
        self.assertIn(131, selected)
        self.assertTrue(all(i >= 128 and i%3 for i in selected))


if __name__ == '__main__':
    unittest.main()
