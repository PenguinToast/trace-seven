"""Check conditional coupling without simulating any particular strategy."""
import unittest

import numpy as np

import fork_coupling as race
from fork_surrogate import counts


def row(ids, choice, seat=1):
    words = np.zeros(52+33+36*len(ids), dtype='<i2')
    words[:5] = 1, len(ids), choice, 0, seat
    words[84:-1].reshape(-1, 36)[:, 1] = ids
    return words


class ConditionalTest(unittest.TestCase):
    def test_preserve_winner_and_recover_other_marginal(self):
        rng = np.random.default_rng(1338)
        n = 120000
        p = np.array([.57, .08, 0., .35])
        q = np.array([0., .18, .49, .33])
        picked = rng.choice(len(p), n, p=p)
        e = race.conditional(np.broadcast_to(p, (n, len(p))), picked, rng)
        np.testing.assert_array_equal(np.argmax(p/e, axis=1), picked)
        other = np.argmax(q/e, axis=1)
        np.testing.assert_allclose(np.bincount(other, minlength=4)/n, q, atol=.006, rtol=0.)
        with self.assertRaises(ValueError):
            race.conditional(p[None], np.array([2]), rng)

    def test_match_reordered_moves_across_seats_and_count_visits(self):
        c = race.Coupling(np.random.default_rng(17))
        menu = np.log(np.array([.7, .3], np.float32))
        extra = np.log(np.array([.5, .375, .125], np.float32))
        x = race.masses([menu, extra])
        for i, m in enumerate([menu, extra]):
            np.testing.assert_array_equal(x[i, :len(m)]*race.DRAWS, counts(m))
        self.assertEqual(x[0, 2], 0.)
        c.record([row([4, 6], 0), row([4, 6], 1, 0), row([4, 6], 1)], [menu]*3)
        for seat, expected in [(0, 0), (1, 1), (1, 0)]:
            probe = row([6, 4], -1, seat)
            probe[-1] = -1
            self.assertEqual(c.choose(probe, x[0, :2][::-1]), expected)
        self.assertFalse(c.times)
        with self.assertRaises(ValueError):
            c.record([row([4, 6], 1)], [menu])

    def test_recovery_resets_live_and_fresh_draws_after_a_partial_suffix(self):
        c = race.Coupling(np.random.default_rng(1364))
        menu = np.log(np.array([.4, .6], np.float32))
        c.record([row([1, 2], 1)], [menu])
        p, = race.masses([menu])

        def play(k):
            return [k.choose(row([1, 2], -1), p)] + [k.choose(row([7, 8], -1), p) for _ in range(24)]

        failed = c.restart()
        reference = play(failed)
        self.assertEqual(reference[0], 1)
        with self.assertRaisesRegex(ValueError, 'consumed'):
            failed.restart()
        self.assertEqual(play(c.restart()), reference)
        self.assertEqual(play(c), reference)

    def test_reject_live_mismatch(self):
        c = race.Coupling(np.random.default_rng(1338))
        with self.assertRaises(ValueError):
            c.record([row([1, 2], 1)], [np.array([0., -80.], np.float32)])
        with self.assertRaises(ValueError):
            c.record([row([1, 2, 3], 0)], [np.log(np.array([.5, .5], np.float32))])


if __name__ == '__main__':
    unittest.main()
