"""Validate the two placements of decay on an identical sequence of observations."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import prompt_trace as trace


class PromptTrace(unittest.TestCase):
    def test_both_clocks_preserve_total_log_attenuation(self):
        import math
        self.assertAlmostEqual(math.log(trace.CLICK)*trace.MAIN + math.log(trace.PROMPT)*trace.OTHER,
                               math.log(.8)*(trace.MAIN+trace.OTHER))
        self.assertTrue(0 < trace.CLICK < .8 < trace.PROMPT < 1)
        self.assertEqual(trace.forecast([], -1), (-1., -1., -1.))

    def test_same_through_next_main_different_internal_forecasts(self):
        # Root -> prompt -> next main -> outcome. The two rates multiply to
        # the same weight on the final increment, while the first differs.
        tape = [(1, False, -.2), (2, True, .4)]
        a, b = trace.CLICK, trace.PROMPT
        ordinary, incoming, outgoing = trace.forecast(tape, 1)
        self.assertAlmostEqual(ordinary, -.2+.8*.6+.8**2*.6)
        self.assertAlmostEqual(incoming, -.2+b*.6+a*b*.6)
        self.assertAlmostEqual(outgoing, -.2+a*.6+a*b*.6)

    def test_terminal_before_main_and_pure_main(self):
        _, incoming, outgoing = trace.forecast([(4, False, 0.)], -1)
        self.assertEqual((incoming, outgoing), (-trace.PROMPT, -trace.CLICK))
        _, incoming, outgoing = trace.forecast([(4, True, 0.)], 1)
        self.assertEqual(incoming, outgoing)


if __name__ == '__main__':
    unittest.main()
