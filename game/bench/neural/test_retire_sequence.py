"""Local fixtures for sharing one outbox across separate checkpoint archives."""
from hashlib import sha256
import json
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from async_cloud import Job, filename
from async_snapshot import _encode
import retire_sequence as retire
from retire_sequence import drained


def encode(rows):
    return _encode(dict(version=1, rows=rows, sha256=sha256(_encode(rows)).hexdigest()))


class SequenceTest(unittest.TestCase):
    def setUp(self):
        self.rows, self.jobs, self.terminal = [], {}, {}
        for i in range(4):
            plan, slot = str(i//2)*64, i % 2
            folder = Path('study-'+str(i//2))/('attempt-'+str(i//2)*32)
            name = 'native-'+str(slot)  # Deliberately repeated across plans.
            scope = dict(job=name, plan_sha256=plan, version=1, run=folder.parent.name)
            self.jobs[plan, name] = Job(plan, slot, slot, dict(name=name), folder, SimpleNamespace(scope=scope))
            for step in (1, 2):
                digest = self.terminal[plan, name] = str(2*i+step)*64
                item = dict(plan=plan, slot=slot, job=name, name=filename(name, step), size=100,
                            terminal=step == 2, digest=digest, step=step,
                            metadata=dict(md5='f'*32, count=step, attempt=folder.name))
                record = dict(complete=step == 2, step=step, sha256=digest)
                self.rows.append(dict(item=item, record=record))

    def check(self, rows):
        drained(encode(rows), self.jobs, self.terminal)

    def test_interleaving_is_valid_but_missing_generation_or_reopen_is_not(self):
        self.check(self.rows[::2] + self.rows[1::2])
        for rows in (self.rows[:-1], self.rows[:4], self.rows + self.rows[:1], self.rows + self.rows[-1:]):
            with self.assertRaises(ValueError):
                self.check(rows)
        self.rows[0]['record'] = None
        with self.assertRaises(ValueError):
            self.check(self.rows)

    def test_completed_snapshots_are_bound_to_their_attempt_slot_and_verified_digest(self):
        for field, value in [('slot', 1), ('plan', '1'*64), ('metadata', self.rows[5]['item']['metadata'])]:
            changed = json.loads(json.dumps(self.rows))
            changed[1]['item'][field] = value
            with self.assertRaises(ValueError):
                self.check(changed)
        self.rows[-1]['item']['digest'] = self.rows[-1]['record']['sha256'] = 'f'*64
        with self.assertRaises(ValueError):
            self.check(self.rows)

    def test_torn_journal_is_invalid_even_when_all_terminal_rows_survive(self):
        data = json.loads(encode(self.rows))
        data['rows'].pop(0)
        with self.assertRaisesRegex(ValueError, 'shared journal'):
            drained(_encode(data), self.jobs, self.terminal)

    def test_only_ancestors_and_never_the_four_recent_staging_bases(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp).resolve()
            receipt = base/'lease'/'attempt'/'lease.json'
            receipt.parent.mkdir(parents=True)
            receipt.write_bytes(b'lease')
            chain, after = [], None
            for i in range(6):
                root = base/f'cloud-{i}'/'attempt'
                root.mkdir(parents=True)
                key = str(i)*64
                chain.append((root, key))
                doc = dict(project=root.parent.name, attempt=root.name, plan=key,
                           lease=sha256(receipt.read_bytes()).hexdigest())
                raw = _encode(dict(doc, after=after))
                (root/'selection.json').write_bytes(raw)
                after = dict(doc, sha256=sha256(raw).hexdigest())
                (root/'deployed.json').write_bytes(_encode(dict(devices=[0, 1], attempt=root.name, key=key)))
            token = dict(claimed=str(root/'claimed.json'))
            selected = retire.linear_inputs(receipt, token, [0, 1], chain)
            self.assertEqual(selected, [(p, k, i == 0) for i, (p, k) in enumerate(chain[:-1])])
            for bad in (chain[:-1], chain[:2]+chain[3:], chain[1:]+chain[:1], chain+chain):
                with self.assertRaises(ValueError):
                    retire.linear_inputs(receipt, token, [0, 1], bad)
            with self.assertRaisesRegex(ValueError, 'deployment'):
                retire.linear_inputs(receipt, token, [1, 0], chain)
            changed = chain[2][0]/'selection.json'
            changed.write_bytes(changed.read_bytes()+b' ')
            with self.assertRaisesRegex(ValueError, 'predecessor'):
                retire.linear_inputs(receipt, token, [0, 1], chain)

    def test_closed_pair_rechecks_preview_and_requires_empty_readback(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp).resolve()/'study-0'/('attempt-'+'0'*32)
            (folder/'outbox').mkdir(parents=True)
            (folder/'uploads.lock').touch()
            (folder/'outbox/uploads.lock').touch()
            (folder/'load.jsonl').write_text('{}')
            (folder/'outbox/uploads.json').write_bytes(encode(self.rows[:4]))
            jobs = [j for (k, _), j in self.jobs.items() if k == '0'*64]
            (folder/'campaign.log').write_text(''.join(
                f'{j.name} completed 2 2 {self.terminal[j.key,j.name]} 0\n' for j in jobs))
            for j in jobs:
                (folder/(j.name+'.tar.gz')).write_bytes(self.terminal[j.key,j.name].encode())
            preview = dict(committed=False, total_bytes=10, token='a'*64)
            done = dict(preview, committed=True)
            def apply():
                return retire.closed_inputs(None, folder, '0'*64, None, guard=lambda: None,
                                            seed=False, preview=preview)
            with patch.object(retire, 'jobs_for', return_value=[[j] for j in jobs]), \
                    patch.object(retire, '_verified'), \
                    patch.object(retire.d, 'digest', side_effect=lambda path: path.read_text()), \
                    patch.object(retire.retire_inputs, 'make'), \
                    patch.object(retire.retire_inputs, '_execute') as dispatch:
                dispatch.side_effect = [dict(preview, token='b'*64)]
                with self.assertRaisesRegex(ValueError, 'preview'):
                    apply()
                dispatch.side_effect = [preview, done, preview]
                with self.assertRaisesRegex(ValueError, 'Incomplete'):
                    apply()
                dispatch.side_effect = [preview, done, dict(preview, total_bytes=0)]
                self.assertEqual(apply(), done)
                (folder/'outbox/uploads.json').write_bytes(encode(self.rows[:3]))
                with self.assertRaisesRegex(ValueError, 'Incomplete'):
                    apply()

    def test_no_dispatch_under_changed_stream_or_held_controller_lock(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp).resolve()
            receipt = base/'lease.json'
            receipt.write_text('{"id": 1}')
            a, b, nxt = (base/k/'attempt' for k in 'abc')
            keys = ['a'*64, 'b'*64, 'c'*64]
            for folder, key in zip([a, b, nxt], keys):
                folder.mkdir(parents=True)
                (folder/'uploads.lock').touch()
                (folder/'deployed.json').write_text(json.dumps(dict(key=key, devices=[0, 1], attempt='attempt')))
                (folder/'load.jsonl').write_text('{}')
            (a/'outbox').mkdir()
            (a/'outbox/uploads.lock').touch()
            (a/'outbox/uploads.json').write_text('{}')
            token = dict(claimed=str(nxt/'claimed.json'), campaign='bound')
            entries = [(folder, SimpleNamespace(launch=key), None, None)
                       for folder, key in zip([a, b], keys)]
            args = (None, receipt, token, None, entries, (nxt, keys[-1]), [0, 1], lambda: None)
            targets = {key: ([['a'], ['b']], {'0': {}, '1': {}}) for key in keys[:2]}
            with patch.object(retire.follow, 'pin_sequence', return_value='bound'), \
                    patch.object(retire.d.lease, 'check_stream') as check, \
                    patch.object(retire, '_verified_targets', return_value=targets), \
                    patch.object(retire.retire_inputs, '_execute') as send:
                with retire.snapshot._claim(b), self.assertRaisesRegex(RuntimeError, 'Cannot claim'):
                    retire.retire(*args)
                check.side_effect = [None, RuntimeError('stream changed')]
                with self.assertRaisesRegex(RuntimeError, 'stream changed'):
                    retire.retire(*args)
                send.assert_not_called()
                check.side_effect = None
                with self.assertRaisesRegex(ValueError, 'Invalid sequence preview'):
                    retire.retire(*args, commit={keys[0]: '1'*64})
                send.assert_not_called()
                self.assertEqual(set(retire.retire(*args)), set(keys[:2]))
                self.assertEqual([call.args[2] for call in send.call_args_list], keys[:2])
                send.reset_mock()
                pins = {key: str(i)*64 for i, key in enumerate(keys[:2])}
                with patch.object(retire.retire_inputs, 'make', side_effect=['left', 'right']) as inputs:
                    retire.retire(*args, inputs_only=True, commit=pins)
                    self.assertEqual([c.args for c in inputs.call_args_list],
                                     [(a.parent, keys[0]), (b.parent, keys[1])])
                    self.assertEqual([c.kwargs for c in inputs.call_args_list],
                                     [dict(seed=False, commit=pin) for pin in pins.values()])
                    self.assertEqual([c.args[1] for c in send.call_args_list], ['left', 'right'])
                send.reset_mock()
                with patch.object(retire.retire_inputs, 'make',
                                  side_effect=lambda *a, **kw: (entries[0][0]/'outbox/uploads.json').write_text('bad')):
                    with self.assertRaisesRegex(ValueError, 'journal changed'):
                        retire.retire(*args, inputs_only=True, commit=pins)
                send.assert_not_called()


if __name__ == '__main__':
    unittest.main()
