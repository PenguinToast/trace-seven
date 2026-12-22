"""Checks against creating an advantage by leaking simulated turns across policies."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_course as study
import turn_course_read as scores


def sample():
    return dict(grid='a', index=0, corp='medium', **{
        arm: dict(roots=[], counts={'live': 1}, digest='a'*64, steps=17, kind='terminal', winner='corp')
        for arm in study.ARMS})


def item(**kw):
    return dict(dict(moves=[1, 0], greedy=1, turn=2, round=0, prefix='f'*64, kinds=['a','b'],
                     clicks=4, chosen=1, paths=[[.5, .1], [-.5, -.1]], values=[.3, -.3]), **kw)


class TurnCourse(unittest.TestCase):
    def test_unknown_world_discards_entire_pair_and_never_favors_the_other_arm(self):
        c = item(paths=[[-1., None], [1., 1.]])
        self.assertEqual(study.decision(c), (1, None))
        c['paths'][0] = [1., 1.]
        self.assertEqual(study.decision(c), (1, [1., 1.]))
        c['paths'][0] = [1.]
        with self.assertRaises(ValueError):
            study.decision(c)

    def test_complete_trace_required_without_changing_an_action(self):
        row = sample()
        study.check(row)
        row['next']['winner'] = 'runner'
        with self.assertRaisesRegex(ValueError, 'Divergence'):
            study.check(row)

    def test_same_prefix_exposes_the_same_earlier_forecast(self):
        row = sample()
        x = item()
        row['next']['roots'] = [x]
        y = item(chosen=0, earlier={'next': deepcopy(x['paths'])})
        row['turn']['roots'] = [y]
        self.assertEqual(scores.compare([row], 'next', 'turn')['identical'], 1)
        y['earlier']['next'][1][1] += .1
        with self.assertRaisesRegex(ValueError, 'synthetic paths'):
            scores.compare([row], 'next', 'turn')

    def test_pause_uses_the_requested_runner_landmark(self):
        react = dict(next=True, ownTurn=0)
        later = dict(next=False, ownTurn=1)
        self.assertEqual([study.endpoint(a, react) for a in study.ARMS[3:]], [True, False, False])
        self.assertEqual([study.endpoint(a, later) for a in study.ARMS[3:]], [False, True, False])


if __name__ == '__main__':
    unittest.main()
