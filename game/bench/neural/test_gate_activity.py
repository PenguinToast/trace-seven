"""Check the boundaries of the sampled GPU crossover against known clocks."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gate_activity as gate
from test_circuit_activity import crossover


class Activity(unittest.TestCase):
    def test_save_windows(self):
        for slot in range(2):
            files, clock = crossover(slot)
            clock['end'] = clock['runs'][1]['events'][-1]['clock']
            blocks = gate.activity.pipe(files, slot, 480, clock)['blocks']
            for interior, size in ((False, 16), (True, 12)):
                spans = gate.windows(clock, blocks, 'large', ('standard', 'large'), interior)
                for key, width in (('large', size), ('standard', 2*size)):
                    self.assertEqual([b-a for a, b in spans[key]], [width]*14)
                self.assertEqual(min(a for v in spans.values() for a, _ in v),
                                 5+64+int(interior)*(2 if slot else 4))
            blocks[0]['seconds'] += .5
            with self.assertRaisesRegex(ValueError, 'Clock'):
                gate.windows(clock, blocks, 'large', ('standard', 'large'), False)

    def test_boundary_polls_and_gap(self):
        readings = [dict(util_pct=u, memory_util_pct=u/2, memory_mib=200+u, power_w=100+u)
                    for u in (0, 50, 100, 0, 10)]
        ticks = [(t//2, dict(t=t, gpu={'d': g})) for t, g in zip((0, 2, 6, 8, 10), readings)]
        polls = gate.activity.Polls(ticks, 'd', 0, 2)
        parts = [(0, 2, 'wide+tail'), (2, 3, 'ppo+tail'), (3, 6, 'verify_credit'),
                 (6, 8, 'ppo'), (8, 9, 'wide+uncertain'), (9, 11, 'finish')]
        profile = gate.profile(polls, readings, parts, [(0, 4), (5, 10)])
        self.assertEqual(profile['total']['samples'], 4)
        self.assertEqual(profile['total']['zero_util_samples'], 2)
        self.assertEqual(profile['total']['unbracketed_s'], 3)
        self.assertEqual(profile['total']['busy_fraction'], .375)
        rows = profile['phases']
        self.assertEqual(rows['play']['samples'], 1)
        self.assertEqual(rows['ppo+play']['memory_util_pct'], 25)
        self.assertEqual(rows['ppo']['power_w'], 200)
        self.assertEqual(rows['uncertain']['memory_mib'], 200)
        self.assertIsNone(rows['verify_credit']['busy_fraction'])
        self.assertIsNone(rows['other']['power_w'])
        readings[1]['memory_util_pct'] = 101
        with self.assertRaisesRegex(ValueError, 'Invalid GPU reading'):
            gate.profile(polls, readings, parts, [(0, 10)])

    def test_reject_unaccounted_time(self):
        for parts, spans in (([(0, 4, 'wide')], [(0, 5)]),
                             ([(0, 5, 'wide')], [(0, 3), (2, 5)]),
                             ([(0, 2, 'ppo'), (3, 5, 'stage')], [(0, 5)])):
            with self.assertRaises(ValueError):
                gate.intersect(parts, spans)


if __name__ == '__main__':
    unittest.main()
