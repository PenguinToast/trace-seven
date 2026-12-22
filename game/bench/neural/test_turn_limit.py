"""E1507. Keep terminal result accounting separate from observed play."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from turn_limit_score import LIMIT, split, score


class PartialRow(unittest.TestCase):
    def test_one_missing_terminal_only(self):
        tape = {k:list(range(102)) for k in ('pairs','logs','choices')}
        tape['ends'] = [dict(deal=i, steps=111, winner='runner') for i in range(102)]
        tape['ends'][11].update(winner=None, steps=LIMIT)
        other, prefix = split(tape, 11)
        self.assertEqual(prefix['pair'], 11)
        self.assertEqual(other['ends'][11]['deal'], 11)
        self.assertEqual(other['pairs'][11], 12)
        self.assertEqual(tape['ends'][12]['deal'], 12)
        self.assertEqual(len(other['choices']), 101)
        with self.assertRaises(ValueError):
            split(tape, 12)
        tape['ends'][53].update(winner=None)
        with self.assertRaises(ValueError):
            split(tape, 11)

    def test_offer_time_is_distinct_from_use_time(self):
        turns = [dict(round=1, clicks=4, menus=4, hand=['a','b','c'], offered=['c'],
                      found={'a':2,'b':3}, used={'a':4})]
        logs = [dict(turn=1, menus=4, kinds=[9,12], tv=0, kl=0, alignment=-.05)]
        data, seen = score.opportunities(turns, logs, LIMIT)
        self.assertEqual(seen, {'a','b'})
        self.assertEqual((data['blocked'],data['late'],data['used'],data['late_used']), (2,1,1,0))
        self.assertNotIn('win', data)
        with self.assertRaises(ValueError):
            score.counts(turns,logs,dict(winner=None,steps=LIMIT))
        for broken in (dict(used={'c':4}), dict(used={'b':2}), dict(menus=3), dict(found={'a':1})):
            with self.assertRaises(ValueError):
                score.opportunities([dict(turns[0], **broken)], logs, LIMIT)

    def test_zero_games_and_prefixes_stay_in_opportunity_denominator(self):
        table = {}
        for arm in score.ARMS:
            rows = []
            for i in range(102*score.DRAWS):
                if i == 113:
                    data, seen = score.opportunities([],[],LIMIT)
                    data.update(capped=1)
                else:
                    data, seen = score.counts([],[],dict(winner='corp',steps=90))
                data.update(menus=1, tv=.01 if arm=='hold' else 0.,
                            late=int(i==113 and arm=='hold'))
                rows.append((data, seen))
            table[arm] = rows
        results = score.summarize(table)
        self.assertNotIn('win', results['per_game'])
        self.assertAlmostEqual(results['per_game']['late']['delta'], 1/306)
        self.assertEqual(results['hold']['total']['capped'], 1)


if __name__ == '__main__':
    unittest.main()
