from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from experiment_clock import phases, start


class ClockTest(unittest.TestCase):
    def test_concurrent_gpu_seconds_reconcile_to_one_common_interval(self):
        traces = [dict(games=34560, seconds=120, through_panels_s=160),
                  dict(games=34560, seconds=100, through_panels_s=140)]
        values = phases(traces, 100, 270, 300)
        self.assertEqual([values[k] for k in ('training', 'evaluation', 'other', 'handoff')], [110, 40, 20, 30])
        self.assertEqual(values['games_h'], 34560*3600/200)
        with self.assertRaisesRegex(ValueError, 'Incompatible'):
            phases(traces, 100, 230, 300)
        with self.assertRaises(ValueError):
            phases(traces, 100, 270, 269)

    def test_retry_never_counts_as_a_second_experiment(self):
        lines = ['starting b restored markers 0 123', 'starting a restored markers 0 124']
        self.assertEqual(start(lines, ['a', 'b']), 123)
        for bad in (lines*2, lines[1:], [lines[0], 'starting a restored markers 5 125']):
            with self.assertRaises(ValueError):
                start(bad, ['a', 'b'])


if __name__ == '__main__':
    unittest.main()
