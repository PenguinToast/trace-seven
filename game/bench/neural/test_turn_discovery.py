"""E1503. Marginal exploration and isolation across seats and turns."""
import random
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from turn_discovery import CODES, ETA, Probe, Turn, game, tilt


def menu(turn=1, kinds=(2, 2, 5), runner=True):
    r = np.zeros(52+33+36*len(kinds), dtype=np.int16)
    r[:8] = [1, len(kinds), -1, 0, int(runner), int(runner), turn, 2]
    r[18] = 4
    r[84:-1].reshape(-1, 36)[:, 1] = kinds
    return r


class Discovery(unittest.TestCase):
    def test_marginalize_exactly(self):
        p = np.array([.24, .36, .4])
        kinds = np.array([1, 1, 5])
        first, f = tilt(p, kinds, None)
        np.testing.assert_array_equal(p, first)
        np.testing.assert_allclose(f.mean(0), np.ones(3))
        np.testing.assert_allclose(f @ p, np.ones(len(CODES)))
        self.assertGreaterEqual(f.min(), 1-ETA)
        self.assertLessEqual(f.max(), 1+ETA)
        # Conditional law on a different menu vs enumerating the product
        # over every latent code once for the whole turn.
        state = Turn(1)
        state.add(p, first, kinds, f, 1)
        x = np.array([.1, .4, .2, .3])
        labels = np.array([1, 3, 1, 5])
        q, g = tilt(x, labels, state.posterior)
        np.testing.assert_allclose(q, x*(g*f[:, 1:2]).mean(0), atol=1e-13)
        self.assertGreater(q[0], x[0])
        self.assertAlmostEqual(q[0]/q[2], x[0]/x[2])
        state.add(x, q, labels, g, 3)
        z, _ = tilt(p, kinds, state.posterior)
        prod = f[:, 1]*g[:, 3]
        np.testing.assert_allclose(z, p*(prod @ f)/prod.sum())
        np.testing.assert_allclose(tilt(p, np.ones(3, int), state.posterior)[0], p)

    def test_turn_resets_and_ineligible_frames(self):
        bot = Probe('hold', 2)
        frames = {(0, 'runner'):menu(), (1, 'runner'):menu(), (2, 'corp'):menu(runner=False)}
        frames[1, 'runner'][8] = 1
        keys = list(frames)
        rng = {k:random.Random(3511+i) for i,k in enumerate(keys)}
        clean = {k:random.Random(3511+i) for i,k in enumerate(keys)}
        scores = np.log(np.array([[.2, .3, .5, 0.]]*3, np.float32), where=np.array([1,1,1,0], bool),
                        out=np.full((3,4), -np.inf, np.float32))
        for turn in [1, 1, 3]:
            frames[0, 'runner'][6] = turn
            actions = bot.sample(frames, scores, keys, rng)
            ordinary = game.batch._sample(scores, keys, clean)
            self.assertEqual(actions[1:], ordinary[1:])
            if bot.logs[0][-1].count == 1:
                self.assertEqual(actions[0], ordinary[0])
        self.assertEqual([s.count for s in bot.logs[0]], [2, 1])
        self.assertGreater(bot.logs[0][0].tv, 0.)
        self.assertEqual(bot.logs[0][1].tv, 0.)
        self.assertEqual(bot.logs[1], [])
        for key in keys:
            self.assertEqual(clean[key].getstate(), rng[key].getstate())

    def test_clean_is_the_unmodified_categorical_sampler(self):
        rng, expected = [{(0, 'runner'):random.Random(2003)} for _ in range(2)]
        probe = Probe('clean', 1)
        frames = {(0, 'runner'):menu()}
        scores = np.log(np.array([[.3,.4,.3]], np.float32))
        for _ in range(7):
            self.assertEqual(probe.sample(frames, scores, list(frames), rng),
                             game.batch._sample(scores, list(frames), expected))
        self.assertEqual(probe.logs[0][0].tv, 0.)


if __name__ == '__main__':
    unittest.main()
