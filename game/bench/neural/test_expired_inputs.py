"""Synthetic expired-input handoffs. No worker, external credentials or network."""
from contextlib import chdir, redirect_stdout
from io import StringIO
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import expired_inputs as cleanup


def inventory(slots=cleanup.FAILED_SLOTS, key=cleanup.failed.PLAN):
    return dict(launch=key, slots=slots, seed=True, committed=False, token='a'*64,
                total_bytes=sum(s['bytes'] for s in slots.values()))


class ExpiredInputs(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.enterContext(redirect_stdout(StringIO()))
        cleanup.RECEIPTS.mkdir(parents=True)
        self.guard = Mock()
        self.current = inventory()
        self.done = dict(self.current, committed=True)

    def test_keep_four_recent_staging_bases_across_the_handoff(self):
        launches = [cleanup.failed.PLAN, cleanup.retry.LAUNCH, '3', '4', '5', '6']
        chain = [(Path(f'.neural/cloud-{i}/attempt').absolute(), key) for i, key in enumerate(launches)]
        devices = ['first', 'second']
        for past, key in chain:
            past.mkdir(parents=True)
            cleanup._save(past/'deployed.json', dict(key=key, devices=devices, attempt=past.name))
        nxt = Path('.neural/cloud-next/attempt').absolute()
        nxt.mkdir(parents=True)
        bases = self.enterContext(patch.object(cleanup.follow, 'staging_bases'))
        self.enterContext(patch.object(cleanup.d, 'digest', return_value=cleanup.failed.PINS['claimed.json']))

        def eligible(folder, key, prior):
            token = dict(claimed=str(folder/'claimed.json'))
            return cleanup._eligible(None, token, devices, chain, folder, key, prior)

        bases.return_value = [(p.parent, k) for p, k in reversed(chain[1:-1])]
        self.assertEqual(eligible(*chain[-1], chain[-2][0]), [launches[0]])
        with self.assertRaisesRegex(RuntimeError, 'bases'):
            eligible(nxt, '7', chain[-1][0])
        bases.return_value = [(p.parent, k) for p, k in reversed(chain[2:])]
        self.assertEqual(eligible(nxt, '7', chain[-1][0]), launches[:2])
        with self.assertRaisesRegex(RuntimeError, 'reused'):
            eligible(nxt, launches[0], chain[-1][0])
        with self.assertRaisesRegex(RuntimeError, 'successor'):
            eligible(nxt, '7', chain[-2][0])
        (nxt/'staging.json').touch()
        with self.assertRaisesRegex(RuntimeError, 'unstaged'):
            eligible(nxt, '7', chain[-1][0])

    def failed_worker(self, *rows):
        root = cleanup.failed.FAILED.absolute()
        (root/'outbox').mkdir(parents=True)
        for p in (root, root/'outbox'):
            (p/'uploads.lock').touch()
        self.store = SimpleNamespace(run=root.parent.name, lane='scratch')
        jobs = [[SimpleNamespace(name='shared-a')], [SimpleNamespace(name='shared-b')]]
        self.enterContext(patch.object(cleanup.closed, 'jobs_for', return_value=jobs))
        self.enterContext(patch.object(cleanup, '_failed_scope', return_value=(['pinned'], {})))
        self.enterContext(patch.object(cleanup.retire_inputs, '_command', return_value='unused'))
        self.enterContext(patch.object(cleanup.failed, 'captured', return_value=True))
        self.enterContext(patch.object(cleanup.failed, 'stopped'))
        self.drained = self.enterContext(patch.object(cleanup.failed, 'drained'))
        return self.enterContext(patch.object(cleanup.retire_inputs, '_execute', side_effect=rows))

    def test_previous_two_removed_files_do_not_authorize_missing_third_file(self):
        slots = dict(cleanup.FAILED_SLOTS)
        slots['1'] = dict(files=640, missing=3, bytes=106_652_834)
        calls = self.failed_worker(inventory(slots))
        with self.assertRaisesRegex(RuntimeError, 'expired inputs'):
            cleanup._failed(None, self.store, self.guard, self.current)
        self.assertEqual(calls.call_count, 1)

    def test_changed_r2_data_stops_commit(self):
        calls = self.failed_worker(self.current)
        self.drained.side_effect = [None, RuntimeError('prefix not empty')]
        with self.assertRaisesRegex(RuntimeError, 'prefix not empty'):
            cleanup._failed(None, self.store, self.guard, self.current)
        self.assertEqual(calls.call_count, 1)

    def test_readback_requires_empty_seed_and_both_slots(self):
        calls = self.failed_worker(self.current, self.done, self.current)
        with self.assertRaisesRegex(RuntimeError, 'readback'):
            cleanup._failed(None, self.store, self.guard, self.current)
        self.assertEqual([call.args[-1] for call in calls.call_args_list], [None, 'a'*64, None])

    def test_verifies_failed_job_and_backup_before_every_dispatch(self):
        empty = {s: dict(files=0, bytes=0, missing=row['files']+row['missing'])
                 for s, row in cleanup.FAILED_SLOTS.items()}
        calls = self.failed_worker(self.current, self.current, self.done, inventory(empty))
        preview = cleanup._failed(None, self.store, self.guard)
        self.assertEqual(cleanup._failed(None, self.store, self.guard, preview), self.done)
        self.assertEqual(self.drained.call_count, calls.call_count)
        self.assertEqual(cleanup.failed.stopped.call_count, 2*calls.call_count)

    def test_expired_seed_rejects_live_lane_copies(self):
        row = inventory(cleanup.RETRY_SLOTS, cleanup.retry.LAUNCH)
        cleanup._inventory(row, cleanup.retry.LAUNCH, cleanup.RETRY_SLOTS)
        call = Mock(return_value=dict(row, slots={**row['slots'], '1': dict(files=1, missing=642, bytes=1)}))
        with self.assertRaisesRegex(RuntimeError, 'expired inputs'):
            cleanup._apply('retry', cleanup.retry.LAUNCH, cleanup.RETRY_SLOTS, call, self.guard)
        self.assertFalse(list(cleanup.RECEIPTS.iterdir()))

    def test_completed_receipt_is_never_repeated(self):
        call = Mock(side_effect=[self.current, self.done])
        for _ in range(2):
            cleanup._apply('failed', cleanup.failed.PLAN, cleanup.FAILED_SLOTS, call, self.guard)
        self.assertEqual(call.call_count, 2)
        call.assert_called_with(preview=self.current)

    def test_owner_loss_between_preview_and_commit_requires_inspection(self):
        self.guard.side_effect = [None, RuntimeError('claim lost')]
        call = Mock(return_value=self.current)
        with self.assertRaisesRegex(RuntimeError, 'claim lost'):
            cleanup._apply('failed', cleanup.failed.PLAN, cleanup.FAILED_SLOTS, call, self.guard)
        with self.assertRaisesRegex(RuntimeError, 'partial'):
            cleanup._apply('failed', cleanup.failed.PLAN, cleanup.FAILED_SLOTS, call, self.guard)
        self.assertEqual(call.call_count, 1)


if __name__ == '__main__':
    unittest.main()
