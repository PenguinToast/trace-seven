"""E838 assignment, exposure and actual start accounting without the archive."""
from hashlib import sha256
import json
import unittest

from natural_assignment import candidates, coverage, observed


class NaturalAssignment(unittest.TestCase):
    def test_keep_e827_opening_then_balance_each_pair_without_lessons(self):
        assigned = [candidates(i) for i in range(24)]
        self.assertEqual(sha256(json.dumps(sorted(assigned[0])).encode()).hexdigest(),
                         '73d63b3a9525e8b8c9e7fe005743a66ec023283521b1b68d79e3bc88d04073ba')
        self.assertEqual(len(set(assigned)), 24)
        for a, b in zip(assigned[::2], assigned[1::2]):
            self.assertEqual((len(a), len(b)), (215, 215))
            self.assertEqual(a | b, set(range(430)))
        for i in (-1, 24, 3., True):
            with self.assertRaises(ValueError):
                candidates(i)

    def test_registration_follows_counts_instead_of_deck_name(self):
        corp = dict(side='corp', name='first', identity='C', cards={'x': 1, 'y': 2})
        runner = dict(side='runner', name='R', identity='R', cards={'z': 3})
        renamed = dict(corp, name='second', cards={'y': 2, 'x': 1})
        changed = dict(corp, cards={'x': 2, 'y': 1})
        games = [[corp, runner], [renamed, runner]] + [[changed, runner]]*430
        stats = coverage([games], [{0}])
        self.assertEqual((stats['standard'], stats['open']), (1, 0))
        self.assertEqual(stats['slots_by_count'], {0: 429, 1: 1})
        self.assertEqual(stats['corp']['registration']['distinct'], 2)
        self.assertEqual(stats['corp']['registration']['both'], 1)
        self.assertEqual(stats['corp']['registration']['never'], 1)
        self.assertEqual(stats['corp']['name']['singletons'], 1)

    def test_short_assignments_and_invalid_cuts(self):
        row = dict(cuts=[[0, 192], [170, 198]],
                   evidence=dict(assigned=3, assigned_too_short=1, continued=2,
                                 standard=1, open=1, full_deals=428, singleton_rows=6,
                                 first_seat=dict(corp=1, runner=1), burn_in=dict(corp=120, runner=270)))
        invited = {0, 2, 170}
        self.assertEqual(observed(row, invited), {0, 170})
        for cut in ([0, 198], [170, 191], [170, 199], [171, 198], [431, 198]):
            with self.assertRaises(ValueError):
                observed(dict(row, cuts=[[0, 192], cut]), invited)


if __name__ == '__main__':
    unittest.main()
