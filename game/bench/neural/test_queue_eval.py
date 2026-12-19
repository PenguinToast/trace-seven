"""E488 host checks. No CUDA, model deserialization or simulator processes."""
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
from queue import Empty, Queue
import socket
import sys
import tempfile
import unittest
from unittest.mock import MagicMock, patch
import uuid

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_eval as worker
from queue_eval import panels
from test_paired_panels import fixture, schedule

TOKEN = 'a'*32


def peers():
    if sys.platform.startswith('linux'):
        return socket.socketpair()
    # On Windows socketpair() opens a TCP listener. Exercise the protocol
    # with two in-memory channels even when loopback traffic is blocked.
    def endpoint(sent, received):
        sock = MagicMock()
        sock.__enter__.return_value = sock
        sock.sendall.side_effect = sent.put

        def read(_):
            try:
                return received.get(timeout=sock.settimeout.call_args.args[0])
            except Empty:
                raise TimeoutError from None

        sock.recv.side_effect = read
        return sock

    a, b = Queue(), Queue()
    return endpoint(a, b), endpoint(b, a)


class Rendezvous(unittest.TestCase):
    @unittest.skipUnless(sys.platform.startswith('linux'), 'abstract sockets require Linux')
    def test_live_barriers_survive_reversed_arrival_and_release_the_name(self):
        token = uuid.uuid4().hex

        def lane(slot):
            with worker.connect(slot, token) as peer:
                for phase in ('paired', 'serial', 'done'):
                    worker.barrier(peer, slot, token, 'paired-first', phase)

        with patch.object(worker, 'BARRIER_TIMEOUT', 3), ThreadPoolExecutor(2) as pool:
            for slots in ((1, 0), (0, 1)):
                list(pool.map(lane, slots))

    def test_wrong_device_order_token_step_and_missing_peer_fail(self):
        expected = (0, TOKEN, 'serial-first', 'serial')
        for wrong in (expected, (1, 'b'*32, 'serial-first', 'serial'),
                      (1, TOKEN, 'paired-first', 'serial'), (1, TOKEN, 'serial-first', 'done')):
            a, b = peers()
            with self.subTest(wrong=wrong), a, b, ThreadPoolExecutor(2) as pool:
                replies = [pool.submit(worker.barrier, s, *args) for s, args in ((a, expected), (b, wrong))]
                for reply in replies:
                    with self.assertRaisesRegex(ValueError, 'Mismatched'):
                        reply.result(timeout=2)
        a, b = peers()
        with a, b, patch.object(worker, 'BARRIER_TIMEOUT', .05):
            with self.assertRaises(TimeoutError):
                worker.barrier(a, *expected)

    def test_timeout_and_peer_loss_kill_only_the_new_process_group(self):
        for lost in (True, False):
            a = MagicMock()
            a.recv.return_value = b''
            with (patch.object(worker.select, 'select', return_value=([a] if lost else [], [], [])),
                  patch.object(worker, 'MODE_TIMEOUT', 1 if lost else 0),
                  patch.object(worker.subprocess, 'Popen') as launch,
                  patch.object(worker.signal, 'SIGKILL', 9, create=True),
                  patch.object(worker.os, 'killpg', create=True) as kill):
                proc = launch.return_value
                proc.pid, proc.poll.return_value = 54321, None
                with self.assertRaises(ValueError if lost else TimeoutError):
                    worker.execute(a, 'fake', 'window-a', 'serial')
                self.assertTrue(launch.call_args.kwargs['start_new_session'])
                kill.assert_called_once_with(54321, 9)
                proc.wait.assert_called_once_with(timeout=10)


