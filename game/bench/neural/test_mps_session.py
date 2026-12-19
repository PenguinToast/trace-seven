"""Private MPS protocol tests. Never import torch, start a process or deliver a signal."""
from contextlib import ExitStack
from copy import deepcopy
import json
import os
from pathlib import Path
import sys
import tempfile
import time
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import mps_session as mps

GPU = 'GPU-12345678-aaaa-cccc-7766-000000000001'
OTHER = GPU[:-1]+'2'


def worker(pid):
    proc = Mock(pid=pid, returncode=None)
    proc.poll.side_effect = lambda: proc.returncode
    proc.wait.side_effect = lambda timeout: proc.returncode
    return proc


class PrivateSession(unittest.TestCase):
    def setUp(self):
        stack = ExitStack()
        self.addCleanup(stack.close)
        self.folder = Path(stack.enter_context(tempfile.TemporaryDirectory(dir=HERE)))
        self.root = self.folder/'private'
        self.pipe = self.root/'pipe'
        self.daemon = worker(271)
        self.procs = [worker(301), worker(302)]
        self.clients, self.commands = [], []
        self.reply = '0'
        self.server = '272'
        self.status = 'ACTIVE'
        self.pidfile = self.pipe/'nvidia-cuda-mps-control.pid'

        def start(cmd, **kw):
            self.assertEqual(cmd, ['/bin/nvidia-cuda-mps-control', '-f'])
            self.assertTrue(kw['start_new_session'])
            self.assertEqual(set(kw['env']), {'PATH', 'LC_ALL', 'LD_LIBRARY_PATH', 'CUDA_VISIBLE_DEVICES',
                                              'CUDA_MPS_PIPE_DIRECTORY', 'CUDA_MPS_LOG_DIRECTORY'})
            self.assertEqual(kw['env']['CUDA_VISIBLE_DEVICES'], GPU)
            self.assertEqual(kw['env']['CUDA_MPS_PIPE_DIRECTORY'], str(self.pipe))
            self.pidfile.write_text('271\n')
            return self.daemon

        def run(cmd, **kw):
            self.assertEqual(cmd, ['/bin/nvidia-cuda-mps-control'])
            self.assertEqual(kw['env']['CUDA_MPS_PIPE_DIRECTORY'], str(self.pipe))
            self.assertEqual(kw['env']['CUDA_MPS_LOG_DIRECTORY'], str(self.root/'log'))
            self.assertTrue(kw['check'] and kw['timeout'] > 0)
            command = kw['input'].strip()
            self.commands.append(command)
            if command == 'quit':
                self.assertFalse(self.clients)
                self.daemon.returncode = 0
                text = ''
            elif command.startswith('terminate_client 272 '):
                pid = int(command.split()[-1])
                self.assertIn(pid, self.clients)
                if self.reply == '0':
                    self.clients.remove(pid)
                text = self.reply
            else:
                text = {'get_server_list': self.server, 'get_server_status 272': self.status,
                        'get_client_list 272': '\n'.join(map(str, self.clients))}[command]
            return SimpleNamespace(stdout=text+'\n', stderr='')

        def kill(group, signal):
            self.assertEqual(signal, 9)
            self.assertNotIn(group, self.clients)
            self.commands.append(f'kill {group}')
            proc, = (p for p in self.procs if group == p.pid)
            proc.returncode = -9

        def private_dir(**kwargs):
            self.root.mkdir()
            return str(self.root)

        def stub(obj, attr, **kw):
            return stack.enter_context(patch.object(obj, attr, **kw))

        stack.enter_context(patch.dict(os.environ, CUDA_VISIBLE_DEVICES=GPU, CUDA_MPS_PIPE_DIRECTORY='/not-ours',
                                       CUDA_MPS_ACTIVE_THREAD_PERCENTAGE='10'))
        stub(mps, 'sys', new=SimpleNamespace(platform='linux'))
        stub(mps.tempfile, 'mkdtemp', side_effect=private_dir)
        stub(mps.shutil, 'which', side_effect=lambda name, path: '/bin/'+name)
        self.launch = stub(mps.subprocess, 'Popen', side_effect=start)
        self.cli = stub(mps.subprocess, 'run', side_effect=run)
        self.kill = stub(mps.os, 'killpg', create=True, side_effect=kill)
        stub(mps.signal, 'SIGKILL', create=True, new=9)
        stub(mps, '_directory', side_effect=lambda p: p.stat().st_ino)
        stub(mps, '_identity', return_value=(271, 1234))
        stub(mps, '_live_child')
        stub(Path, 'samefile', return_value=True)

    def ready(self, enabled=True):
        for slot, proc in enumerate(self.procs):
            row = dict(pid=proc.pid, slot=slot, mps=int(enabled), uuid=GPU, sms=128, driver=12080)
            path = self.folder/f'mps-{slot}.json'
            path.write_text(json.dumps(row))
            path.with_suffix('.ready').touch()
        self.clients = [302, 301] if enabled else []

    def admitted(self, session):
        self.ready(session.enabled)
        session.admit(self.procs, self.folder, time.monotonic()+1)
        self.assertTrue((self.folder/'mps-go').exists())

    def normal(self, enabled):
        with mps.Session(enabled) as session:
            env = session.environment(os.environ)
            self.assertEqual(env['CUDA_MPS_PIPE_DIRECTORY'], str(self.pipe))
            self.assertEqual(self.pipe.exists(), enabled)
            self.assertNotIn('CUDA_MPS_ACTIVE_THREAD_PERCENTAGE', env)
            self.assertEqual(os.environ['CUDA_MPS_PIPE_DIRECTORY'], '/not-ours')
            with self.assertRaises(ValueError):
                session.environment({'CUDA_VISIBLE_DEVICES': OTHER})
            self.admitted(session)
            self.clients.clear()
            for proc in self.procs:
                proc.returncode = 0
            session.reap(self.procs)
            with self.assertRaisesRegex(ValueError, 'unfinished'):
                session.proof()
        self.kill.assert_not_called()
        self.assertFalse(self.root.exists())
        return mps.verify(session.proof(), enabled, GPU)

    def test_control_bypasses_default_and_never_calls_mps(self):
        proof = self.normal(False)
        self.assertFalse(proof['clients'])
        self.launch.assert_not_called()
        self.cli.assert_not_called()
        with self.assertRaises(ValueError):
            mps.verify(dict(proof, daemon=271), False)

    def test_bound_server_and_full_device_identity(self):
        proof = self.normal(True)
        self.assertEqual(proof['clients'], [301, 302])
        self.assertEqual(self.commands[-1], 'quit')
        with self.assertRaises(ValueError):
            mps.verify(proof, True, OTHER)
        for key, value in [('enabled', 1), ('closed', False), ('clients', [301, 301]), ('server', 302)]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                mps.verify(dict(proof, **{key: value}), True)
        for key, value in [('mps', False), ('pid', 399), ('uuid', OTHER), ('driver', 13000),
                           ('sms', 64), ('slot', True)]:
            changed = deepcopy(proof)
            changed['children'][1][key] = value
            with self.subTest(child=key), self.assertRaises(ValueError):
                mps.verify(changed, True)

    def test_never_infer_devices_from_ordinals(self):
        for mask in ('0', 'GPU-12345678', GPU+','+OTHER):
            with patch.dict(os.environ, CUDA_VISIBLE_DEVICES=mask), self.assertRaises(ValueError):
                with mps.Session(True):
                    self.fail()
        self.launch.assert_not_called()

    def test_driver_uses_current_context_for_device_and_mps_status(self):
        fake = Mock()
        raw = bytes.fromhex(GPU[4:].replace('-', ''))

        class Driver:
            def cuCtxGetDevice(self, address):
                address._obj.value = 7
                return 0

            def cuDeviceGetUuid_v2(self, address, dev):
                address._obj[:] = raw
                return 0 if dev.value == 7 else 1

            def cuDeviceGetAttribute(self, address, attr, dev):
                address._obj.value = {133: 1, 16: 128}[attr]
                return 0 if dev.value == 7 else 1

            def cuDriverGetVersion(self, address):
                address._obj.value = 12080
                return 0

        with patch.dict(sys.modules, torch=fake), patch.object(mps.ctypes, 'CDLL', return_value=Driver()):
            self.assertEqual(mps._device(), dict(uuid=GPU, sms=128, driver=12080, mps=1))
            fake.cuda.synchronize.assert_called_once_with()

    def test_partial_spawn_releases_waiter_without_signals(self):
        with mps.Session(True) as session:
            self.server = ''
            proc = self.procs[0]

            def unwind(timeout):
                self.assertTrue((self.root/'abort').is_file())
                proc.returncode = 1
                return 1

            proc.wait.side_effect = unwind
            session.reap([proc])
        self.assertEqual(self.commands, ['get_server_list', 'quit'])
        self.kill.assert_not_called()
        with self.assertRaises(ValueError):
            session.proof()

    def test_missing_client_denies_admission_until_both_are_present(self):
        with mps.Session(True) as session:
            self.ready()
            self.clients.pop()
            with self.assertRaisesRegex(ValueError, 'unmatched'):
                session.admit(self.procs, self.folder, time.monotonic()+1)
            self.assertFalse((self.folder/'mps-go').exists())
            self.clients.clear()
            for proc in self.procs:
                proc.returncode = 1
            session.reap(self.procs)
            self.assertTrue((self.root/'abort').is_file())
        self.kill.assert_not_called()
        with self.assertRaises(ValueError):
            session.proof()

    def test_abnormal_cleanup_requires_actual_cuda_success(self):
        with mps.Session(True) as session:
            self.admitted(session)
            self.procs[0].returncode = 1
            self.clients.remove(301)
            self.reply = '700'
            with self.assertRaisesRegex(ValueError, 'termination failed'):
                session.reap(self.procs)
            self.kill.assert_not_called()
            self.reply = '0'
            session.reap(self.procs)
            self.assertEqual(self.commands[-2:], ['terminate_client 272 302', 'kill 302'])
        self.assertEqual(self.commands[-1], 'quit')
        with self.assertRaises(ValueError):
            session.proof()

    def test_pid_file_swap_prevents_control_and_signals(self):
        with self.assertRaisesRegex(ValueError, 'unverified'):
            with mps.Session(True) as session:
                self.admitted(session)
                self.pidfile.write_text('171')
                with self.assertRaisesRegex(ValueError, 'unverified'):
                    session.reap(self.procs)
        self.assertNotIn('quit', self.commands)
        self.kill.assert_not_called()
        self.assertTrue(self.root.is_dir())

    def test_server_replacement_and_foreign_client_block_cleanup(self):
        with self.assertRaisesRegex(ValueError, 'unknown or replaced'):
            with mps.Session(True) as session:
                self.admitted(session)
                self.clients.append(555)
                with self.assertRaisesRegex(ValueError, 'unverified client'):
                    session.reap(self.procs)
                self.server = '333'
        self.assertFalse(any(k.startswith('terminate') or k == 'quit' for k in self.commands))
        self.kill.assert_not_called()

    def test_non_numeric_responses_are_never_interpreted_as_empty(self):
        for raw in ('301 301', '0', '271-no-server', 'Server disconnected', '1\n4'):
            with self.assertRaises(ValueError):
                mps._pids(raw)

    def test_gate_reports_current_device_and_obeys_abort(self):
        with mps.Session(False) as session, patch.dict(os.environ, session.environment(os.environ)):
            fake = dict(uuid=GPU, mps=0, driver=12080, sms=128)
            (self.root/'abort').touch()
            with patch.object(mps, '_device', return_value=fake), self.assertRaisesRegex(ValueError, 'cancelled'):
                mps.child_ready(self.folder, 0, time.monotonic()+5)
            row = json.loads((self.folder/'mps-0.json').read_bytes())
            self.assertEqual(row, dict(fake, slot=0, pid=os.getpid()))


if __name__ == '__main__':
    unittest.main()
