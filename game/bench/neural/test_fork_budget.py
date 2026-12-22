"""Budget comparisons must not depend on wins, uploads or measurement frequency."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fork_budget as b


def records(wall):
    files = {}
    for count, stamp in wall.items():
        lane = f'lane{(count-1)%2}'
        key = f'{lane}/{(count-1)//2:04d}'
        files[key+'.ready.json'] = json.dumps(dict(wall_s=stamp, files={'.pt': key}))
    return files


class TimedPublication(unittest.TestCase):
    def test_odd_count_keeps_both_siblings_and_requires_both_to_fit(self):
        files = records({440: 90, 441: 92.5, 442: 94, 443: 95, 444: 101, 479: 105, 480: 106})
        row = b.choose([1, 441, 443, 444, 480], files, 100)
        self.assertEqual((row['count'], row['games'], row['seconds']), (443, 443*432, 95))
        self.assertEqual(row['checkpoints'], dict(lane0='lane0/0221', lane1='lane1/0220'))
        self.assertEqual(b.choose([441, 480], files, 100)['fraction'], .925)
        self.assertIsNone(b.choose([444, 480], files, 100))

    def test_exact_boundary_and_absent_match(self):
        self.assertEqual(b.choose([480], records({479: 99, 480: 100}), 100)['count'], 480)
        self.assertIsNone(b.choose([480], records({479: 92, 480: 92.49}), 100))
        with self.assertRaises(ValueError):
            b.choose([479], {}, 100)
        with self.assertRaises(ValueError):
            b.eligible(float('nan'), 100)

    def test_full_snapshot_then_terminal_and_distinct_jobs(self):
        a, z = '1'*64, '2'*64
        lines = [f'a backed up 1 480 {a} 999', f'b backed up 1 460 {a} 200',
                 f'a completed 2 0 {z} 1000']
        self.assertEqual(b.journal(lines, 'a'), [(480, a), (480, z)])
        self.assertEqual(b.journal(lines, 'b'), [(460, a)])
        with self.assertRaises(ValueError):
            b.journal(lines[1:], 'a')
        with self.assertRaises(ValueError):
            b.journal(lines[:1]+[f'a backed up 2 479 {z} 1200'], 'a')


if __name__ == '__main__':
    unittest.main()
