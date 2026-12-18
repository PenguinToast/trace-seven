"""A temporary operator ledger and synthetic provider inventory only."""
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_lease as lease
import cloud_vast as v
from handoff_budget import extend, reallocate


class TransferExtension(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory())).resolve() / '.neural'
        self.now = 1_800_000_000
        self.clock = self.enterContext(patch('time.time', return_value=self.now))
        self.alive = self.enterContext(patch.object(v, 'watching', return_value=True))
        self.old = self.make('a', 41, .77, -28, 2)
        self.new = self.make('b', 42, .76, -1, 5, overlap=41)
        claim = self.old.with_name('claimed.json')
        v._write(claim, lease.ticket(json.loads(self.old.read_bytes()), None, 'pinned', 8))
        self.token = lease.hold_stream(self.old, 'e'*64, 'pinned', claim)
        self.until = self.now + 4 * 3600
        self.rows = [dict(id=i, machine_id=i+1, label='trace7-neural-' + s*32, is_bid=False,
                          actual_status='running', gpu_name='RTX 4090', num_gpus=2,
                          cpu_cores_effective=32, cpu_ram=48000, dph_total=.73)
                     for i, s in ((41, 'a'), (42, 'b'))]
        self.api = Mock(spec=['instances'])
        self.api.instances.return_value = self.rows

    def make(self, name, ident, rate, start, stop, **extra):
        path = self.root / name / ('attempt-' + name*32) / 'lease.json'
        path.parent.mkdir(parents=True)
        record = dict(id=ident, machine=ident+1, label='trace7-neural-' + name*32,
                      market='on-demand', gpu='RTX 4090', gpus=2, observed=True,
                      rate=rate, hourly_limit=rate, submitted=self.now + start * 3600,
                      deadline=self.now + (start + 6) * 3600, **extra)
        v._write(path, record)
        v._write(path.with_suffix('.project'), dict(lease=record, until=self.now + stop * 3600))
        return path

    def files(self):
        return {p: p.read_bytes() for p in self.root.rglob('*') if p.is_file()}

    def attempt(self, **kw):
        return extend(self.api, self.old, self.new, kw.pop('until', self.until), **kw)

    def test_preview_then_extend_only_old_once_no_duplicate_allowances(self):
        before = self.files()
        out = self.attempt()
        self.assertFalse(out['committed'])
        self.assertEqual(before, self.files())
        self.assertAlmostEqual(out['history'], .77*24 + .76)
        self.assertAlmostEqual(out['future'], .77*4 + .76*5)
        self.assertEqual((out['traffic'], out['r2']), (5., 1.))
        self.assertAlmostEqual(out['reserved_24h'], .77*28 + .76*6 + 6)
        self.assertGreater(out['reserved_24h'], 30)
        final = self.attempt(commit=True)
        self.assertEqual(final, dict(out, committed=True))
        self.assertEqual(self.api.instances.call_count, 2)
        project = self.old.with_suffix('.project')
        grant = json.loads(project.read_bytes())
        self.assertEqual(grant['handoff_extension']['previous'], self.now + 7200)
        self.assertEqual(grant['reserved_24h'], out['reserved_24h'])
        self.assertEqual(v.project_deadline(self.old, self.token['lease']), self.until)
        lease.check_stream(self.old, self.token)
        with self.assertRaisesRegex(RuntimeError, 'unextended'):
            self.attempt(until=self.until + 300, commit=True)
        before[project] = project.read_bytes()
        self.assertEqual(before, self.files())

    def close_original(self, when):
        self.attempt(commit=True)
        closed = self.old.with_suffix('.closed')
        closed.write_text(str(when))
        os.utime(closed, (when, when))
        self.api.instances.return_value = self.rows[1:]
        self.clock.return_value = when + 1

    def test_only_unused_compute_can_bridge_back_to_normal_renewal(self):
        self.close_original(self.now + 1200)
        before = self.new.with_suffix('.project').read_bytes()
        proposal = self.now + 6*3600
        quote = reallocate(self.api, self.old, self.new, proposal)
        self.assertEqual(before, self.new.with_suffix('.project').read_bytes())
        self.assertAlmostEqual(quote['extra'], .76)
        self.assertEqual(quote['traffic'], 5)
        self.assertLess(quote['projected_renewal'], 30)
        self.assertLess(quote['reserved_24h'], .77*28 + .76*6 + 6)
        saved = reallocate(self.api, self.old, self.new, proposal, commit=True)
        self.assertEqual(saved, dict(quote, committed=True))
        self.assertEqual(v.project_deadline(self.new, json.loads(self.new.read_bytes())), proposal)
        with self.assertRaises(RuntimeError):
            reallocate(self.api, self.old, self.new, proposal + 60, commit=True)

    def test_no_credit_before_release_or_after_late_release(self):
        self.close_original(self.until - 600)
        before = self.new.with_suffix('.project').read_bytes()
        self.api.instances.return_value = self.rows
        with self.assertRaisesRegex(RuntimeError, 'only the healthy replacement'):
            reallocate(self.api, self.old, self.new, self.now + 6*3600, commit=True)
        self.api.instances.return_value = self.rows[1:]
        with self.assertRaisesRegex(RuntimeError, 'Cannot increase'):
            reallocate(self.api, self.old, self.new, self.now + 6*3600, commit=True)
        self.assertEqual(before, self.new.with_suffix('.project').read_bytes())

    def test_keeps_ordinary_renewal_limit(self):
        self.close_original(self.now + 1200)
        before = self.new.with_suffix('.project').read_bytes()
        with patch.object(v, 'DAILY_LIMIT', 25), self.assertRaisesRegex(RuntimeError, 'daily budget'):
            reallocate(self.api, self.old, self.new, self.now + 6*3600, commit=True)
        self.assertEqual(before, self.new.with_suffix('.project').read_bytes())

    def test_no_unauthorized_expiry_or_renewal_race(self):
        before = self.files()
        for deadline in (self.now + 7200, self.now + 18000, self.now + 18001, float('nan')):
            with self.assertRaises(ValueError):
                self.attempt(until=deadline, commit=True)
        self.clock.return_value += 3600
        with self.assertRaisesRegex(RuntimeError, 'renewal'):
            self.attempt(commit=True)
        self.assertEqual(before, self.files())

    def test_foreign_unhealthy_missing_or_extra_rental_denied(self):
        before = self.files()
        for rows in (self.rows[:1], self.rows + [dict(self.rows[1], id=43)]):
            self.api.instances.return_value = rows
            with self.assertRaises(RuntimeError):
                self.attempt(commit=True)
        for i in (0, 1):
            for change in (dict(label='renamed'), dict(id=47), dict(cpu_ram=20000), dict(machine_id=10),
                           dict(is_bid=True), dict(actual_status='offline'), dict(dph_total=.90)):
                self.api.instances.return_value = self.rows.copy()
                self.api.instances.return_value[i] = dict(self.rows[i], **change)
                with self.assertRaises(RuntimeError):
                    self.attempt(commit=True)
        self.assertEqual(before, self.files())

    def test_unrelated_projects_allowed_but_trace7_and_pinned_ids_count(self):
        unrelated = dict(id=900, label='other-project')
        self.api.instances.return_value = [unrelated, *self.rows]
        self.assertFalse(self.attempt()['committed'])
        for extra in (dict(id=901, label='trace7-neural-' + 'f'*32),
                      dict(unrelated, id=41), dict(unrelated, id=42)):
            self.api.instances.return_value = [unrelated, *self.rows, extra]
            with self.assertRaisesRegex(RuntimeError, 'two handoff rentals'):
                self.attempt(commit=True)

    def test_old_or_new_watchdog_missing_and_wrong_predecessor(self):
        for p in (self.old, self.new):
            self.alive.side_effect = lambda path: path != p
            with self.assertRaisesRegex(RuntimeError, 'supervised'):
                self.attempt(commit=True)
        self.alive.side_effect = None
        project = self.new.with_suffix('.project')
        grant = json.loads(project.read_bytes())
        grant['lease']['overlap'] = 99
        v._write(project, grant)
        v._write(self.new, grant['lease'])
        with self.assertRaisesRegex(RuntimeError, 'replacement'):
            self.attempt(commit=True)

    def test_grants_and_fence_rechecked_after_inventory(self):
        before = self.old.with_suffix('.project').read_bytes()
        for marker in (self.new.with_suffix('.project'), self.old.with_suffix('.stream')):
            raw = marker.read_bytes()
            def change():
                data = json.loads(raw)
                if 'until' in data:
                    data['until'] += 600
                else:
                    data['campaign'] = 'b' * 64
                v._write(marker, data)
                return self.rows
            self.api.instances.side_effect = change
            with self.assertRaises(RuntimeError):
                self.attempt(commit=True)
            marker.write_bytes(raw)
        self.assertEqual(before, self.old.with_suffix('.project').read_bytes())

    def test_third_local_receipt_and_recent_closed_history_count(self):
        other = self.make('c', 45, .9, -10, -4)
        with self.assertRaisesRegex(RuntimeError, 'open rental'):
            self.attempt(commit=True)
        closed = other.with_suffix('.closed')
        closed.touch()
        end = self.now - 3600
        os.utime(closed, (end, end))
        before = self.files()
        with self.assertRaisesRegex(RuntimeError, 'budget'):
            self.attempt(commit=True)
        self.assertEqual(before, self.files())


if __name__ == '__main__':
    unittest.main()
