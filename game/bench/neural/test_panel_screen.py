"""Keep transfer selection blind to Hard and preserve paired cluster dependence."""
import sys
from pathlib import Path
import unittest
from unittest.mock import patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import panel_screen as screen


class PanelScreen(unittest.TestCase):
    def test_reversed_grids_can_prefer_different_methods(self):
        scores = {k: np.zeros((2, 2, 2, 4), dtype=int)
                  for k in ('parent', 'ordinary', 'first', 'second')}
        scores['parent'][:] = 1
        scores['first'][0, :, 0, 1] = 1
        scores['second'][0, :, :, 0] = 1
        scores['second'][1, :, 1, 1] = 1
        scores['ordinary'][1, 0, 0, 1] = 1
        self.assertEqual(screen.choose(scores, 0), {
            'first': dict(selection=2, other_transfer=[-1, 0], other_hard=[0, 0])})
        self.assertEqual(screen.choose(scores, 1), {
            'second': dict(selection=1, other_transfer=[0, 0], other_hard=[2, 2])})
        scores['ordinary'][1, 1, 0, 1] = 1
        self.assertEqual(set(screen.choose(scores, 1)), {'ordinary', 'second'})

    def test_shared_deals_and_inverted_contrasts_have_one_effective_test(self):
        x = np.array([1., -1., 0., -1., 0., 0., -1., 1.])
        one = screen.simultaneous({'first': x}, draws=2048)
        many = screen.simultaneous({'first': x, 'reverse': -x, 'same': x, 'tie': x*0}, draws=2048)
        self.assertAlmostEqual(one['critical'], many['critical'])
        contrasts = many['contrasts']
        self.assertEqual(contrasts['first'], contrasts['same'])
        np.testing.assert_allclose(contrasts['reverse']['band'], -np.array(contrasts['first']['band'][::-1]))
        self.assertEqual(contrasts['tie']['band'], [0., 0.])

    def test_replicated_family_cells_count_once_and_keep_runner_separate(self):
        keys = [('c', 'x'), ('c', 'y')]
        a = {k: np.zeros((2, 2, 4), dtype=int) for k in ('parent', 'ordinary', 'trial')}
        b = {k: v.copy() for k, v in a.items()}
        a['trial'][0, 1, 1:] = 1
        b['ordinary'][0, 1, 1:] = 1
        with patch.object(screen, 'grid', side_effect=[(keys, a), (keys, b)]):
            out = screen.report('example')
        self.assertEqual(out['pairs'], 2)
        key = 'trial/ordinary/runner_transfer'
        self.assertEqual(out['splits'][key], [.5, -.5])
        self.assertEqual(out['contrasts'][key]['band'], [0., 0.])
        self.assertEqual(out['contrasts']['trial/parent/runner_transfer']['delta'], .25)
        self.assertEqual(out['contrasts']['trial/parent/corp_transfer']['delta'], 0.)
        with patch.object(screen, 'grid', side_effect=[(keys, a), (keys[::-1], b)]):
            with self.assertRaisesRegex(ValueError, 'Unmatched'):
                screen.report('example')


if __name__ == '__main__':
    unittest.main()
