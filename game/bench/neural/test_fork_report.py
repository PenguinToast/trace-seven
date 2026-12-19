"""Check binary root selection and cross-draw forecast scoring with small deterministic games."""
from hashlib import sha256
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fork_report as report


class ForkReport(unittest.TestCase):
    def test_first_binary_after_skip_and_only_same_seat_voluntary_future(self):
        # Runner's first voluntary decision is skipped. A singleton, Corp's
        # binary, and a later wide Runner menu cannot be the root.
        menus = [(1, 2), (1, 1), (0, 2), (1, 3), (1, 2), (0, 2), (1, 1), (1, 4)]
        original = [1, 0, 1, 2, 0, 1, 0, 2]
        chosen = [1, 0, 1, 2, 1, 0, 0, 1]
        track = report.Track('runner', 1, original, chosen, 1)
        prefix = sha256()
        for i, (seat, menu) in enumerate(menus):
            wire = report.HEADER.pack(1, menu, -1, 0, seat)
            track.step(wire)
            if i <= 4:
                prefix.update(len(wire).to_bytes(4, 'little')+wire)
            if i < 4:
                prefix.update(original[i].to_bytes(4, 'little'))
        root = dict(index=4, seat='runner', skip=1, ordinal=3, prefix=prefix.hexdigest(),
                    p=.4, v=.3, future=[-.6])
        track.finish(root)
        for change in (dict(ordinal=2), dict(seat='corp'), dict(skip=0), dict(prefix='f'*64),
                       dict(future=[]), dict(future=[.5, .3]), dict(v=float('nan')), dict(p=-.01)):
            with self.subTest(change=change), self.assertRaises(ValueError):
                track.finish(root | change)

    def test_invalid_prefix_root_choice_and_terminal(self):
        data = report.HEADER.pack(1, 2, -1, 0, 1)
        with self.assertRaisesRegex(ValueError, 'before fork'):
            report.Track('runner', 4, [1], [0], 0).step(data)
        with self.assertRaisesRegex(ValueError, 'intervention'):
            report.Track('runner', 0, [1], [1], 0).step(data)
        short = report.Track('runner', 2, [1], [1], 0)
        short.step(data)
        short.finish(None)
        with self.assertRaisesRegex(ValueError, 'Spurious'):
            short.finish(dict(index=0))
        audit = dict(deal=0, winner='corp', steps=2, passes=1, digest='0'*64)
        report.validate(audit, [0], 0)
        for change in (dict(deal=1), dict(winner=None), dict(steps=3), dict(passes=False)):
            with self.assertRaises(ValueError):
                report.validate(audit | change, [0], 0)

    def test_opposite_draw_target_prevents_counting_same_outcome_twice(self):
        # First deal has opposite effects, second has a stable unit effect,
        # third has one draw with no effect. Forecasts copy their OWN draw.
        wins = np.array([[[0., 1.], [1., 0.]], [[0., 1.], [0., 1.]], [[1., 1.], [0., 1.]]])
        mse, diff = report.contrast(wins, 2*wins-1)
        np.testing.assert_allclose(mse, [4., 0., 1.])
        np.testing.assert_allclose(diff, [3., -1., .5])

    def test_padding_starts_after_last_forecast_and_deals_remain_paired(self):
        rows = [dict(wins=[0, 1, 1, 0], future=[[0.]]*4, skip=4, lane=0, p=.7),
                dict(wins=[1, 1, 0, 0], future=[[0.], [0.], [0., 1.], [0.]], skip=16, lane=1, p=.3)]
        stats = report.score(rows, np.random.default_rng(581))
        self.assertEqual(stats['by_lane'], [1, 1])
        self.assertEqual(stats['shared_flip']['mean'], .5)
        self.assertEqual(stats['independent_flip']['mean'], .5)
        self.assertEqual(stats['terminal_product']['mean'], -.5)
        self.assertEqual(stats['policy_margin']['mean'], 0.)
        self.assertEqual(stats['lags']['1']['ranked_margin']['mean'], 0.)
        self.assertEqual(stats['lags']['8']['ranked_margin']['mean'], -.5)
        self.assertEqual(stats['lags']['1']['padding_rate'], 0.)
        self.assertEqual(stats['lags']['1']['mse_minus_zero']['paired95'], [0., 0.])
        self.assertEqual(stats['lags']['2']['padded'], 7)
        self.assertEqual(stats['lags']['8']['padding_rate'], 1.)
        self.assertEqual(stats['lags']['8']['mse_minus_zero']['paired95'], [0., 3.])


if __name__ == '__main__':
    unittest.main()
