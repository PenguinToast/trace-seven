"""Local ledger and fake object-store checks only."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import Mock, call, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_traffic as traffic
from checkpoint_archive import CheckpointArchive


class Reservations(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.receipt = Path(directory.name) / 'lease.json'
        self.budget = traffic.TransferBudget(self.receipt, 10)

    def test_rolling_expiry_across_controller_handoff(self):
        day = traffic.DAY_NS
        with patch.object(traffic.time, 'time_ns', side_effect=[day, day + 5, 2*day - 1, 2*day, 2*day + 4, 2*day + 5]):
            self.assertEqual(self.budget.reserve(6), 6)
            self.assertEqual(self.budget.reserve(4), 10)
            resumed = traffic.TransferBudget(self.receipt, 10)
            with self.assertRaisesRegex(RuntimeError, 'budget'):
                resumed.reserve(1)
            self.assertEqual(resumed.reserve(6), 10)
            with self.assertRaises(RuntimeError):
                resumed.reserve(1)
            self.assertEqual(resumed.reserve(4), 10)

    def test_lane_threads_share_one_limit(self):
        def attempt(_):
            try:
                return traffic.TransferBudget(self.receipt, 10).reserve(2)
            except RuntimeError as error:
                self.assertIn('budget', str(error))
                return 0
        with ThreadPoolExecutor(max_workers=2) as pool:
            self.assertEqual(sorted(pool.map(attempt, range(8))), [0, 0, 0, 2, 4, 6, 8, 10])
        self.assertEqual(self.budget.reserve(0), 10)

    def test_separate_staging_and_upload_processes_share_the_cap(self):
        code = """
from pathlib import Path
import sys, time
sys.path.insert(0, sys.argv[1])
from cloud_traffic import TransferBudget
budget = TransferBudget(Path(sys.argv[2]), 10)
save = budget._save
def slow(data):
    time.sleep(.025)
    save(data)
budget._save = slow
for _ in range(4):
    try:
        print(budget.reserve(2))
    except RuntimeError as exc:
        if 'budget exhausted' not in str(exc):
            raise
        break
"""
        def reserve(_):
            output = subprocess.check_output([sys.executable, '-IBc', code, str(Path(traffic.__file__).parent),
                                              str(self.receipt)], timeout=30)
            return list(map(int, output.split()))
        with ThreadPoolExecutor(max_workers=3) as pool:
            totals = [v for rows in pool.map(reserve, range(3)) for v in rows]
        self.assertEqual(sorted(totals), [2, 4, 6, 8, 10])
        self.assertEqual(self.budget.reserve(0), 10)

    def test_no_authorization_on_bad_accounting_or_failed_write(self):
        for bad in (-1, True, 1.5):
            with self.assertRaises(ValueError):
                self.budget.reserve(bad)
        self.budget.reserve(7)
        with patch.object(traffic.os, 'replace', side_effect=OSError('storage')):
            with self.assertRaises(OSError):
                self.budget.reserve(2)
        self.assertEqual(self.budget.reserve(0), 7)
        with patch.object(traffic.time, 'time_ns', return_value=1):
            with self.assertRaises(RuntimeError):
                self.budget.reserve(1)
        self.budget.path.write_text('[[123,-1]]')
        with self.assertRaises(RuntimeError):
            traffic.TransferBudget(self.receipt).reserve(1)


class ArchiveUsage(unittest.TestCase):
    def setUp(self):
        self.store = CheckpointArchive(Mock(), 'test-bucket', 'checkpoints', 'trial', 'scratch')
        self.listing = self.store.client.list_objects_v2

    def test_sums_other_prefixes_and_orphans_before_refusing_exact_limit(self):
        pages = [
            dict(Contents=[dict(Key='other/orphan', Size=traffic.ARCHIVE_LIMIT - 2)],
                 IsTruncated=True, NextContinuationToken='next'),
            dict(Contents=[dict(Key='checkpoints/job/data', Size=1)], IsTruncated=False),
        ]
        self.listing.side_effect = pages
        self.assertEqual(traffic.check_archive_usage(self.store), traffic.ARCHIVE_LIMIT - 1)
        self.assertEqual(self.listing.call_args_list, [
            call(Bucket='test-bucket', MaxKeys=1000),
            call(Bucket='test-bucket', MaxKeys=1000, ContinuationToken='next'),
        ])
        pages[1]['Contents'][0]['Size'] = 2
        self.listing.side_effect = pages
        with self.assertRaisesRegex(RuntimeError, 'storage'):
            traffic.check_archive_usage(self.store)

    def test_rejects_invalid_or_incomplete_listing(self):
        self.listing.return_value = dict(KeyCount=0, IsTruncated=False)
        self.assertEqual(traffic.check_archive_usage(self.store), 0)
        for page in (dict(IsTruncated=True), dict(IsTruncated=False, KeyCount=1),
                     dict(IsTruncated=False, Contents=[dict(Size=-1)]),
                     dict(IsTruncated=True, NextContinuationToken='loop')):
            self.listing.return_value = page
            with self.assertRaises(RuntimeError):
                traffic.check_archive_usage(self.store)
        self.listing.reset_mock()
        self.listing.side_effect = [dict(IsTruncated=True, NextContinuationToken=str(i)) for i in range(2)]
        with patch.object(traffic, 'MAX_PAGES', 2):
            with self.assertRaisesRegex(RuntimeError, 'page limit'):
                traffic.check_archive_usage(self.store)
        self.assertEqual(self.listing.call_count, 2)


if __name__ == '__main__':
    unittest.main()
