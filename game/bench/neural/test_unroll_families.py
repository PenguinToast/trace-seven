"""Physical registration pairing on the original 16 and 64 row comparison."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import unroll_families as study


class Families(unittest.TestCase):
    def test_swapping_the_second_grid_preserves_family_cancellation(self):
        families = [(x, y) for x in range(12) for y in range(12)]
        key = (40, 'runner', 'hard')
        grids = []
        for i, order in enumerate((families, families[::-1])):
            active = [int(c == 0) for c,_ in order]
            empty = [0]*len(order)
            scores = dict(parent=empty, hard_control=empty,
                          base=active if i else empty, unroll=empty if i else active)
            grids.append(dict(key=str(i), families=order, scores={key:scores}))
        row = dict(update=40, seat='runner', opponent='hard', games=288,
                   wins=dict(parent=0, hard_control=0, base=12, unroll=12),
                   unroll_minus_base=dict(pp=0., net_by_grid=[12,-12]))
        (result,) = study.families([row], grids)
        self.assertEqual(result['estimates']['unroll_minus_base']['crossed95'], [0., 0.])
        self.assertAlmostEqual(result['estimates']['unroll_minus_parent']['pp'], 100/24)
        row['unroll_minus_base']['net_by_grid'].reverse()
        with self.assertRaisesRegex(ValueError, 'direction'):
            study.families([row], grids)


if __name__ == '__main__':
    unittest.main()
