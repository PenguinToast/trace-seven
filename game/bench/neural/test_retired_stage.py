"""E1113. Only settled histories may feed the speculative CPU worker."""
from contextlib import ExitStack
from pathlib import Path
import sys
import unittest
from unittest.mock import Mock

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import retired_stage as stage
from test_credit_stage import sample


def fixture():
    storage, results, histories, _ = sample()
    complete = {(i//2, ('corp', 'runner')[i%2]): [(h[0][0], -.4, .2, np.ones(192, np.float32))]
                for i, h in enumerate(histories)}
    return storage, complete


class Retired(unittest.TestCase):
    def test_retired_subset_survives_reordering_with_live_rows_untouched(self):
        storage, complete = fixture()
        live = complete[0, 'corp'][0][0]
        live[3] = 0
        del complete[0, 'corp']
        batch = stage.submission(complete, [1, 2, 5, 9, 10], storage)
        free = Mock()
        build = Mock(side_effect=[101, 102, 103])
        with ExitStack() as owners:
            result = stage.pack(batch, build, owners, free)
            self.assertEqual(result['handles'], {1: 101, 5: 102, 9: 103})
            self.assertEqual([c.args[1] for c in build.call_args_list], [4, 2, 4])
            self.assertEqual(result['rows'], 10)
            self.assertEqual(result['sequences'][10].returns.tolist(), [1.])
            self.assertEqual(result['sequences'][11].returns.tolist(), [-1.])
            self.assertTrue(live.flags.writeable)
            self.assertFalse(complete[1, 'corp'][0][0].flags.writeable)
            free.assert_not_called()
        self.assertEqual(free.call_count, 3)

    def test_failure_after_first_run_frees_owner(self):
        storage, complete = fixture()
        free = Mock()
        build = Mock(side_effect=[101, None])
        with self.assertRaisesRegex(ValueError, 'Invalid shard'), ExitStack() as owners:
            stage.pack(stage.submission(complete, [1, 4], storage), build, owners, free)
        free.assert_called_once_with(101)

    def test_unsettled_or_replaced_rows_rejected_before_native_call(self):
        storage, complete = fixture()
        build = Mock()
        for ids in ([1, 1], [2, 1], [], [432]):
            with self.assertRaises(ValueError):
                list(stage.intervals(ids))
        old, p, value, h = complete[1, 'corp'][0]
        old[3] = 0
        with self.assertRaisesRegex(ValueError, 'Incomplete rewards'):
            stage.submission(complete, [1], storage)
        old[3] = 1
        complete[1, 'corp'] = [(old.copy(), p, value, h)]
        with self.assertRaisesRegex(ValueError, 'Replaced'), ExitStack() as owners:
            stage.pack(stage.submission(complete, [1], storage), build, owners, Mock())
        build.assert_not_called()


if __name__ == '__main__':
    unittest.main()
