import math
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rms_merge import diagonal, mix
from rms_results import contrast, screen
from scorecard import Deal


class Merging(unittest.TestCase):
    def test_diagonal_minimizes_local_quadratic_and_is_symmetric(self):
        def metric(v):
            data = torch.tensor(v, dtype=torch.float32)
            return diagonal(dict(step=torch.tensor(700000.), exp_avg=data, exp_avg_sq=data), 700000, 1e-8, (3,))
        a, b = metric([1, 0, 4]), metric([9, 0, 4])
        x, y = torch.tensor([8., 4., 3.]), torch.tensor([0., 0., -1.])
        mid, point = mix(x, y, a, b)
        self.assertTrue(torch.equal(mid, torch.tensor([4., 2., 1.])))
        self.assertTrue(torch.equal(point, torch.tensor([2., 2., 1.])))
        self.assertTrue(torch.equal(point, mix(y, x, b, a)[1]))
        self.assertTrue(torch.equal(point, mix(point, point, a, b)[1]))
        for v in ([-1, 0, 1], [math.inf, 0, 0], [math.nan, 1, 0]):
            with self.assertRaises(ValueError):
                metric(v)

    def test_paired_rivals_and_parent_components_count_each_opening_once(self):
        def games(bits):
            return [Deal((), (), (), {(r, 'hard'): 'runner' for r in ('medium', 'guarded')} |
                         {(r, 'net'): 'runner' if flag == '1' else 'corp' for r in ('medium', 'guarded')})
                    for flag in bits]
        def grid():
            return {name: games(bits) for name, bits in [('base', '0011'), ('fast', '0101'),
                    ('mean', '0010'), ('rms', '0111')]}
        groups = [grid(), grid()]
        report = contrast(groups, 'runner', ('medium', 'guarded'))
        self.assertEqual(report['games'], 16)
        self.assertEqual(report['hard_wins'], 16)
        self.assertEqual(report['rms']['mean']['net_by_grid'], [4, 4])
        self.assertEqual(report['rms']['mean']['pp'], 50)
        self.assertEqual(report['rms']['parent_mean']['pp'], 25)
        self.assertEqual(report['rms']['mean']['paired95_pp'],
                         contrast(groups, 'runner', ('medium',))['rms']['mean']['paired95_pp'])
        groups[0]['rms'][0].winners['medium', 'hard'] = 'corp'
        with self.assertRaises(ValueError):
            contrast(groups, 'runner', ('medium',))

    def test_selection_requires_replication_and_ignores_hard_delta(self):
        def row(net):
            return dict(rms=dict(mean=dict(pp=3, paired95_pp=[1, 5], net_by_grid=net),
                                 base=dict(pp=2), fast=dict(pp=1)), caps={'rms': 0})
        rows = {seat: {k: row([3, 3]) for k in ('transfer', 'medium', 'guarded', 'past', 'hard')}
                for seat in ('corp', 'runner')}
        rows['runner']['hard']['rms']['mean']['pp'] = -10
        self.assertTrue(screen(rows)['investigate'])
        rows['runner']['transfer']['rms']['mean']['net_by_grid'] = [6, 0]
        self.assertFalse(screen(rows)['investigate'])


if __name__ == '__main__':
    unittest.main()
