"""Information boundaries and horizon accounting for the offline pilot."""
import unittest
from types import SimpleNamespace

import torch

import turn_horizon as pilot


class TurnTest(unittest.TestCase):
    def setUp(self):
        self.root = dict(moves=[4, 2], greedy=2)
        self.paths = {
            (4, 0): dict(next=dict(value=.8), one=dict(value=-.3),
                         end=dict(kind='terminal', winner='runner')),
            (2, 0): dict(next=dict(value=.1), one=dict(value=.4), two=dict(value=.1),
                         end=dict(kind='horizon')),
            (4, 1): dict(end=dict(kind='terminal', winner='runner')),
            (2, 1): dict(end=dict(kind='terminal', winner='runner')),
        }

    def test_terminal_only_replaces_unreached_values(self):
        choices, scores = pilot.select(self.root, self.paths, 2)
        self.assertEqual(choices, dict(sampled=4, greedy=2, next=4, one=2, two=4))
        self.assertEqual(scores, dict(next=[.9, .55], one=[.35, .7], two=[1., .55]))

    def test_no_cherry_picking_worlds(self):
        self.paths[2, 1]['end'] = dict(kind='invalid', reason='reconstruction')
        choices, scores = pilot.select(self.root, self.paths, 2)
        self.assertIsNone(scores)
        self.assertTrue(all(choices[h] == 4 for h in pilot.HORIZONS))
        del self.paths[2, 1]
        with self.assertRaisesRegex(Exception, 'Incomplete sample matrix'):
            pilot.select(self.root, self.paths, 2)

    def test_only_an_exact_cap_can_stand_in_for_a_terminal(self):
        from turn_paired import observed
        cap = dict(kind='invalid', reason='step-limit', steps=3000, winner=None)
        self.assertTrue(observed(cap))
        for new in (dict(steps=2999), dict(winner='runner'), dict(reason='reconstruction'), dict(kind='terminal')):
            self.assertFalse(observed(cap | new))

    def test_common_uniforms_and_private_memory(self):
        r = object.__new__(pilot.Rollout)
        r.zero, r.states, r.streams = torch.zeros(3), {}, {}
        r.roots = {0: self.root}
        r.config = dict(seed='seed', jobs=[dict(index=0, turn=3, corp='medium')])
        r.states[0, 'live', -1, -1, 'runner'] = torch.ones(3)

        def start(a, w, seat='runner', branch='sample'):
            key = r.source(dict(i=0, branch=branch, candidate=a, world=w, side=seat))
            return r.states[key], r.streams[key].random()

        first, u = start(4, 0)
        first.add_(1)
        second, v = start(2, 0)
        self.assertTrue(torch.equal(second, torch.ones(3)))
        self.assertEqual(u, v)
        corp, x = start(4, 0, 'corp')
        self.assertTrue(torch.equal(corp, r.zero))
        self.assertEqual(len({x, u, start(4, 1)[1], start(4, -1, 'runner', 'actual')[1]}), 4)
        with self.assertRaisesRegex(Exception, 'Private Corp input'):
            start(4, -1, 'corp', 'actual')

    def test_actual_outcomes_cannot_select_and_no_roots_count(self):
        r = SimpleNamespace(roots={0: self.root}, paths={(0, *k): v for k, v in self.paths.items()},
                            config=dict(worlds=2, jobs=[dict(index=i, turn=3, corp='medium') for i in range(2)]))
        win = dict(kind='terminal', winner='runner')
        loss = dict(kind='terminal', winner='corp')
        r.outcomes = {(0, 4): win, (0, 2): loss, (1, -1): win}
        before = pilot.Rollout.result(r)
        r.outcomes = {(0, 4): loss, (0, 2): win, (1, -1): win}
        after = pilot.Rollout.result(r)
        self.assertEqual(before[0]['choices'], after[0]['choices'])
        item = pilot.report(after)['medium']
        self.assertEqual((item['games'], item['roots'], item['discordant']), (2, 1, 1))
        self.assertEqual(item['comparisons']['one']['pp'], 50.)


if __name__ == '__main__':
    unittest.main()
