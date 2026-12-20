"""E839 candidate admission and seat-matched controls on synthetic data."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import natural_panels as trial
from scorecard import Deal


class NaturalPanels(unittest.TestCase):
    def test_require_two_distinct_verified_endpoints(self):
        def records(a, b, length=24):
            return {arm: dict(checkpoints=['0']*(length-1)+[sha]) for arm, sha in zip('ab', (a, b))}

        previous = dict(parent=dict(a='parent'), control=dict(b='ordinary'))
        fit = Path('fit')
        with patch.object(trial.panels.training, 'digest', side_effect=lambda p: p.parent.name[0]):
            point = trial.candidate(fit, records('a', 'b'), previous)
            self.assertEqual(point.checkpoint('b'), fit/'b-graph'/'0023.pt')
            for data in (records('a', 'b', 23), records('b', 'a'), dict(a={})):
                with self.assertRaises(ValueError):
                    trial.candidate(fit, data, previous)
        for duplicate in ('a', 'parent', 'ordinary', trial.panels.PAST_SHA):
            with patch.object(trial.panels.training, 'digest', side_effect=['a', duplicate]):
                with self.assertRaisesRegex(ValueError, 'repeated candidate endpoint'):
                    trial.candidate(fit, records('a', duplicate), previous)

    def test_replace_only_evaluated_seat_and_keep_rivals_paired(self):
        def deal(winner):
            outcome = {}
            for rival in trial.FINAL:
                outcome['net', rival] = outcome[rival, 'net'] = winner
                outcome['hard', rival] = outcome[rival, 'hard'] = 'corp'
            return Deal(('c', 'r'), (), (), outcome)

        data = trial.hard_reference({'a': [deal('corp')], 'b': [deal('runner')]})
        self.assertEqual(data['a']['corp']['hard']['wins'], 1)
        self.assertEqual(data['b']['runner']['hard']['wins'], 1)
        for seat, control in (('corp', 6), ('runner', 0)):
            group = data['combined'][seat]['transfer']
            self.assertEqual((group['deals'], group['games'], group['wins'], group['hard_wins']),
                             (2, 6, 3, control))
            self.assertIsNotNone(group['paired95'])


if __name__ == '__main__':
    unittest.main()
