"""Check actor replay coverage, order, byte counts and paired cold/warm timing."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_results as report


def example(slot):
    shape = report.SHAPES[slot]
    proof = dict(workload=f'.neural/native-c2/scratch/{slot:04d}.json', games=432,
                 steps=shape['steps'], complete=432, recovered=shape['recovered'], rows=shape['rows'],
                 unsupported=[], mismatched=[], regressions=[], seconds=1.)
    result = [
        dict(checkpoint='a'*64, teacher_free=True, profile='manual-compact-6-pass',
             cuda_graphs=True, device='cuda'),
        dict(replay=proof, selected_games=432, frames=shape['frames'], selected_rows=shape['rows'],
             seats=864, registrations=shape['registrations']),
        dict(allocation_s=.1, setup_bytes=64*(shape['registrations']+1))]
    for iteration, wall in enumerate((30., 4., 6.)):
        modes = ('stock', 'compact')
        for mode in (reversed(modes) if (iteration == 1) != bool(slot) else modes):
            seconds = wall - int(mode == 'compact')
            result.append(dict(iteration=iteration, mode=mode, digest='b'*64, fallback=shape['fallback'],
                               upload_bytes=shape[mode], readback_bytes=shape['readback'],
                               pack_s=.7, wall_s=seconds, rows_s=shape['rows']/seconds))
    return result


class ActorResults(unittest.TestCase):
    def test_counterbalanced_cold_and_warm(self):
        for slot, job in enumerate(report.actor_plan.jobs()[0]):
            self.assertEqual('--reverse' in job['args'], bool(slot))
            data = report.benchmark(example(slot), slot, 'a'*64)
            self.assertEqual(data['timings']['stock']['cold_s'], 30.)
            self.assertEqual(data['timings']['compact']['warm_s'], [3., 5.])
            self.assertEqual(data['warm_reduction_pct'], 20.)

    def test_reject_lost_recovery_or_unmatched_timing(self):
        for index, key, value in [(0, 'teacher_free', False), (0, 'checkpoint', 'c'*64),
                                  (1, 'selected_rows', 1), (2, 'setup_bytes', 0), (3, 'mode', 'stock'),
                                  (4, 'digest', 'c'*64), (5, 'fallback', 0), (6, 'upload_bytes', 123),
                                  (7, 'readback_bytes', 456), (8, 'rows_s', 1.), (8, 'wall_s', float('nan'))]:
            with self.subTest(index=index, key=key), self.assertRaises(ValueError):
                records = example(1)
                records[index][key] = value
                report.benchmark(records, 1, 'a'*64)
        for key, value in [('recovered', 0), ('complete', 431), ('mismatched', [4])]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                records = example(1)
                records[1]['replay'][key] = value
                report.benchmark(records, 1, 'a'*64)
