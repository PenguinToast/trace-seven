"""E570 compares each frozen parent's two sampling settings on the same deals."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from choice_temperature import stats, timings
from scorecard import Deal, FINAL


class ChoiceTemperatureTest(unittest.TestCase):
    def test_paired_nonwins_and_flips_are_specific_to_seat_and_opponent(self):
        def deal(corp, medium, past):
            outcomes = {('net', 'hard'): corp, ('medium', 'net'): medium, ('past', 'net'): past,
                        ('hard', 'hard'): 'corp', ('medium', 'hard'): 'runner', ('past', 'hard'): 'corp'}
            return Deal((), (), (), outcomes, {k: 100 for k, v in outcomes.items() if v is None})

        old = [deal('runner', None, 'runner'), deal('corp', 'corp', 'corp')]
        new = [deal('corp', 'runner', None), deal(None, 'runner', 'corp')]
        corp = stats(old, new, 'corp', ('hard',))
        self.assertEqual((corp['gained'], corp['lost'], corp['caps'], corp['hard_control']), (1, 1, [0, 1], 2))
        runner = stats(old, new, 'runner', ('medium', 'past'))
        self.assertEqual((runner['games'], runner['before'], runner['after'], runner['hard_control']), (4, 1, 2, 2))
        self.assertEqual((runner['gained'], runner['lost'], runner['caps']), (2, 1, [1, 1]))
        self.assertEqual(runner['delta'], .25)
        # The first deal gained one win and lost another. Its net change is zero.
        self.assertAlmostEqual(runner['paired95'][1], .25 + 1.95996398454 * .25)

    def test_cache_reuse_requires_all_controls_and_all_live_challengers(self):
        controls = {r: str(i) * 64 for i, r in enumerate(FINAL)}
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)

            def write(rival, warm, seconds=1.5, **changes):
                n = 144 if rival == 'hard' else 288
                cache = dict(control_cache_hits=n if warm else 0, control_games=n,
                             challenger_games=288, control_reference=controls[rival])
                rows = [dict(device='cpu', prints=613), cache | changes, dict(seconds=seconds)]
                (folder/(rival+'.log')).write_text('\n'.join(map(json.dumps, rows)))

            for warm in (False, True):
                for rival in FINAL:
                    write(rival, warm)
                self.assertEqual(timings(folder, warm, controls), 6.)
                with self.assertRaises(ValueError):
                    timings(folder, not warm, controls)
            for change in (dict(control_cache_hits=287), dict(challenger_games=287),
                           dict(control_reference=controls['medium']), dict(seconds=-1)):
                write('past', True, **change)
                with self.assertRaises(ValueError):
                    timings(folder, True, controls)


if __name__ == '__main__':
    unittest.main()
