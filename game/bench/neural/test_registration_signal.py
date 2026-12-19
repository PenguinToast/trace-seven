"""Train/test separation and matchup interpretation for the registration diagnostic."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from pairing_probe import signature
from registration_signal import Game, fit, fold, partition, score, sensitivity


def deck(name, card, count=1):
    return name, ((card, count),)


class Registration(unittest.TestCase):
    def test_copies_add_information_inside_one_identity(self):
        a, b = deck('corp', 'asset', 1), deck('corp', 'asset', 3)
        r = deck('runner', 'program')
        games = [Game(a, r, -1, 0), Game(b, r, 1, 1)]
        model = fit(games)
        before, after = model.predict(games)
        np.testing.assert_allclose(before, 0.)
        # The two centered count rows are -1 and +1. The intercept is zero.
        np.testing.assert_allclose(after, [-2/1002, 2/1002])
        self.assertLess(score(games, before, after)['delta'], 0.)
        changed_labels = [g._replace(outcome=-g.outcome) for g in games]
        np.testing.assert_array_equal(model.predict(changed_labels)[1], after)

    def test_card_unique_to_one_identity_does_not_count_twice(self):
        a, b = deck('corp1', 'a'), deck('corp2', 'b')
        r = deck('runner', 'program')
        model = fit([Game(a, r, 1, 0), Game(b, r, -1, 0)])
        np.testing.assert_allclose(list(model.copies.values()), 0., atol=1e-14)
        outside = [Game(deck('new', 'unseen'), r, 1, 0)]
        np.testing.assert_allclose(model.predict(outside), 0., atol=1e-14)

    def test_neither_held_registration_can_enter_a_fitting_game(self):
        def example(side, f):
            return next(d for i in range(100) if fold(d := deck(side, str(i))) == f)
        c, a = (example('corp', i) for i in (0, 1))
        r, b = (example('runner', i) for i in (0, 2))
        games = [Game(c, r, 1, 1), Game(c, b, 1, 2), Game(a, r, 1, 3), Game(a, b, 1, 4)]
        kept, unseen = partition(games, games, 0)
        self.assertEqual(kept, games[-1:])
        self.assertEqual(unseen, games[:1])
        one = signature(dict(identity='corp', name='first', cards={'x': 1, 'y': 2}))
        two = signature(dict(identity='corp', name='second', cards={'y': 2, 'x': 1}))
        self.assertEqual(fold(one), fold(two))

    def test_switches_require_matched_deals_and_skip_shared_opening(self):
        c, r = deck('corp', 'asset'), deck('runner', 'program')
        control = [Game(c, r, 1, i) for i in range(4)]
        changed = [g._replace(outcome=-1) if i > 1 else g for i, g in enumerate(control)]
        scores = np.array([0., 0., -.2, .6])
        self.assertEqual(sensitivity(control, changed, scores), {
            'low': dict(games=1, flips=0), 'middle': dict(games=1, flips=1), 'high': dict(games=1, flips=1)})
        with self.assertRaises(ValueError):
            sensitivity(control, changed[::-1], scores)
        changed[0] = Game(c, r, -1, 0)
        with self.assertRaises(ValueError):
            sensitivity(control, changed, scores)


if __name__ == '__main__':
    unittest.main()
