"""CPU scorer windows and ordered replica checks, without running a model."""
import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import score_clock as clock


def example():
    arena = dict(games=288, workers=6, parallel=144, neural_steps=100, steps=200, batches=10,
                 max_batch=12, seconds=5, inference_s=3, read_s=1, pack_s=.1)
    return [dict(device='cpu'), dict(arena=arena),
            dict(control_cache_hits=288, control_games=288, challenger_games=288, control_reference='x'),
            dict(side='corp', opponent='guarded', pairs=144),
            dict(side='runner', opponent='guarded', pairs=144), dict(seconds=6, peak_MiB=None)]


class ClockTest(unittest.TestCase):
    def test_cache_miss_does_not_charge_first_arena(self):
        rows = example()
        rows[2]['control_cache_hits'] = 0
        rows.insert(1, dict(arena=dict(rows[1]['arena'], neural_steps=0, batches=0)))
        result = clock.challenger(rows, 'guarded', True)
        self.assertEqual(result['neural_steps'], 100)
        with self.assertRaises(ValueError):
            clock.challenger(rows, 'guarded', False)
        with self.assertRaises(ValueError):
            clock.challenger(rows[:-1], 'guarded', True)

    def test_hard_self_play_reuses_one_control_per_deal_for_both_seats(self):
        rows = example()
        rows[2].update(control_cache_hits=144, control_games=144)
        rows[3]['opponent'] = rows[4]['opponent'] = 'hard'
        a = clock.challenger(rows, 'hard', False)
        exact = b'0\n'*432
        self.assertEqual(clock.paired(a, a, exact, exact)['rows'], 432)
        with self.assertRaisesRegex(ValueError, 'ordered'):
            clock.paired(a, a, exact*2, exact*2)

    def test_rates_use_total_decisions_and_total_arena_seconds(self):
        a = clock.challenger(example(), 'guarded', False)
        b = dict(a, neural_steps=300, seconds=11)
        report = clock.summary([a, b])
        self.assertEqual(report['decisions_per_arena_s'], 25)
        self.assertEqual(report['inference_ms_per_decision'], 15)
        self.assertEqual(report['mean_batch'], 20)

    def test_replica_needs_same_ordered_rows_and_reference(self):
        a = clock.challenger(example(), 'guarded', False)
        data = b'0\n1\n'*288
        self.assertEqual(clock.paired(a, dict(a, seconds=4), data, data)['arena_speedup'], 1.25)
        with self.assertRaises(ValueError):
            clock.paired(a, dict(a, reference='other'), data, data)
        with self.assertRaises(ValueError):
            clock.paired(a, a, data, b'1\n0\n'*288)


if __name__ == '__main__':
    unittest.main()