class Worker(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.addCleanup(os.chdir, Path.cwd())
        os.chdir(tmp.name)
        self.job = 'window-a'
        self.old = Path('old')
        (self.old/'reports').mkdir(parents=True)
        (self.old/'reports/window-a.exit').write_bytes(b'0\n')
        self.weights = self.old/'.neural'/self.job
        for name in panels.PATHS.values():
            path = self.weights/name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(name.encode())
        pins = tuple(panels.file_hash(self.weights/path) for path in panels.PATHS.values())
        self.enterContext(patch.dict(panels.WEIGHTS, {self.job: pins}))
        panels.SOURCE.mkdir(parents=True)
        panels.PAST.parent.mkdir()
        panels.PAST.write_bytes(b'past')

    def test_request_is_bound_to_the_original_device_configuration(self):
        env = dict(CUDA_VISIBLE_DEVICES=worker.DEVICES[0], CUBLAS_WORKSPACE_CONFIG=':4096:8',
                   OMP_NUM_THREADS='2', MKL_NUM_THREADS='2')
        with (patch.dict(os.environ, env), patch.object(worker.shutil, 'which', return_value=str(Path.cwd()/'bun')),
              patch.object(worker, 'ADAPTER', panels.file_hash(Path(panels.__file__)))):
            worker.validate(0, TOKEN, 'serial-first')
            for request in ((1, TOKEN, 'serial-first'), (0, 'bad', 'paired-first'), (0, TOKEN, 'overlap')):
                with self.assertRaises(ValueError):
                    worker.validate(*request)
            os.environ['OMP_NUM_THREADS'] = '10'
            with self.assertRaises(ValueError):
                worker.validate(0, TOKEN, 'paired-first')

    def test_never_replay_an_active_or_unverified_old_checkpoint(self):
        temp = Path.cwd()/'temp'
        (self.old/'active0').touch()
        with self.assertRaisesRegex(ValueError, 'active'):
            worker.stage(temp, 0, self.old)
        (self.old/'active0').unlink()
        (self.weights/'lane0/0039.pt').write_bytes(b'wrong')
        with self.assertRaisesRegex(ValueError, 'Wrong E449 checkpoint'):
            worker.stage(temp, 0, self.old)

    def test_reversed_pair_exports_raw_rows_and_clocks_without_weights_or_old_controls(self):
        rows, checksum = fixture()
        order = 'paired-first'
        old_cache = self.old/'.neural/window-a-controls'
        old_cache.mkdir()
        (old_cache/'unrelated.json').touch()
        observed = []

        def execute(peer, base, job, mode):
            observed.append(mode)
            self.assertEqual(job, self.job)
            root = base/'.neural'/job
            self.assertFalse((base/'.neural/window-a-controls').exists())
            self.assertEqual({p.relative_to(root).as_posix() for p in root.rglob('*') if p.is_file()},
                             set(panels.PATHS.values()))
            for path, data in rows.items():
                target = (base/'.neural/window-a-controls/dev'/path[6:] if path.startswith('cache/')
                          else root/path)
                target.parent.mkdir(exist_ok=True, parents=True)
                target.write_bytes(data)
            clock = schedule(mode)
            (root/'panel-clock.json').write_text(json.dumps(clock))
            for name, times in clock['children'].items():
                (root/name/'clock.json').write_text(json.dumps(times[1:3]))

        a, b = peers()

        def other():
            for phase in ('paired', 'serial', 'done'):
                worker.barrier(b, 1, TOKEN, order, phase)

        with (a, b, patch.object(worker, 'BARRIER_TIMEOUT', 5), ThreadPoolExecutor(1) as pool,
              patch.object(worker, 'validate'), patch.object(worker, 'original', return_value=self.old),
              patch.object(worker, 'connect', return_value=a), patch.object(worker, 'execute', execute),
              patch.dict(panels.ROWS, {self.job: checksum}), patch.object(panels, 'inputs') as inputs):
            future = pool.submit(other)
            report = worker.run(0, TOKEN, order)
            future.result(timeout=5)
            self.assertEqual(inputs.call_count, 2)
            self.assertEqual(observed, ['paired', 'serial'])
            self.assertEqual(report['comparison']['speedup'], 48/29)
            self.assertEqual(report['comparison']['rows'], checksum)
            root = Path('.neural/eval-a')
            self.assertTrue((root/'report.json').is_file())
            self.assertFalse(list(root.rglob('*.pt')))
            for mode in observed:
                read = lambda path: (root/mode/path).read_bytes()
                self.assertEqual(panels.verify_rows(self.job, read)['rows'], checksum)
                self.assertEqual(json.loads(read('panel-clock.json')), schedule(mode))
                self.assertEqual(len([p for p in (root/mode).rglob('*') if p.is_file()]), 50)


if __name__ == '__main__':
    unittest.main()
