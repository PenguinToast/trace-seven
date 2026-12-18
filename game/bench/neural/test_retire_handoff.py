"""Exercise retirement with temporary receipts and no live commands."""
from contextlib import redirect_stdout
import io
import json
from pathlib import Path
import shlex
import sys
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import retire_handoff as r
import test_handoff_budget as budget


GPU = [f'GPU-{c*8}-{c*4}-{c*4}-{c*4}-{c*12}, NVIDIA GeForce RTX 4090, 0, 2' for c in 'ab']


class Retirement(unittest.TestCase):
    make = budget.TransferExtension.make
    files = budget.TransferExtension.files

    def setUp(self):
        budget.TransferExtension.setUp(self)
        self.enterContext(patch('time.sleep'))
        self.plans = []
        self.remote = {}
        for group in ('alpha', 'beta'):
            path = self.root / group
            path.mkdir()
            archive = path / 'inputs.tar.gz'
            archive.write_bytes(b'tiny pinned test inputs')
            names = [group + suffix for suffix in ('-one', '-two')]
            jobs = [dict(name=j, args=['.neural/work-source/bench/neural/scale.py'],
                         outputs=['.neural/' + j]) for j in names]
            manifest = dict(version=1, image=r.dual.IMAGE, inputs=r.dual.digest(archive), jobs=jobs)
            (path / 'jobs.json').write_text(json.dumps(manifest))
            (path / 'lanes.json').write_text(json.dumps([[j] for j in names]))
            _, key, _ = r.dual.plan(path)
            self.plans.append((path, key))
            for slot, name in enumerate(names):
                directory = r.dual.directory_for(key, str(slot))
                local = path / str(slot)
                self.remote[directory] = local
                (local / 'reports').mkdir(parents=True)
                (local / 'jobs.json').write_bytes((path / 'jobs.json').read_bytes())
                (local / 'reports' / (name + '.exit')).write_bytes(b'0\n')
        self.verify = Mock(return_value=True)
        self.stopped = Mock(return_value=True)
        self.api = Mock(spec=['instances', 'call'])
        self.rows.append(dict(id=81, label='unrelated'))
        self.api.instances.side_effect = lambda: list(self.rows)
        self.api.call.side_effect = self.remove
        self.ssh = Mock()
        self.transport = self.ssh.get_transport.return_value
        self.transport.get_remote_server_key.return_value.fingerprint = 'pinned'
        self.connect = self.enterContext(patch.object(r.v, 'connect', return_value=self.ssh))
        self.devices, self.process = '\n'.join(GPU), ''
        self.enterContext(patch.object(r.dual, 'execute', side_effect=self.execute))

    def remove(self, method, target, arguments):
        self.assertEqual((method, target, arguments), ('DELETE', 'instances/41', {}))
        self.rows.pop(0)

    def execute(self, ssh, cmd):
        self.assertIs(ssh, self.ssh)
        if cmd.startswith('nvidia-smi --query-compute-apps='):
            return self.process
        if cmd.startswith('nvidia-smi --query-gpu='):
            return self.devices
        python, flags, option, source, args = shlex.split(cmd)
        self.assertEqual((python, flags, option, source), ('python', '-IBS', '-c', r._CHECK))
        # Run the fixed, read-only inspector against a disposable mirror.
        rows = [(str(self.remote[d]), sha, names) for d, sha, names in json.loads(args)]
        with patch.object(sys, 'argv', ['-c', json.dumps(rows)]), redirect_stdout(io.StringIO()) as stdout:
            exec(r._CHECK, {})
        return stdout.getvalue().strip()

    def retire(self, **overrides):
        opts = dict(commit=True, old_id=41, new_id=42, host='pinned', campaign=self.token['campaign'],
                    plans=self.plans, verify=self.verify, stopped=self.stopped)
        return r.retire(self.api, self.old, self.new, **(opts | overrides))

    def test_preview_then_release_original_only_with_exact_pins(self):
        before = self.files()
        outcome = self.retire(commit=False)
        self.assertFalse(outcome['retired'])
        self.assertEqual(outcome['jobs'], ['alpha-one', 'alpha-two', 'beta-one', 'beta-two'])
        self.assertEqual(before, self.files())
        self.api.call.assert_not_called()
        self.assertTrue(self.retire()['retired'])
        self.connect.assert_called_with(self.api, self.token['lease'], self.old,
                                        reconnect=True, fingerprint='pinned')
        self.api.call.assert_called_once_with('DELETE', 'instances/41', {})
        self.assertTrue(self.old.with_suffix('.closed').is_file())
        self.assertEqual([row['id'] for row in self.rows], [42, 81])
        for path, data in before.items():
            self.assertEqual(path.read_bytes(), data)
        self.assertFalse(self.new.with_suffix('.closing').exists())

    def test_caller_must_explicitly_verify_and_confirm_shutdown(self):
        for callback in ('verify', 'stopped'):
            for val in (False, 1, None):
                with self.assertRaises(RuntimeError):
                    self.retire(**{callback: Mock(return_value=val)})
        with self.assertRaises(RuntimeError):
            self.retire(verify=Mock(side_effect=RuntimeError('archive mismatch')))
        self.connect.assert_not_called()
        self.api.call.assert_not_called()

    def test_wrong_plans_ids_host_campaign_inventory_or_connection(self):
        for change in (dict(old_id=42, new_id=41), dict(host='other'), dict(new_id=2),
                       dict(campaign='c'*64), dict(plans=self.plans[:1]),
                       dict(plans=[(self.plans[0][0], 'a'*64)])):
            with self.assertRaises((ValueError, RuntimeError)):
                self.retire(**change)
        self.rows.append(dict(id=82, label='trace7-neural-' + 'b'*32))
        with self.assertRaisesRegex(RuntimeError, 'only the two'):
            self.retire()
        self.rows.pop()
        self.connect.assert_not_called()
        self.transport.get_remote_server_key.return_value.fingerprint = 'other'
        with self.assertRaisesRegex(RuntimeError, 'SSH host'):
            self.retire()
        self.ssh.close.assert_called_once()
        self.api.call.assert_not_called()

    def test_ambiguous_nonzero_missing_busy_or_wrong_deployment(self):
        for folder in self.remote.values():
            marker, = (folder / 'reports').glob('*.exit')
            for bad in (b'1\n', b'0\n0', b''):
                marker.write_bytes(bad)
                with self.assertRaisesRegex(RuntimeError, 'worker exit'):
                    self.retire()
            marker.unlink()
            with self.assertRaisesRegex(RuntimeError, 'worker exit'):
                self.retire()
            marker.write_bytes(b'0\n')
        for flag in ('active0', 'active1'):
            (folder / flag).touch()
            with self.assertRaisesRegex(RuntimeError, 'directory'):
                self.retire()
            (folder / flag).unlink()
        (folder / 'jobs.json').write_bytes(b'other')
        with self.assertRaisesRegex(RuntimeError, 'directory'):
            self.retire()
        self.api.call.assert_not_called()

    def test_both_gpus_clean_and_identifiable(self):
        for rows in ([GPU[0]], [GPU[1], GPU[1]], [GPU[0], GPU[1].replace('4090', '5090')],
                     [GPU[0], GPU[1].replace(', 0,', ', 1,')], [GPU[0], GPU[1] + '56']):
            self.devices = '\n'.join(rows)
            with self.assertRaises(RuntimeError):
                self.retire()
        self.devices, self.process = '\n'.join(GPU), '12345'
        with self.assertRaisesRegex(RuntimeError, 'GPU processes'):
            self.retire()
        self.api.call.assert_not_called()

    def test_last_check_refuses_lost_watchdog_controller_or_expired_grant(self):
        self.stopped.side_effect = [True, True, False]
        with self.assertRaisesRegex(RuntimeError, 'controller'):
            self.retire()
        self.stopped.side_effect = None
        self.verify.side_effect = lambda: setattr(self.alive, 'return_value', False) or True
        with self.assertRaisesRegex(RuntimeError, 'supervised'):
            self.retire()
        self.alive.return_value = True
        self.verify.side_effect = lambda: setattr(self.clock, 'return_value', self.now + 7200) or True
        with self.assertRaisesRegex(RuntimeError, 'supervised|deadline'):
            self.retire()
        self.api.call.assert_not_called()

    def test_delete_guard_and_final_inventory(self):
        self.api.call.side_effect = None
        with self.assertRaisesRegex(RuntimeError, 'Refusing'):
            r._OldOnly(self.api, self.token['lease']).call('DELETE', 'instances/42', {})
        with patch.object(r.v, 'release', side_effect=lambda *_: self.old.with_suffix('.closed').touch()):
            with self.assertRaisesRegex(RuntimeError, 'confirm'):
                self.retire()
        self.api.call.assert_not_called()


if __name__ == '__main__':
    unittest.main()
