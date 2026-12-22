"""Numerical adjudication never gets to choose which outcome to retain."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_exact as replay
import turn_exact_read as scoring


class Actor:
    device = torch.device('cpu')
    training = False
    width = 2
    spec = {}

    def __call__(self, state, board, actions, *, hidden, compute_belief):
        # Deliberately position-dependent to expose any missed duplicate.
        value = torch.arange(len(state), dtype=torch.float32)
        return value[:, None], value, None, hidden+value[:, None]


def row():
    return dict(index=1, grid='b', corp='medium', **{
        arm: dict(roots=[], counts={'live': 1}, digest='a'*64, steps=9, kind='terminal', winner='corp')
        for arm in replay.game.ARMS})


def fork():
    r = row()
    for arm in replay.game.ARMS:
        x = dict(round=0, moves=[2,4], turn=4, prefix='e'*64, clicks=3, chosen=2,
                 kinds=['play','play'], probability=[.5,.4], greedy=2, values=None)
        if arm in replay.game.ARMS[3:]:
            paths = [[.25,.5],[.25,.5]]
            x.update(paths=paths, values=[.375,.375], earlier={
                h: deepcopy(paths) for h in replay.game.ARMS[3:replay.game.ARMS.index(arm)]})
            r[arm]['counts']['horizon'] = 4
        if arm == 'coin':
            x['chosen'] = x['moves'][replay.game.coin('turn-course-e1282-b', r, 0)]
        r[arm]['roots'].append(x)
    return r


class Exact(unittest.TestCase):
    def test_memory_and_every_tensor_are_part_of_the_key(self):
        actor = replay.Shared(Actor())
        for field in range(4):
            args = [torch.zeros(4,2) for _ in range(4)]
            args[field][1,0] = 1
            args[field][3,0] = 1
            logits, values, _, hidden = actor(*args[:3], hidden=args[3], compute_belief=False)
            self.assertEqual(values.tolist(), [0,1,0,1])
            self.assertTrue(torch.equal(values, logits[:,0]))
            hidden[0,0] = 2
            self.assertEqual(hidden[2,0], 0.)
        self.assertEqual((actor.seen, actor.unique), (16,8))

    def test_pre_action_selection_and_exact_recheck(self):
        r = fork()
        replay.game.check(r)
        self.assertFalse(scoring.flagged([r])[0])
        different = deepcopy(r)
        different['two']['roots'][0]['earlier']['turn'][1][1] += 1e-8
        affected, stats = scoring.flagged([different])
        self.assertEqual((len(affected), stats['rankings']), (1,1))
        self.assertFalse(scoring.verify_batch([different], [r]))
        with self.assertRaisesRegex(ValueError, 'Nonidentical'):
            scoring.verify_batch([different], [different])
        for replacement in ([], [r,r], [dict(r, grid='a')]):
            with self.assertRaisesRegex(ValueError, 'cohort'):
                scoring.verify_batch([different], replacement)
        different['two']['roots'][0]['earlier']['turn'][1][1] += .01
        with self.assertRaisesRegex(ValueError, 'Large discrepancy'):
            scoring.flagged([different])

    def test_exact_controls_and_trace_needed_even_for_tiny_probability_change(self):
        a = fork()
        b = deepcopy(a)
        a['coin']['roots'][0]['probability'][0] += 1e-8
        self.assertEqual(scoring.flagged([a])[1]['probability_groups'], 1)
        self.assertEqual(scoring.verify_batch([a],[b]), [])
        for arm in replay.game.ARMS:
            b[arm]['winner'] = 'runner'
        with self.assertRaisesRegex(ValueError, 'Divergence'):
            replay.reconcile(a,b)

    def test_recorded_change_requires_a_near_tie_and_keeps_both_outcomes(self):
        a = fork()
        b = deepcopy(a)
        # The first differing choice comes from a tiny difference in a
        # forecast on the two-turn arm. No other action or live menu differs.
        x = a['two']['roots'][0]
        x['paths'][1][1] += 1e-8
        x['chosen'], x['values'] = replay.game.decision(x)
        a['two']['winner'] = 'runner'
        self.assertEqual(replay.reconcile(a,b)['two'], dict(round=0,old='runner',new='corp'))
        x['paths'][1][1] += .02
        x['chosen'], x['values'] = replay.game.decision(x)
        with self.assertRaisesRegex(ValueError, 'continuation'):
            replay.reconcile(a,b)

    def test_same_seed_and_entire_groups_only(self):
        choices = [row(), dict(row(), index=7, corp='hard')]
        config = replay.subset('b', 0, choices)
        self.assertEqual(config['seed'], 'turn-course-e1282-b')
        self.assertEqual([k['index'] for k in config['jobs']], [1]*6+[7]*6)
        for bad in (choices[::-1], choices+choices, [dict(row(), index=16)]):
            with self.assertRaises(ValueError):
                replay.subset('b', 0, bad)


if __name__ == '__main__':
    unittest.main()
