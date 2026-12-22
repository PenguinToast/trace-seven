"""Verify the factorial assignment on real public timing boundaries."""
import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_blocks as b


class AssignmentTest(unittest.TestCase):
    def test_first_round_is_shared_and_the_next_round_crosses_both_choices(self):
        seen = set()
        for index in range(144):
            schedules = {a:[b.roles('test', index, a, t) for t in range(1, 20)] for a in b.ARMS}
            self.assertEqual(schedules['early'], [(0, 0)]*19)
            self.assertEqual(schedules['late'], [(1, 1)]*19)
            for key in ('same', 'both', 'opening', 'follow'):
                for left, right in zip(schedules[key+'0'], schedules[key+'1']):
                    self.assertEqual(right, tuple(1-v for v in left))
            treated = []
            for j, (x, y) in enumerate(schedules['same0']):
                self.assertEqual(x, y)
                values = tuple(schedules[k+'0'][j] for k in ('both', 'opening', 'follow'))
                if values[0] == (x, y):
                    self.assertEqual(values, ((x, x),)*3)
                else:
                    self.assertGreater(j, 0)
                    self.assertEqual((x, x), schedules['same0'][j-1])
                    self.assertEqual(values, ((1-x,1-x), (1-x,x), (x,1-x)))
                    treated.append(j)
            self.assertIn(treated, [list(range(start,19,2)) for start in (1,2)])
            seen.add(treated[0])
        self.assertEqual(seen, {1, 2})

    def test_opener_controls_just_one_choice_and_policy_resumes_until_next_real_opening(self):
        args = ('test', 7)
        turn = next(i for i in (2,3) if b.roles(*args,'opening0',i)[0] != b.roles(*args,'opening0',i)[1])
        game = b.Game(dict(arm='opening0', index=7), None, args[0])
        def act(t, main, forced=False):
            frame = dict(side='runner', branch='live', world=-1, kind='decision', steps=game.step+1,
                         turn=t, main=main, count=1 if forced else 2, row='data')
            return game.act(frame, (0, int(not forced)), 0.5)
        old = act(turn-1, True)
        act(turn, True, True)
        self.assertEqual(act(turn, False), old)
        self.assertEqual(act(turn, True), 1-old)
        self.assertEqual(act(turn, False), old)
        self.assertEqual(act(turn, True), old)
        self.assertEqual(act(turn+1, False), old)
        self.assertEqual(act(turn+2, True), b.roles(*args,'opening0',turn+2)[0])
        self.assertEqual(game.segments, [[0,0],[turn-1,3],[turn,4],[turn+2,1]])

    def test_audited_route_and_coverage(self):
        cfg = b.config('foo', 1, 1)
        rows = []
        for job in cfg['jobs']:
            g = b.Game(job, None, cfg['seed'])
            for step in range(15):
                frame = dict(side='runner', branch='live', world=-1, kind='decision', steps=step,
                             turn=1+step//3, main=True, count=2, row='z')
                g.act(frame, (0,1), .2)
            g.end = dict(steps=15, winner='runner')
            rows.append(g.result())
        self.assertEqual(b.validate(rows, cfg), len(rows)*15)
        self.assertEqual(sorted(i for shard in range(b.SHARDS) for off in b.offsets(shard)
                                for i in range(off, off+b.WIDTH)), list(range(144)))
        a = rows[-1]
        a['route'] = rows[0]['route']
        with self.assertRaises(ValueError):
            b.validate(rows, cfg)


if __name__ == '__main__':
    unittest.main()
