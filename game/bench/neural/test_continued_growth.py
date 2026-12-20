"""Checks for the paired, concurrent ordinary Scratch curve."""
from dataclasses import replace
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from choice_temperature import stats
import continued_growth as growth
from scorecard import Deal


def segment(seconds, games):
    arms = {name: dict(games=games, decisions=100*games) for name in 'ab'}
    return dict(seconds=seconds, games=2*games, decisions=200*games, learners=arms)


class Growth(unittest.TestCase):
    def test_untrusted_training_clock_cannot_change_learning_rates(self):
        with TemporaryDirectory() as tmp:
            stage = replace(growth.STAGES[-1], root=Path(tmp))
            (stage.root/'ordinary.log').write_text('{"games":124416,"seconds":1}')
            with self.assertRaisesRegex(ValueError, 'Changed training report'):
                growth.check_run(stage, None, {})

    def test_concurrent_training_time_and_total_games_have_different_denominators(self):
        first, second = segment(900, 10000), segment(2700, 30000)
        cost = growth.budget([first, second])
        self.assertEqual(cost['games_h'], 80000)
        self.assertEqual(cost['voluntary_by_arm'], dict(a=4000000, b=4000000))
        row = dict(games=100, before=50, after=42, delta=-.08, hard_control=55,
                   gained=11, lost=19, caps=[0, 1], paired95=[-.13, -.03])
        out = growth.rates(row, cost)
        self.assertEqual(out['paired95_pp'], [-13., -3.])
        self.assertEqual(out['pp_per_10k_each'], -2)
        self.assertEqual(out['pp_per_10k_total'], -1)
        self.assertEqual(out['pp_per_gpu_hour'], -8)
        second['learners']['b']['games'] -= 1
        with self.assertRaisesRegex(ValueError, 'exposure'):
            growth.budget([first, second])

    def test_reversing_an_earlier_gain_is_not_a_new_cumulative_loss(self):
        def panel(won):
            return [Deal((i, i), (), (), {('net', 'hard'): 'corp' if i in won else 'runner',
                                         ('hard', 'hard'): 'corp'}) for i in range(4)]

        # Opening 1 flips twice. Direct intervals must use only the change on opening 2.
        start, middle, end = panel({0}), panel({0, 1}), panel({0, 2})

        def paired(name, points, field):
            return stats(points['control'], points[name], 'corp', ('hard',))

        with patch.object(growth.scoring, 'report', side_effect=paired):
            stage, direct = growth.outcomes('extended', start, middle, end, {})
        self.assertEqual((stage['gained'], stage['lost']), (1, 1))
        self.assertEqual((direct['gained'], direct['lost']), (1, 0))
        self.assertEqual(direct['paired95'], stats(start, end, 'corp', ('hard',))['paired95'])


if __name__ == '__main__':
    unittest.main()
