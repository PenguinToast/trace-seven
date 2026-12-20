"""Boundary cases for E812's overlap and completed-game measurements."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_overlap import completed, measure, partition, samples


def lane(start, release, end, verified, admitted, saved):
    window = dict(primary_end=end, verified=verified)
    return dict(events=[dict(clock=start), dict(clock=release, early=window),
                        dict(clock=admitted), dict(clock=saved)])


class ActorOverlap(unittest.TestCase):
    def test_tail_overlaps_next_collector_but_not_entire_verification(self):
        clock = dict(start=0, end=31, runs=[
            lane(1, 4, 7, 9, 10, 16), lane(5, 15, 16, 19, 20, 28)])
        rows = [dict(after_gate_low=1, after_gate_high=1.5, ppo=3)]*2
        spans = partition(clock, rows)
        self.assertEqual(sum(b-a for a, b, _ in spans), 31)
        self.assertIn((5, 7, 'tail+wide'), spans)
        self.assertIn((7, 9, 'verify_credit+wide'), spans)
        self.assertIn((10, 11, 'stage+wide'), spans)
        self.assertIn((11, 11.5, 'uncertain+wide'), spans)
        self.assertIn((11.5, 14, 'ppo+wide'), spans)
        self.assertIn((14, 14.5, 'uncertain+wide'), spans)
        self.assertIn((28, 31, 'outside'), spans)
        clock['runs'][1]['events'][0]['clock'] = 3
        with self.assertRaisesRegex(ValueError, 'overlap'):
            partition(clock, rows)

    def test_finished_rows_exclude_prefixes_of_games_still_playing(self):
        # End ticks are 2, 2, 8, 3 and 5. At tick 3 only five of
        # the nine observed rows belong to completed trajectories.
        lengths = [2, 2, 8, 1, 3]
        self.assertEqual(completed(lengths, 3, 2),
                         dict(released_at=2, tail_frames=5, tail_rows=7, finished_row_share=5/16))
        self.assertEqual(completed(lengths, 3, 1),
                         dict(released_at=1, tail_frames=3, tail_rows=3, finished_row_share=8/16))
        self.assertEqual(completed([3, 3], 2, 1),
                         dict(released_at=0, tail_frames=0, tail_rows=0, finished_row_share=1.))

    def test_gpu_points_and_whole_cpu_intervals_use_different_boundaries(self):
        def tick(t, busy, cpu):
            c = dict(quota_cores=8, usage_usec=cpu*1e6, throttled_usec=t*10000,
                     memory_mib=80, memory_limit_mib=100)
            return dict(t=t, container=c, gpu={'a': dict(util_pct=busy, memory_mib=5, capacity_mib=10)})

        ticks = [tick(0, 0, 0), tick(2, 20, 10), tick(4, 80, 12), tick(5, 10, 16)]
        polls = list(samples(ticks, 'a', 10))
        # [10,12] belongs to the previous CPU phase. The GPU sample
        # at exactly 12 belongs to this one and 15 to the next.
        a = measure([(12, 15)], polls)
        self.assertEqual((a['samples'], a['active_pct'], a['interior_pct']), (2, 50, 80))
        self.assertEqual((a['cpu_intervals'], a['cpu_sampled_s'], a['cpu_cores']), (2, 3, 2))
        self.assertAlmostEqual(a['throttle_s_per_s'], .01)
        self.assertIsNone(measure([(13, 14)], polls)['cpu_cores'])
        for invalid in (tick(9, 50, 20), tick(6, 100, 14), tick(6, 101, 20)):
            with self.assertRaises(ValueError):
                list(samples([ticks[-1], invalid], 'a', 10))


if __name__ == '__main__':
    unittest.main()
