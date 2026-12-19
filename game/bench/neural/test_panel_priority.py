"""Preserve the original coordinator records when timing the three schedules."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from panel_priority import summarize
from test_panel_overlap_clock import pair


class PriorityClock(unittest.TestCase):
    def test_lower_priority_uses_overlap_clock_in_either_order(self):
        for order in [('overlap', 'nice', 'serial'), ('serial', 'nice', 'overlap')]:
            rows, _ = pair(order)
            runs = {r['mode']: r for r in rows}
            before = deepcopy(runs)
            result = summarize(runs, order, False)
            self.assertEqual(result['nice'], result['overlap'])
            self.assertGreater(result['nice']['update_overlap_s'], 0)
            self.assertEqual(result['serial']['overlap_s'], 0)
            self.assertEqual(runs, before)

    def test_refuse_unpaired_clocks_and_substituted_work(self):
        order = ('overlap', 'nice', 'serial')
        rows, _ = pair(order)
        original = {r['mode']: r for r in rows}
        for key, value in [('mode', 'overlap'), ('panel', [94, 95]), ('unix_start', 1.8e9)]:
            runs = deepcopy(original)
            runs['nice'][key] = value
            with self.assertRaises(ValueError):
                summarize(runs, order, False)
        original['nice']['updates'][0]['decisions'] += 1
        with self.assertRaisesRegex(ValueError, 'decision counts'):
            summarize(original, order, False)


if __name__ == '__main__':
    unittest.main()
