"""Actor-only credit across long choices on the same seat's timeline."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import Sequence, credit, main_advantage, main_credit


SPEC = dict(version=2, dimensions=dict(state=48, board=32, actions=36))


def frame(side, phase=2, *, active=None, count=2, turn=1):
    # The full and compact policies share this packed layout. Keep a face and
    # a target label so tests can also check independence from supervision.
    row = np.zeros(4 + 48 + 32 + 36 * count + 1, dtype=np.int16)
    row[:8] = (1, count, 0, 0, side, side if active is None else active, turn, phase)
    row[52:54] = [1, 3 + side]
    row[84:-1].reshape(count, 36)[:, 1] = np.arange(1, count + 1)
    row[-1] = -1
    return row


def sequence(rows, values, result):
    rows[-1][3] = result
    old = [(-np.log(r[1]), v, np.zeros(8, np.float32)) for r, v in zip(rows, values, strict=True)]
    seq = Sequence(rows, result, old)
    credit(seq, .8, .95)
    return seq


class MainCreditTest(unittest.TestCase):
    def test_only_own_voluntary_main_choices_bootstrap_across_windows_and_blocks(self):
        profiles = (None, 'manual-compact-2', 'manual-compact-2-pass',
                    'manual-compact-3', 'manual-compact-3-pass')
        for side in (0, 1):
            for profile in profiles:
                with self.subTest(side=side, profile=profile):
                    spec = SPEC if profile is None else dict(SPEC, profile=profile)
                    rows = [frame(side)] + [frame(side, 3) for _ in range(24)]
                    rows.extend([frame(side, count=1), frame(side, active=1-side),
                                 frame(side, 6), frame(side, turn=2), frame(side, 4),
                                 frame(side, 7, count=1)])
                    # Neither the paid window nor the run phase is the decision phase.
                    rows[1][4 + 4] = rows[2][4 + 24] = 2
                    seq = sequence(rows, [.125] + [.75] * 27 + [-.25, .5, .25], 2 * side - 1)
                    saved = [r.copy() for r in rows]
                    baseline, targets = seq.advantages.copy(), seq.returns.copy()
                    mask = main_credit(seq, spec, .2)
                    np.testing.assert_array_equal(np.flatnonzero(mask), [0, 28])
                    np.testing.assert_allclose(seq.advantages[mask], [
                        .8 * float(baseline[0]) + .2 * (-.25 - .125),
                        .8 * float(baseline[28]) + .2 * (seq.result + .25),
                    ], atol=1e-7)
                    np.testing.assert_array_equal(seq.advantages[~mask], baseline[~mask])
                    np.testing.assert_array_equal(seq.returns, targets)
                    for before, after in zip(saved, seq.rows, strict=True):
                        np.testing.assert_array_equal(after, before)

    def test_zero_weight_is_an_exact_control_and_full_weight_uses_frozen_values(self):
        seq = sequence([frame(1), frame(1), frame(1), frame(1, 6)], [.25, .5, -.5, 0.], 1)
        initial = seq.advantages.copy()
        mask = main_credit(seq, SPEC, 0.)
        np.testing.assert_array_equal(seq.advantages, initial)
        np.testing.assert_array_equal(mask, [True, True, True, False])
        # Perturb the sampled indices and the separate hidden-card labels.
        for row in seq.rows:
            row[2] = row[-1] = 1
        np.testing.assert_array_equal(main_credit(seq, SPEC, 1.), mask)
        np.testing.assert_array_equal(seq.advantages, [.25, -1., 1.5, 1.])

    def test_reports_choice_rms_and_equal_game_weight_for_win_calibration(self):
        winner = sequence([frame(1), frame(1, 7, count=1)], [.5, -1.], 1)
        loser = sequence([frame(1) for _ in range(3)], [-1., -1., -1.], -1)
        response = sequence([frame(0, 6, active=1)], [0.], -1)
        report = main_advantage([(s, main_credit(s, SPEC, 1.)) for s in (winner, loser, response)])
        self.assertEqual(report['runner']['main'], dict(
            count=4, games=2, rms=.25, predicted=.375, observed=.5, brier=.03125))
        self.assertEqual(report['corp']['other'], dict(
            count=1, games=1, rms=1., predicted=.5, observed=0., brier=.25))
        for empty in (report['corp']['main'], report['runner']['other']):
            self.assertEqual(empty, dict(
                count=0, games=0, rms=None, predicted=None, observed=None, brier=None))

    def test_rejects_missing_credit_mixed_seats_and_incompatible_encodings(self):
        seq = sequence([frame(1), frame(1)], [.25, .5], 1)
        for bad in (-.1, 1.1, float('nan')):
            with self.assertRaises(ValueError):
                main_credit(seq, SPEC, bad)
        for bad in (dict(SPEC, version=1), dict(SPEC, profile='manual-compact-1'),
                    dict(SPEC, dimensions=dict(state=47, board=32, actions=36))):
            with self.assertRaises(ValueError):
                main_credit(seq, bad, .2)
        with self.assertRaises(ValueError):
            main_credit(Sequence(seq.rows, seq.result, seq.behavior), SPEC, .2)
        initial = seq.advantages.copy()
        seq.rows[0] = frame(0)
        with self.assertRaises(ValueError):
            main_credit(seq, SPEC, .2)
        np.testing.assert_array_equal(seq.advantages, initial)


if __name__ == '__main__':
    unittest.main()
