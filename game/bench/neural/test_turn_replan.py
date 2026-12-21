"""Replanning must not contaminate the live recurrent or sampling state."""
from types import SimpleNamespace
import unittest

import torch

from turn_replan import Player, audit, rank, summary


class ReplanningTest(unittest.TestCase):
    def test_hidden_world_matched_and_missing_one_disables_both(self):
        paths = {(a, w): .5 for a in (3, 1) for w in (0, 1)}
        self.assertEqual(rank([3, 1], paths, 2), (3, [.5, .5]))
        paths[1, 1] = 1.
        self.assertEqual(rank([3, 1], paths, 2), (1, [.5, .75]))
        paths[3, 1] = None
        self.assertEqual(rank([3, 1], paths, 2), (3, None))
        del paths[1, 0]
        with self.assertRaisesRegex(ValueError, 'Incomplete'):
            rank([3, 1], paths, 2)

    def test_private_seat_state_is_refreshed_each_click_and_draws_match_across_candidates(self):
        config = dict(seed='x', worlds=2, jobs=[dict(index=1, corp='hard', turn=6)])
        player = Player(SimpleNamespace(width=3), config, 'adaptive')
        live = player.source(dict(i=0, branch='live', candidate=-1, world=-1, side='runner'))
        expected = Player(SimpleNamespace(width=3), config, 'sample')
        expected.source(dict(i=0, branch='live', candidate=-1, world=-1, side='runner'))
        draws = []
        for r in range(2):
            player.states[live] = torch.full((3,), float(r+1))
            player.pending[0] = dict(round=r, moves=[1, 2])
            def key(a, side):
                return player.source(dict(i=0, branch='sample', round=r, candidate=a,
                                          world=0, side=side, root=False))
            left, right = key(1, 'runner'), key(2, 'runner')
            self.assertTrue(torch.equal(player.zero, player.states[key(1, 'corp')]))
            player.states[left].zero_()
            self.assertTrue(torch.equal(player.states[right], player.states[live]))
            self.assertEqual(player.states[live][0], r+1)
            draws.append(player.streams[left].random())
            self.assertEqual(draws[-1], player.streams[right].random())
            self.assertEqual(player.streams[live].random(), expected.streams[live].random())
        self.assertNotEqual(draws[0], draws[1])

    def test_first_click_and_unchanged_outcomes_are_required(self):
        root = dict(prefix='abc', moves=[0, 1], kinds=['a', 'b'], clicks=3,
                    round=0, chosen=1, searched=True)
        old = dict(roots=[root], digest='123', winner='runner', kind='terminal', steps=201)
        new = dict(old, roots=[dict(root, chosen=0)])
        self.assertEqual(audit(old, new), 0)
        with self.assertRaisesRegex(ValueError, 'first plan'):
            audit(old, new, True)
        with self.assertRaisesRegex(ValueError, 'prefix'):
            audit(old, dict(old, roots=[dict(root, prefix='def')]))
        with self.assertRaisesRegex(ValueError, 'Divergence'):
            audit(old, dict(old, digest='456'))
        base = dict(old, roots=[root, dict(root, round=1, searched=False, chosen=0)])
        revised = dict(old, roots=[root, dict(root, round=1)])
        self.assertEqual(audit(base, revised, True), 1)

    def test_no_eligible_game_remains_in_denominator(self):
        win = dict(roots=[], winner='runner', kind='terminal')
        loss = dict(roots=[{}], winner='corp', kind='terminal')
        data = [dict(index=0, corp='hard', sample=win, first=win, adaptive=win, initial=None, revised=None),
                dict(index=1, corp='hard', sample=loss, first=loss, adaptive=win, initial=None, revised=1)]
        result = summary(data)['all']
        self.assertEqual(result['revisions']['pp'], 50.)
        self.assertEqual(result['revisions']['deals'], 2)
        self.assertEqual(result['revised'], 1)

    def test_score_verifies_which_actions_the_planner_was_allowed_to_choose(self):
        from turn_replan_score import verify
        first = dict(prefix='xy', round=0, clicks=3, moves=[0, 1], kinds=['a', 'b'],
                     searched=True, values=[-.2, .5], chosen=1)
        win = dict(roots=[first], digest='ok', winner='runner', kind='terminal', steps=23)
        control = dict(win, roots=[dict(first, chosen=0, searched=False)])
        data = dict(sample=control, first=win, adaptive=win, initial=0, revised=None)
        verify(data, shared=True)
        with self.assertRaisesRegex(ValueError, 'shared forecast'):
            verify(dict(data, adaptive=dict(win, roots=[dict(first, values=[-.1, .5])])), shared=True)
        with self.assertRaisesRegex(ValueError, 'Wrong action'):
            verify(dict(data, adaptive=dict(win, roots=[dict(first, values=[0., 0.])])))
        with self.assertRaisesRegex(ValueError, 'schedule'):
            verify(dict(data, sample=win))

    def test_reuse_only_first_pre_action_forecast_after_identical_observations(self):
        from turn_replan import reuse
        root = dict(prefix='xy', round=0, clicks=4, moves=[0, 1], kinds=['a', 'b'], searched=True)
        fixed = dict(root, values=[.1, .2], chosen=1)
        actual = root.copy()
        self.assertEqual(reuse(actual, fixed), 1)
        self.assertEqual(actual, fixed)
        for change in (dict(prefix='new'), dict(moves=[1, 0]), dict(chosen=0), dict(winner='runner')):
            with self.assertRaises(ValueError):
                reuse(root.copy(), dict(fixed, **change))
