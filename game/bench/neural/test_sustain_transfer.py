"""E1179. Verify cross-grid scoring, weighting and pairing guards."""
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sustain_transfer as trial


KEYS = [((a, b), None) for a in range(12) for b in range(12)]
WEIGHTS = np.full((4, 144), 1/144)


def table():
    out = np.zeros((4, 2, 144, 2, 4), dtype=np.int32)
    v = np.tile([1, -1, 0], 48)
    hard = np.stack((v, -v, v, -v))
    out[:, 0, :, 0, 0] = hard < 0
    out[:, 1, :, 0, 0] = hard > 0
    # Two of three transfer rivals move against Hard within each lane.
    for j in (1, 3):
        out[:, 0, :, 0, j] = hard > 0
        out[:, 1, :, 0, j] = hard < 0
    return out


def score(x):
    return trial.assess(KEYS, x, (WEIGHTS, WEIGHTS))


class Transfer(unittest.TestCase):
    def test_same_opening_is_separate_from_opposite_grid_same_rate(self):
        data = score(table())
        json.dumps(data, allow_nan=False)
        self.assertEqual(data['transfer']['groups']['gained']['openings'], [48]*4)
        self.assertEqual(data['transfer']['groups']['lost']['openings'], [48]*4)
        self.assertEqual(data['transfer']['groups']['unchanged']['openings'], [48]*4)
        self.assertAlmostEqual(data['transfer']['pp'], 400/3)
        self.assertAlmostEqual(data['same_opening_transfer']['pp'], -400/3)
        self.assertAlmostEqual(data['peer_minus_same']['pp'], 800/3)
        self.assertEqual(data['other_grid']['guarded']['pp'], 0.)
        self.assertEqual(data['other_grid']['hard']['pp'], -200.)
        self.assertTrue(data['recurrence'])

    def test_unequal_flip_counts_cannot_reweight_donors(self):
        x = table()
        x[0, :, :36, 0, 0] = 0
        x[3, :, :, 0, 1:] = 0
        result = score(x)['transfer']
        self.assertEqual(result['groups']['gained']['openings'], [36, 48, 48, 48])
        self.assertEqual(result['by_donor_pp'][0], 0.)
        self.assertAlmostEqual(result['pp'], 100.)
        self.assertAlmostEqual(result['by_source_grid_pp'][0], 200/3)

    def test_empty_stratum_suppresses_interval_without_dropping_draws(self):
        bad = WEIGHTS.copy()
        bad[1] = 0.
        bad[1, 0] = 1.
        data = trial.assess(KEYS, table(), (bad, bad))
        self.assertEqual(data['transfer']['empty_crossed_draws'], 1)
        self.assertIsNone(data['transfer']['paired95_pp'])
        self.assertIsNone(data['transfer']['crossed95_pp'])
        self.assertFalse(data['recurrence'])

    def test_invalid_control_identity_and_peer_map_fail(self):
        for pos in [(1, 0), (0, 1)]:
            x = table()
            x[pos[0], pos[1], 0, 1, 0] = 1
            with self.assertRaisesRegex(ValueError, 'controls'):
                score(x)
        with self.assertRaisesRegex(ValueError, 'panel'):
            score(table()[:, :, :-1])
        field = SimpleNamespace(rule=SimpleNamespace(SEEDS=('a', 'b'),
                                rate=lambda name, i: 3e-6 if (name == 'a') != bool(i) else 6e-6))
        with patch.object(trial, 'PEERS', (2, 3, 0, 1)), self.assertRaisesRegex(ValueError, 'rates'):
            trial.layout(field, dict(a={}, b={}))

    def test_repeated_checkpoint_or_changed_pairing_fails_before_scoring(self):
        field = SimpleNamespace(plan=SimpleNamespace(PAST_SHA='frozen'),
                                rule=SimpleNamespace(SEEDS=('a', 'b'),
                                rate=lambda name, i: 3e-6 if (name == 'a') != bool(i) else 6e-6))
        rows = {job: {(lane, age): dict(sha=f'{job}-{lane}-{age}', games='same')
                      for lane in trial.LANES for age in (0, 120)} for job in ('a', 'b')}
        for edit in [dict(sha='a-lane0-0'), dict(sha='frozen'), dict(games='other')]:
            with patch.object(trial, '_paired', lambda g: g), patch.dict(rows['b']['lane1', 120], edit):
                with self.assertRaisesRegex(ValueError, 'Repeated policy or changed'):
                    trial.layout(field, rows)


if __name__ == '__main__':
    unittest.main()
