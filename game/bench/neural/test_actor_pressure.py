"""E1074. Test the observable boundaries and counterfactual gate extremes."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_pressure as actor


class ActorPressure(unittest.TestCase):
    def test_primary_before_repair_and_handoff_after_refills(self):
        lengths = {'x.provisional.json': [1]*383+[5]+[2]*48,
                   'x.disputed.json': [2]*432, 'x.choices.json': [3]*432}
        arena = dict(workers=1, parallel=384, games=432, max_batch=384, batches=5, neural_steps=484)
        handoff = dict(released_at=1, tail_rows=2, tail_frames=2)
        self.assertEqual(actor.widths('x', lengths, arena, handoff), ([384, 49, 49], [1, 1]))
        with self.assertRaisesRegex(ValueError, 'Wrong handoff'):
            actor.widths('x', lengths, arena, dict(handoff, tail_rows=3))
        del lengths['x.provisional.json']
        with self.assertRaisesRegex(ValueError, 'Wrong primary'):
            actor.widths('x', lengths, arena, handoff)

    def test_simultaneous_actors_charge_wall_once_and_keep_ppo_uncertain(self):
        spans = [(1, 2, 'tail+wide'), (2, 3, 'uncertain+wide'), (3, 6, 'ppo+wide'), (6, 9, 'tail')]
        self.assertEqual(actor.pressure(spans), {
            'play': {'tail+wide': 1, 'tail': 3}, 'ppo+play': {'wide': 3}, 'uncertain': {'wide': 1}})
        self.assertEqual(actor.seconds(spans, 1.5, 5), {'play': .5, 'ppo+play': 2, 'uncertain': 1})
        with self.assertRaisesRegex(ValueError, 'Incomplete actor'):
            actor.seconds(spans, 0, 2)

    def test_component_savings_share_one_budget_across_handoff(self):
        # Five units of inference. At least two must precede the handoff.
        self.assertEqual(actor.cost_bounds(5, 8, 11), (2, 5))
        step = actor.gates.Step(0, 8, 3, 1, 1, 1)
        early = actor.accelerate(step, 5, .5, wide_first=True)
        late = actor.accelerate(step, 5, .5, wide_first=False)
        self.assertEqual((early.collector, late.collector), (5.5, 7))
        self.assertEqual(early.collector+early.tail, 8.5)
        self.assertEqual(late.collector+late.tail, 8.5)
        # Earlier release helps the next lane without double-counting the cut.
        for middle in (2, 3, 4, 5):
            trial = actor.gates.Step(0, 8-middle/2, 3-(5-middle)/2, 1, 1, 1)
            def replay(first):
                return actor.gates.elapsed([first, step], [0, 0])
            self.assertLessEqual(replay(early), replay(trial))
            self.assertLessEqual(replay(trial), replay(late))
        self.assertLess(replay(early), replay(late))
        with self.assertRaises(ValueError):
            actor.accelerate(step, 12, .5, wide_first=True)


if __name__ == '__main__':
    unittest.main()
