"""Tests for crossed offline planning evidence and matched scoring."""
from types import SimpleNamespace
import unittest

import torch

from turn_factor import Cross, verify
from turn_factor_score import choose, contrasts, margins, study


class FactorTest(unittest.TestCase):
    root = dict(moves=[5, 2], greedy=2)

    def test_swap_preserves_memory_and_pairs_streams_across_moves(self):
        def run(swap):
            r = Cross(SimpleNamespace(width=3), dict(seed='f', jobs=[dict(index=2, turn=6, corp='hard')]), swap)
            r.roots[0] = self.root
            r.states[0, 'live', -1, -1, 'runner'] = torch.ones(3)
            return r

        def draws(r, a, w, side):
            frame = dict(i=0, candidate=a, side=side, branch='sample', world=w)
            result = []
            for _ in range(3):
                key = r.source(frame)
                self.assertEqual(r.states[key].sum().item(), 3 if side == 'runner' else 0)
                result.append(r.streams[key].random())
            return result

        basic, crossed = run(False), run(True)
        for seat in ('runner', 'corp'):
            for w in (0, 1):
                standard = draws(basic, 5, w, seat)
                self.assertEqual(draws(crossed, 5, 1-w, seat), standard)
                self.assertEqual(draws(crossed, 2, 1-w, seat), standard)
        with self.assertRaisesRegex(ValueError, 'Actual continuation'):
            crossed.source(dict(branch='actual'))

    def test_reject_changed_live_or_missing_crossings(self):
        original = dict(index=0, corp='hard', turn=6, root=self.root, actual={})
        replay = dict(original, live=None, paths=[])
        with self.assertRaisesRegex(ValueError, 'root'):
            verify([dict(replay, turn=3)], [original])
        with self.assertRaisesRegex(ValueError, 'Incomplete'):
            verify([replay], [original])

    def test_world_play_and_interaction_are_distinct(self):
        for key, values in [('world', [1, 1, -1, -1]), ('play', [1, -1, 1, -1]),
                            ('interaction', [1, -1, -1, 1])]:
            result = contrasts(values)
            self.assertEqual((result[key], sum(result.values())), (1, 1))

    def test_early_endings_ties_and_invalid_world(self):
        paths = [dict(end=dict(candidate=a, world=w, kind='terminal',
                               winner='runner' if a == 5 else 'corp')) for a in (2, 5) for w in (0, 1)]
        opposite = [dict(end=dict(p['end'], winner='runner' if p['end']['candidate'] == 2 else 'corp'))
                    for p in paths]
        d = margins(self.root, paths, opposite)['two']
        self.assertEqual(d, [-2, 2, 2, -2])
        choices = choose(self.root, d)
        self.assertEqual([choices[k] for k in ('both0', 'both1', 'world0', 'play1', 'four')], [5, 2, 5, 5, 5])
        opposite[0]['end']['kind'] = 'invalid'
        self.assertIsNone(margins(self.root, paths, opposite))
        self.assertEqual(choose(self.root, None)['four'], 5)

    def test_all_games_and_repeated_estimates_keep_the_opening_as_unit(self):
        win, lose = dict(winner='runner'), dict(winner='corp')
        row = dict(index=0, root=self.root, actual={'2': win, '5': lose}, choices=dict(two=5))
        no_root = dict(index=1, root=None, actual={'-1': win})
        r = study([(row, dict(two=[-1, 2, 2, -1])), (no_root, None)], 'two')
        self.assertEqual((r['games'], r['complete'], r['wins']['four'], r['wins']['both']), (2, 1, 2, 1.5))
        self.assertEqual(r['comparisons']['four-both']['deals'], 2)
        self.assertEqual(r['comparisons']['four-both']['pp'], 25.)
