"""Count voluntary menu exposure separately from registration and games."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parent))
from catalog_exposure import games, summarize


class Exposure(unittest.TestCase):
    pair = dict(corp=dict(cards={'a':3}),runner=dict(cards={'b':2,'c':1}))

    def test_count_a_print_once_per_game_despite_copies_or_repeated_menus(self):
        rows = games([self.pair]*4,[{'a':[6,4,0],'b':[4,2,1]}]*4)
        result = summarize(rows,{'all':set('abc')})['all']
        self.assertEqual(result['distinct'],dict(registered=3,in_hand=2,offered=2,selected=1))
        self.assertEqual(result['games'],dict(registered=12,in_hand=8,offered=8,selected=4))
        self.assertEqual(result['menus'],dict(in_hand=40,offered=24,selected=4))
        self.assertEqual(result['missed_four'],1)
        self.assertEqual(result['repeated'],1)
        self.assertEqual(rows['c']['in_hand'],0)

    def test_reject_invalid_action_counts_or_foreign_designs(self):
        for bad in ({'d':[1,1,1]}, {'b':[1,0,1]}, {'a':[1,2,0]}, {'b':[1,1,True]}):
            with self.assertRaises(ValueError):
                games([self.pair],[bad])
        with self.assertRaises(ValueError):
            games([self.pair],[])
