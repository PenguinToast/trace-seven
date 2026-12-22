"""Physical coverage and fresh pairings for expanded training."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import catalog_breadth as course


class Breadth(unittest.TestCase):
    def test_rotate_only_opponent_within_edition(self):
        pairs = [dict(corp=dict(index=i, format=g), runner=dict(index=i, format=g))
                 for i, g in enumerate(['lesson']*2+['first']*74+['second']*26)]
        used = set()
        seeds = set()
        for r in range(course.COUNT):
            rows = course.rotate(pairs, r)
            self.assertEqual([p['runner']['index'] for p in rows[:2]], [0, 1])
            self.assertEqual(sorted(p['runner']['index'] for p in rows), list(range(102)))
            for i, p in enumerate(rows):
                self.assertEqual(p['corp'], pairs[i]['corp'])
                self.assertEqual(p['runner']['format'], p['corp']['format'])
                self.assertNotIn(p['seed'], seeds)
                seeds.add(p['seed'])
                if i >= 2:
                    j = p['runner']['index']
                    self.assertNotEqual(i, j)
                    self.assertNotIn((i, j), used)
                    used.add((i, j))
        self.assertEqual(len(used), 800)
        pairs[10]['runner']['format'] = 'second'
        with self.assertRaisesRegex(ValueError, 'Incompatible'):
            course.rotate(pairs, 0)
