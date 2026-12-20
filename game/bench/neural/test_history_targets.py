"""Verify E737 chronology and actor-only GAE against complete seat credit."""
from hashlib import sha256
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from history_targets import adjust
from learning import Sequence, credit


def sample(*, outcome=1, variant=0):
    # Runner's first and final rows are forced. Corp sees the same opposing
    # row at t=4 and t=6 with a forced observation of its own in between.
    sides = [0, 0, 0, 1, 0, 0, 0, 1, 1, 0, 1]
    pair = [Sequence([], outcome, []), Sequence([], -outcome, [])]
    tapes = [SimpleNamespace(prior_counts=[], job=0) for _ in pair]
    moves, digest = [], sha256()
    for t, side in enumerate(sides):
        n = 1 if t in (1, 3, 5, 10) else 2
        choice = variant if n == 2 else 0
        row = np.zeros(52+33+36*n, dtype='<i2')
        row[:4] = 1, n, -1, 0
        row[4:52] = np.arange(48)+100*t
        row[4] = side
        row[52:-1] = 700+variant  # Board and action fields are excluded.
        row[-1] = 30+variant
        digest.update(row.nbytes.to_bytes(4, 'little')+row.tobytes()+choice.to_bytes(4, 'little'))
        moves.append(choice)
        row[2] = choice
        tapes[side].prior_counts.append(len(pair[1-side].rows))
        pair[side].rows.append(row)
        h = np.arange(192, dtype=np.float32)/256 + t
        pair[side].behavior.append((-.7-variant, float(np.float32(.1*t-.55)), h))
    for seq in pair:
        seq.rows[-1][3] = seq.result
        credit(seq, .8, .95)
    return pair, tapes, [moves], [digest.hexdigest()]


class Capture:
    def __init__(self, prediction=None):
        self.prediction = prediction
        self.calls = 0

    def step(self, *, features, values, results):
        self.calls += 1
        self.x, self.v, self.z = features, values, results
        return (values if self.prediction is None else self.prediction), dict(calls=self.calls)


class HistoryTargetsTest(unittest.TestCase):
    def test_exact_pre_action_features_including_forced_opponent_and_age(self):
        critic = Capture()
        _, info = adjust(*sample(), critic)
        self.assertEqual(info['critic'], {'calls': 1})
        self.assertEqual([info[k]['prior'] for k in ('corp', 'runner')], [3, 2])
        self.assertEqual([info[k]['voluntary'] for k in ('corp', 'runner')], [5, 2])
        self.assertEqual(critic.x.shape, (7, 484))
        for a in (critic.x, critic.v, critic.z):
            self.assertEqual(a.dtype, np.float32)
            self.assertTrue(a.flags.c_contiguous)
        np.testing.assert_array_equal(critic.z, [1]*5+[-1]*2)
        np.testing.assert_array_equal(critic.v, critic.x[:, 240])
        np.testing.assert_array_equal(critic.x[:, -2], [0, 0, 1, 1, 1, 1, 1])
        np.testing.assert_array_equal(critic.x[:, -1], [0, 0, 1, 3, 1, 1, 2])
        np.testing.assert_array_equal(critic.x[:2, 241:], 0.)
        sequence = sample()[0]
        # Exact own and prior opposing observations. The last Runner row
        # is never available to the acting player on an earlier move.
        for i, (own, other) in enumerate([(0, None), (2, None), (3, 0), (5, 0),
                                         (6, 2), (1, 5), (2, 5)]):
            side = int(i >= 5)
            for block, history, index in [(0, sequence[side], own), (241, sequence[1-side], other)]:
                if index is None:
                    continue
                np.testing.assert_array_equal(critic.x[i, block:block+48], history.rows[index][4:52])
                np.testing.assert_array_equal(critic.x[i, block+48:block+240], history.behavior[index][2])
                self.assertEqual(critic.x[i, block+240], history.behavior[index][1])

    def test_excludes_actions_logp_labels_outcomes_and_later_memory(self):
        a, b = Capture(), Capture()
        adjust(*sample(), a)
        changed = sample(outcome=-1, variant=1)
        changed[0][1].behavior[-1][2][:] = 80.
        adjust(*changed, b)
        np.testing.assert_array_equal(a.x, b.x)
        np.testing.assert_array_equal(a.v, b.v)
        np.testing.assert_array_equal(a.z, -b.z)

    def test_identity_is_byte_exact_and_multiple_final_pairs_are_deterministic(self):
        reports = []
        for _ in range(2):
            case = [x+y for x, y in zip(sample(), sample(outcome=-1), strict=True)]
            before = [s.advantages.tobytes() for s in case[0]]
            standard, info = adjust(*case, Capture())
            reports.append(json.dumps(info, sort_keys=True, allow_nan=False))
            self.assertEqual(before, [s.advantages.tobytes() for s in case[0]])
            self.assertEqual(before, [a.tobytes() for a in standard])
            for seat in ('corp', 'runner'):
                self.assertEqual(info[seat]['base_sha256'], info[seat]['shifted_sha256'])
                self.assertEqual(info[seat]['delta_squared'], 0.)
        self.assertEqual(*reports)

    def test_future_bootstraps_change_only_voluntary_actor_advantages(self):
        case, ordinary, target = sample(), sample()[0], sample()[0]
        b = np.linspace(-.7, .75, 7, dtype=np.float32)
        next_value = iter(b)
        for seq in target:
            for i, row in enumerate(seq.rows):
                if row[1] > 1:
                    p, _, memory = seq.behavior[i]
                    seq.behavior[i] = p, float(next(next_value)), memory
            credit(seq, .8, .95)
        standard, info = adjust(*case, Capture(b))
        for side, s in enumerate(case[0]):
            use = np.array([r[1] > 1 for r in s.rows])
            orig = ordinary[side]
            self.assertEqual(standard[side].tobytes(), orig.advantages.tobytes())
            self.assertEqual(s.advantages[~use].tobytes(), orig.advantages[~use].tobytes())
            self.assertEqual(s.advantages[use].tobytes(), target[side].advantages[use].tobytes())
            self.assertEqual(s.returns.tobytes(), orig.returns.tobytes())
            np.testing.assert_equal(s.behavior, orig.behavior)
            np.testing.assert_equal(s.rows, orig.rows)
        self.assertEqual(info['corp']['changed'], 5)
        self.assertEqual(info['runner']['changed'], 2)

    def test_order_and_shape_checked_before_learning_and_no_partial_replacement(self):
        # Swap same-index moves without changing any choice. The accepted
        # observation digest must reject the modified interleaving.
        case = [x+y for x, y in zip(sample(), sample(), strict=True)]
        case[1][2].prior_counts[3] = 0
        case[1][3].prior_counts[0] = 4
        critic = Capture()
        with self.assertRaisesRegex(ValueError, 'observations'):
            adjust(*case, critic)
        case = sample()
        case[0][0].behavior[0] = (-.7, .2, [0])
        with self.assertRaises(ValueError):
            adjust(*case, critic)
        self.assertEqual(critic.calls, 0)
        for invalid in (np.zeros(6, dtype=np.float32), np.zeros(7), np.full(7, np.nan, dtype=np.float32)):
            case = sample()
            before = [s.advantages for s in case[0]]
            with self.assertRaises(ValueError):
                adjust(*case, Capture(invalid))
            for seq, saved in zip(case[0], before, strict=True):
                self.assertIs(seq.advantages, saved)


if __name__ == '__main__':
    unittest.main()
