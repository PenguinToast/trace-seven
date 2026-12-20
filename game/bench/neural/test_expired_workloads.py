"""Synthetic E815 retirement tests. No network, operator credentials or workers."""
from contextlib import chdir, contextmanager, redirect_stdout
from dataclasses import replace
from io import StringIO
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import expired_workloads as cleanup
from dual_report import digest
import test_archived_workloads


class ClosedAnchor(unittest.TestCase):
    def test_only_explicit_opt_in_with_the_pinned_terminal_report(self):
        fixture = test_archived_workloads.ArchivedWorkloads()
        self.addCleanup(fixture.doCleanups)
        fixture.setUp()
        path = fixture.after/'cost.verified.json'
        path.write_bytes(b'approved')
        self.enterContext(patch.object(cleanup.archived, 'ANCHOR_REPORT', ('cost', 20, digest(b'approved'))))

        def scope():
            return cleanup.archived.inventory(fixture.after, fixture.receipt, fixture.devices, include_anchor=True)

        anchor, prior = scope()
        self.assertEqual((anchor.folder, anchor.size, prior), (fixture.after, 20, fixture.group))
        self.assertEqual(fixture.inventory(), (prior,))
        with self.assertRaisesRegex(ValueError, 'Wrong schedule scope'):
            with fixture.evidence(anchor):
                self.fail('Default accepted anchor')
        path.write_bytes(b'changed')
        with self.assertRaisesRegex(ValueError, 'report'):
            scope()
        self.assertEqual(fixture.inventory(), (prior,))


def preview(g):
    batch = dict(launch=g.launch, token='e'*64, seed=False, committed=False, total_bytes=g.size,
                 slots={k: dict(files=2, bytes=g.size//2, missing=0) for k in ('0', '1')})
    return dict(launch=g.launch, files=4, batches=[batch], committed=False, total_bytes=g.size,
                proof={g.report.name: g.sha})


class Sidecar(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.enterContext(redirect_stdout(StringIO()))
        self.active = cleanup.inputs.ACTIVE.absolute()
        self.active.mkdir(parents=True)
        cleanup.inputs.RECEIPTS.mkdir()
        projects = ['cloud-cost-e803', *cleanup.archived.STUDIES]
        self.groups = [cleanup.archived.Group(Path(p)/'attempt', str(i), 800, Path(f'{i}.verified.json'),
                                               'a'*64, Path('previous'), Path('lease'), ('first', 'second'))
                       for i, p in enumerate(projects)]
        for g in self.groups[1:11]:
            row = preview(g)
            cleanup.inputs._save(self.active/f'{g.project}.workloads.preview.json', row)
            cleanup.inputs._save(self.active/f'{g.project}.workloads.done.json', dict(row, committed=True))

    def test_skip_all_ten_groups_and_preserve_the_original_admission(self):
        before = {p: p.read_bytes() for p in self.active.iterdir()}
        groups = cleanup.pending(self.groups, self.active)
        self.assertEqual(tuple(g.project for g in groups), cleanup.REMAINING)
        calls = []

        @contextmanager
        def locked(*args, reserve):
            self.assertGreaterEqual(reserve, 8_388_608)
            yield [(self.active, 'key')], [], Mock(), 'unused'

        def dispatch(ssh, group, store, guard, preview=None):
            calls.append((group.project, bool(preview)))
            return dict(preview, committed=True) if preview else rows[group.project]

        rows = {g.project: preview(g) for g in groups}
        self.enterContext(patch.object(cleanup.inputs, 'sidecar', locked))
        self.enterContext(patch.object(cleanup, 'scope', return_value=groups))
        self.enterContext(patch.object(cleanup.d, 'archives', return_value={'scratch': Mock()}))
        self.enterContext(patch.object(cleanup, '_schedules', dispatch))
        self.enterContext(patch.object(cleanup.d, 'execute', return_value='999'))
        for _ in range(2):
            self.assertEqual(cleanup.release(None, self.active, 'key', None, None, None, None, None,
                                              Mock(), Mock()), 999)
        self.assertEqual(calls, [(p, b) for p in cleanup.REMAINING for b in (False, True)])
        self.assertEqual(before, {p: p.read_bytes() for p in self.active.iterdir()})

    def test_refuse_changed_handoff_and_unexpected_receipts(self):
        self.groups[2] = replace(self.groups[2], sha='b'*64)
        with self.assertRaisesRegex(RuntimeError, 'schedule receipt'):
            cleanup.pending(self.groups, self.active)
        self.groups[2] = replace(self.groups[2], sha='a'*64)
        (self.active/f'{self.groups[0].project}.workloads.preview.json').touch()
        with self.assertRaisesRegex(RuntimeError, 'Unexpected handoff'):
            cleanup.pending(self.groups, self.active)

    def test_reject_staging_seed_missing_lane_or_unknown_report(self):
        group = self.groups[0]
        for field, value in (('seed', True), ('slots', {}), ('committed', True), ('launch', 'other')):
            row = preview(group)
            row['batches'][0][field] = value
            with self.assertRaisesRegex(RuntimeError, 'inventory'):
                cleanup._inventory(group, row)
        with self.assertRaisesRegex(RuntimeError, 'receipt'):
            cleanup._inventory(group, dict(preview(group), files=5))

    def test_sidecar_cannot_run_on_the_successor(self):
        with self.assertRaisesRegex(RuntimeError, 'live E815'):
            cleanup.release(None, self.active.parent, 'key', None, None, None, None, None, Mock(), Mock())

    def test_evidence_is_reopened_and_zero_readback_is_mandatory(self):
        group = self.groups[0]
        row = preview(group)
        batch, = row['batches']
        targets = {k: {'one': 'a', 'two': 'b'} for k in ('0', '1')}
        evidence = Mock()

        @contextmanager
        def locked(g, store, guard, *, include_anchor):
            self.assertTrue(include_anchor)
            evidence()
            yield [], [(targets, targets, {'0': 400, '1': 400})], row['proof'], guard

        self.enterContext(patch.object(cleanup.archived, 'evidence', locked))
        self.enterContext(patch.object(cleanup.tapes.retire_inputs, '_command', return_value='unused'))
        calls = self.enterContext(patch.object(cleanup.tapes.retire_inputs, '_execute',
                                              side_effect=[batch, batch, dict(batch, committed=True), batch]))
        first = cleanup._schedules(None, group, None, Mock())
        self.assertEqual(first, row)
        with self.assertRaisesRegex(ValueError, 'readback'):
            cleanup._schedules(None, group, None, Mock(), first)
        self.assertEqual(evidence.call_count, 2)
        self.assertEqual([c.args[-1] for c in calls.call_args_list], [None, None, batch['token'], None])


if __name__ == '__main__':
    unittest.main()
