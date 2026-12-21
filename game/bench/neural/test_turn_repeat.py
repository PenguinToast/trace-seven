"""Repeated outcome checks with no deployment or policy fitting."""
from types import SimpleNamespace
import unittest

import torch

from turn_repeat import Repeat, verify
from turn_repeat_score import score, signal


class RepeatTest(unittest.TestCase):
    def test_future_stream_pairing_and_prefix_invariance(self):
        def draws(replica):
            config = dict(replica=replica, seed='x', jobs=[dict(index=0, corp='hard', turn=3)])
            player = Repeat(SimpleNamespace(width=3), config)
            live = player.source(dict(branch='live', i=0, candidate=-1, world=-1, side='runner'))
            player.roots[0] = dict(moves=[0, 1])
            player.states[live] = torch.ones(3)
            def pair(move):
                frame = dict(branch='actual', i=0, candidate=move, world=-1, side='runner')
                key = player.source(frame)
                self.assertTrue(torch.equal(player.states[key], player.states[live]))
                return tuple(player.streams[player.source(frame)].random() for _ in range(5))
            self.assertEqual(pair(0), pair(1))
            return player.streams[live].random(), pair(0)
        prefix, futures = zip(*(draws(i) for i in range(4)))
        self.assertEqual((len(set(prefix)), len(set(futures))), (1, 4))

    def test_zero_requires_exact_outcome_nonzero_requires_exact_root(self):
        def end(i, side):
            return dict(branch='actual', i=0, candidate=i, world=-1, kind='terminal', steps=200, winner=side)
        old = dict(index=1, root=dict(moves=[1, 0]), corp='hard', turn=6,
                   actual={'1':end(1, 'corp'), '0':end(0, 'runner')})
        new = dict(old, actual={'1':end(1, 'runner'), '0':end(0, 'corp')})
        verify([new], [old], 1)
        with self.assertRaisesRegex(ValueError, 'mismatch'):
            verify([new], [old], 0)
        with self.assertRaisesRegex(ValueError, 'root'):
            verify([dict(new, index=2)], [old], 1)

    def test_cross_products_do_not_count_single_lucky_success_as_signal(self):
        self.assertEqual(signal([0, 1, 0, 0]), 0)
        self.assertEqual(signal([-1]*4), 1)
        self.assertEqual(signal([1, -1, 1, -1]), -1/3)
        self.assertEqual(signal([1, 1, 0, 0]), 1/6)

    def test_original_winner_cannot_score_its_own_selection(self):
        win, lose = (dict(kind='terminal', winner=s) for s in ('runner', 'corp'))
        row = dict(index=1, root=dict(moves=[1, 2]), actual={'1':lose, '2':win})
        new = [{'1':win, '2':lose}, {'1':lose, '2':lose}, {'1':win, '2':lose}]
        skipped = dict(index=2, root=None, actual={'-1':win})
        result = score([(row, dict(sampled=1), new),
                        (skipped, dict(sampled=-1), [skipped['actual']]*3)])
        self.assertEqual(result['wins'], dict(sampled=5, alternative=3, first_winner=3))
        self.assertEqual(result['original_split'], dict(opposite=2, equal=1))
        self.assertEqual(result['changes']['first_winner']['deals'], 2)
