"""Operator gates on matched, cold and warm actor trials."""
import unittest
import actor_cuda_results as reader


def matched(slot):
    timed = reader.TIMED[slot]
    rows = []
    for i in range(5):
        for mode in reader.trial.order(slot, i):
            start = 100*(len(rows)+1)
            extra = {}
            if mode == 'links':
                n = reader.trial.EXPECTED[slot]['ordered']
                extra.update(guard_s=.1, ordered=n, ordinary=timed['observations']-n)
            rows.append(dict(mode=mode, iteration=i, pack_s=.5, graphs=17, before_bytes=5, peak_bytes=9,
                             reserved_bytes=10, unix_start=start, unix_end=start+80,
                             evidence=dict(behavior='0'*64, answers=reader.DRAWS[slot],
                                           upload=timed['upload'], dynamic=timed['dynamic']),
                             wall_s=60 if i == 0 else (2 if mode == 'stock' else 1), **extra))
    return rows


OK = dict(status='passed', reasons=[], pairs=5)


class ActorResultTests(unittest.TestCase):
    def test_exclude_cold_from_both_orders(self):
        for slot in (0, 1):
            result = reader.measurements(slot, matched(slot), OK)
            self.assertEqual(result['speedup'], 2)
            self.assertEqual(result['arms']['links']['voluntary_s'], reader.TIMED[slot]['choices'])

    def test_mismatch_requires_immediate_rejection(self):
        rows = matched(0)
        rows[1]['evidence']['behavior'] = '1'*64
        rejection = dict(status='rejected', reasons=['behavior'], pairs=1)
        self.assertEqual(reader.measurements(0, rows[:2], rejection), rejection)
        for end in (OK, rejection):
            with self.assertRaisesRegex(ValueError, 'mismatch'):
                reader.measurements(0, rows, end)

    def test_incomplete_or_reordered_run(self):
        rows = matched(1)
        for altered in (rows[:-2], rows[1:], [rows[1], rows[0], *rows[2:]]):
            with self.assertRaises(ValueError):
                reader.measurements(1, altered, OK)


if __name__ == '__main__':
    unittest.main()
