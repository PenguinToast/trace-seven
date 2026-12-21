from pathlib import Path
import sys
import unittest
sys.path.insert(0, str(Path(__file__).resolve().parent))

from context_exposure import exposures, compare


class ContextExposure(unittest.TestCase):
    def test_identity_and_repeated_decks(self):
        x = dict(side='runner', identity='x', cards={'a': 2, 'b': 3, 'c': 1})
        y = dict(x, identity='y')
        counts = exposures([x, dict(x, cards={'c': 2, 'a': 1, 'b': 3}), y], 2)
        self.assertEqual(len(counts), 6)
        self.assertEqual(sum(counts.values()), 9)
        self.assertEqual(counts['x', ('a', 'b')], 2)
        self.assertEqual(counts['y', ('a', 'b')], 1)

    def test_gains_and_losses_do_not_cancel_in_turnover(self):
        result = compare(dict(a=1, b=3), dict(b=2, c=2), dict(a=3, b=1, c=2))
        self.assertEqual(result['control']['dev_only_here'], 3)
        self.assertEqual(result['context']['dev_only_here'], 2)
        self.assertEqual(result['context']['dev_covered'], 3)
        self.assertEqual(result['context']['exclusive_mass'], 2)
        self.assertEqual(result['context']['effective'], 2.)
        self.assertAlmostEqual(result['control']['effective'], 1.6)


if __name__ == '__main__':
    unittest.main()
