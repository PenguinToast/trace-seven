"""E737. Pre-fit predictions, opponent isolation and exact CPU recovery."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from history_critic import BATCH, Critic, SEAT, WIDTH


def rows(n=61):
    rng = np.random.default_rng(17)
    x = rng.uniform(-1, 1, (n, WIDTH)).astype(np.float32)
    x[:, 0] = np.arange(n) % 2
    x[:, SEAT] = 1 - x[:, 0]
    x[:, -2] = 1
    x[:, -1] = np.arange(n) % 51
    x[0, SEAT-1] = -0.
    result = np.where(x[:, -3] > 0, -1., 1.).astype(np.float32)
    return x, x[:, SEAT-1].copy(), result


class HistoryCriticTest(unittest.TestCase):
    def test_predictions_precede_every_minibatch_and_use_no_future_rows(self):
        x, values, results = rows(BATCH+13)
        original = tuple(a.copy() for a in (x, values, results))
        a, b = Critic('joint'), Critic('joint')
        for critic in (a, b):
            out, stats = critic.step(x, values, results)
            self.assertEqual(out.tobytes(), values.tobytes())
            self.assertFalse(np.shares_memory(out, values))
            self.assertEqual((stats['updates'], stats['batches'], stats['adam_steps']), (1, 2, 2))
            self.assertEqual(stats['corp']['rows'] + stats['runner']['rows'], len(values))
            self.assertEqual(stats['corp']['changed'] + stats['runner']['changed'], 0)
        first, stats = a.step(x, values, results)
        second, _ = b.step(x, values, -results)
        self.assertEqual(first.dtype, np.float32)
        np.testing.assert_array_equal(first, second)
        self.assertGreater(stats['runner']['changed'], 0)
        self.assertTrue(np.all(np.abs(first) <= 1))
        self.assertTrue(np.all(np.abs(2*first-values) <= 1.000001))
        self.assertAlmostEqual(stats['corp']['blended_brier'], np.mean((first[::2]-results[::2])**2)/4, 6)
        json.dumps(stats, allow_nan=False)
        # The reversed labels must affect the following update.
        self.assertFalse(np.array_equal(a.step(x, values, results)[0], b.step(x, values, results)[0]))
        for before, after in zip(original, (x, values, results), strict=True):
            np.testing.assert_array_equal(after, before)
        # Changing later observations cannot change earlier forecasts.
        b.load_state_dict(a.state_dict())
        altered = x.copy()
        altered[9:, 1:48] = 500
        left = a.step(x, values, results)[0]
        right = b.step(altered, values, results)[0]
        np.testing.assert_array_equal(left[:9], right[:9])
        self.assertFalse(np.array_equal(left[9:], right[9:]))

    def test_only_joint_can_use_opposing_history(self):
        x, values, results = rows()
        hidden = x.copy()
        hidden[:, SEAT:] = np.nan  # Includes presence and age.
        a, b = Critic('own'), Critic('own')
        joint = Critic('joint')
        for _ in range(3):
            expected, stats = a.step(x, values, results)
            actual, other = b.step(hidden, values, results)
            np.testing.assert_array_equal(expected, actual)
            self.assertEqual(stats, other)
            joint.step(x, values, results)
        twin = Critic('joint')
        twin.load_state_dict(joint.state_dict())
        flipped = x.copy()
        flipped[:, SEAT+1:-2] *= -1
        before = joint.step(x, values, results)[0]
        after = twin.step(flipped, values, results)[0]
        self.assertFalse(np.array_equal(before, after))

    def test_weights_only_restart_and_private_rng(self):
        data = rows(BATCH+5)
        initial = torch.get_rng_state()
        for mode in ('joint', 'own'):
            source = Critic(mode)
            source.step(*data)
            saved = source.state_dict()
            reference, expected = source.step(*data)
            stream = BytesIO()
            torch.save(saved, stream)
            stream.seek(0)
            restored = Critic(mode)
            restored.load_state_dict(torch.load(stream, map_location='cpu', weights_only=True))
            self.assertEqual(restored.updates, 1)
            actual, stats = restored.step(*data)
            np.testing.assert_array_equal(reference, actual)
            self.assertEqual(expected, stats)
            np.testing.assert_array_equal(source.step(*data)[0], restored.step(*data)[0])
        self.assertTrue(torch.equal(initial, torch.get_rng_state()))

    def test_bad_inputs_and_incomplete_restart_rejected(self):
        critic = Critic('joint')
        x, values, results = rows()
        x[-1, 45] = np.inf
        for data in ((x, values, results), (x[:, :-1], values, results),
                     (x, -values, results), (x, values, results * 0)):
            with self.assertRaises(ValueError):
                critic.step(*data)
        self.assertEqual(critic.updates, 0)
        critic.step(*rows())
        saved = critic.state_dict()
        with self.assertRaises(ValueError):
            Critic('own').load_state_dict(saved)
        for field in ('step', 'exp_avg', 'exp_avg_sq'):
            bad = deepcopy(saved)
            bad['optimizer']['state'][0][field].fill_(-1 if field == 'exp_avg_sq' else torch.nan)
            with self.assertRaises(ValueError):
                critic.load_state_dict(bad)


if __name__ == '__main__':
    unittest.main()
