"""The trainer can annotate one seat's copy without changing the other frames."""
import unittest
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from frame_records import enabled, measure, retain


class RetainedTest(unittest.TestCase):
    def test_distinct_moves_results_and_label_tails_leave_wire_intact(self):
        batch = []
        for seat, pieces, actions in ((0, 2, 1), (1, 5, 7), (0, 4, 2)):
            row = np.zeros(52+pieces*33+actions*36, dtype='<i2')
            row[:5] = (pieces, actions, -1, 0, seat)
            row[-pieces:] = -1
            batch.append(dict(row=row.tobytes()))
        earlier = retain(batch)
        later = retain(batch)
        for i, current in enumerate(earlier):
            self.assertTrue(current.flags.c_contiguous and current.flags.writeable)
            self.assertIs(current.base, earlier[0].base)
            for j in range(i):
                self.assertFalse(np.shares_memory(current, earlier[j]))
            current[2:4] = current[1]-1, 1 if current[4] == 0 else -1
            current[-1] = i+17
        del batch[1:]
        self.assertEqual([r[2:5].tolist() for r in earlier], [[0, 1, 0], [6, -1, 1], [1, 1, 0]])
        self.assertEqual(earlier[-1][-1], 19)
        self.assertEqual(batch[0]['row'], later[0].tobytes())
        for r in later:
            self.assertEqual(r[2:4].tolist(), [-1, 0])
            self.assertTrue((r[-int(r[0]):] == -1).all())

    def test_transitions_excluded_and_releases_attributed_to_previous_storage(self):
        events, logs = [[], []], [[], []]
        clock = 0
        for i in range(24):
            transition = i % 3 == 0
            clock += 100 if transition else 5 if enabled(i) else 8
            release = 9 if i == 0 or not enabled(i-1) else 2
            for slot in range(2):
                events[slot].append(dict(event='saved', index=2*i+slot, clock=clock+slot))
                logs[slot].extend([
                    dict(iteration=i, games=432, teacher_free=True, decisions=40),
                    dict(audit_s=.1, verified=432, streamed=True, disputed=[],
                         replayed=[2] if i == 4 and slot == 1 else []),
                    dict(total_s=10, staging_s=1., rollout_s=4., epochs_s=[2., 2.],
                         release=dict(unpack_s=release, unpack_cpu_s=release))])
        out = measure(events, logs)
        for kind, seconds, release, repairs in [('frame', 40, 32, 0), ('row', 64, 144, 1)]:
            row = out[kind]
            self.assertEqual((row['games'], row['voluntary']), (6912, 640))
            self.assertEqual((row['seconds'], row['release_s'], row['repairs']), (seconds, release, repairs))
        logs[0][-2]['verified'] -= 1
        with self.assertRaisesRegex(ValueError, 'Unverified'):
            measure(events, logs)

    def test_odd_row_cannot_shift_next_observation(self):
        with self.assertRaises(ValueError):
            retain([dict(row=bytes(9)), dict(row=bytes(9))])


if __name__ == '__main__':
    unittest.main()
