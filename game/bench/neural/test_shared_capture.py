"""Exercise the E698 handoffs on CPU with two real Python threads."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from pathlib import Path
import sys
import threading
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arena
import inference
import native_resume
import ppo_graph
from shared_capture import SharedDevice


class Stream:
    device = 'fake'

    def __init__(self, index):
        self.cuda_stream = index

    def wait_stream(self, other):
        assert self is not other

    def synchronize(self):
        pass


class FakeCuda:
    def __init__(self):
        self.origin = Stream(0)
        self.local = threading.local()
        self.count = 0
        self.state = None
        self.owner = None
        self.captures = []

    def device_count(self):
        return 1

    def current_stream(self, device=None):
        return getattr(self.local, 'stream', self.origin)

    def Stream(self):
        self.count += 1
        return Stream(self.count)

    def get_rng_state(self):
        return self.state.clone()

    def synchronize(self):
        assert self.owner is None

    @contextmanager
    def stream(self, stream):
        previous = self.current_stream()
        self.local.stream = stream
        try:
            yield
        finally:
            self.local.stream = previous

    @contextmanager
    def graph(self, graph, *, stream):
        assert stream is self.current_stream() and self.owner is None
        self.owner = graph
        self.captures.append(graph)
        try:
            yield
        finally:
            self.owner = None


class SharedCaptureTest(unittest.TestCase):
    def setUp(self):
        self.addCleanup(torch.set_rng_state, torch.get_rng_state())
        self.cuda = FakeCuda()
        self.device = SharedDevice(timeout=5, _cuda=self.cuda)
        self.barrier = threading.Barrier(2, timeout=5)
        self.started = []

    def tearDown(self):
        for module in (arena, native_resume, inference, ppo_graph):
            self.assertIs(module.torch, torch)

    def run_lanes(self, run):
        def lane(slot):
            seed = (1021, 1031)[slot]
            with self.device.lane(slot, seed):
                self.started.append(slot)
                torch.random.default_generator.manual_seed(seed)
                torch.rand(slot + 1, device='cpu')
                self.cuda.state = torch.tensor([slot, 7], dtype=torch.uint8, device='cpu')
                cpu, gpu = torch.get_rng_state(), self.cuda.get_rng_state()
                self.device.ready()
                self.assertEqual(self.device.slot(), slot)
                self.assertIs(self.cuda.current_stream(), self.device.execution[slot])
                self.assertEqual(arena.torch.initial_seed(), seed)
                # A consumer mutating the returned snapshot cannot affect a
                # later save, even after the other lane initialized Torch.
                native_resume.torch.get_rng_state().zero_()
                native_resume.torch.cuda.get_rng_state().zero_()
                self.assertTrue(torch.equal(native_resume.torch.get_rng_state(), cpu))
                self.assertTrue(torch.equal(native_resume.torch.cuda.get_rng_state(), gpu))
                run(slot)
        with self.device, ThreadPoolExecutor(max_workers=2) as pool:
            futures = [pool.submit(lane, i) for i in (1, 0)]
            for f in reversed(futures):
                f.result(timeout=15)

    @contextmanager
    def graph(self, slot, module, tag):
        cuda = module.torch.cuda
        stream = cuda.Stream(device='fake')
        with cuda.stream(stream), cuda.graph((slot, tag), stream=stream):
            self.assertEqual(self.cuda.owner, (slot, tag))
            self.assertFalse(self.device._active)
            yield
        self.assertIs(cuda.current_stream(), self.device.execution[slot])

    def test_simultaneous_captures_serialize_and_reuse_only_within_lane_and_role(self):
        def run(slot):
            for i in range(8):
                self.barrier.wait()
                module = (inference, ppo_graph)[(i + slot) % 2]
                with self.graph(slot, module, i):
                    self.assertEqual(self.device._queue[0], slot)
                self.assertEqual(len(self.cuda.captures), 2 * (i + 1))
                self.device.checkpoint()
        self.run_lanes(run)
        self.assertEqual(self.started, [0, 1])
        self.assertEqual(sorted(self.cuda.captures), [(s, i) for s in range(2) for i in range(8)])
        streams = [calls for roles in self.device.streams for calls in roles.values()]
        self.assertTrue(all(len(ids) == 4 and len(set(ids)) == 1 for ids in streams))
        self.assertEqual(len({ids[0] for ids in streams}), 4)

    def test_capture_waits_for_checkpoint_but_a_gate_wait_is_already_safe(self):
        waiting, completed = threading.Event(), threading.Event()

        def run(slot):
            self.barrier.wait()
            if slot == 0:
                with self.graph(slot, inference, 'frame'):
                    pass
                self.assertTrue(waiting.wait(5))
                with self.graph(slot, ppo_graph, 'learner'):
                    completed.set()
            else:
                with self.device._cv:
                    self.assertTrue(self.device._cv.wait_for(lambda: self.device._queue == [0], 5))
                    self.assertFalse(self.cuda.captures)
                self.device.checkpoint()
                self.assertEqual(self.cuda.captures, [(0, 'frame')])
                with self.device.idle():
                    waiting.set()
                    self.assertTrue(completed.wait(5))
                self.assertIsNone(self.cuda.owner)
        self.run_lanes(run)

    def test_capture_failure_aborts_waiting_peer_and_restores_views(self):
        def run(slot):
            self.barrier.wait()
            if slot == 0:
                with self.graph(slot, ppo_graph, 'failed'):
                    raise ValueError('capture interrupted')
            else:
                with self.device.idle():
                    self.assertTrue(self.device.cancelled.wait(5))
        with self.assertRaisesRegex(ValueError, 'capture interrupted'):
            self.run_lanes(run)
        self.assertTrue(self.device.cancelled.is_set())
        self.assertIsNone(self.cuda.owner)

    def test_resume_and_cross_lane_default_rng_consumption_fail_closed(self):
        def run(slot):
            with self.assertRaisesRegex(ValueError, 'fresh'):
                native_resume.torch.set_rng_state(torch.get_rng_state())
            self.barrier.wait()
            if slot == 0:
                torch.rand(1, device='cpu')
                with self.assertRaisesRegex(ValueError, 'Unexpected Torch RNG'):
                    native_resume.torch.get_rng_state()
        with self.assertRaisesRegex(ValueError, 'Unexpected Torch RNG'):
            self.run_lanes(run)

    def test_setup_failure_cancels_the_second_initializer(self):
        def lane(slot):
            with self.device.lane(slot, slot + 1):
                self.assertEqual(slot, 0)
                torch.random.default_generator.manual_seed(9)
                self.device.ready()
        with self.assertRaisesRegex(ValueError, 'Wrong learner initialization'):
            with self.device, ThreadPoolExecutor(max_workers=2) as pool:
                peer = pool.submit(lane, 1)
                failed = pool.submit(lane, 0)
                self.assertIsInstance(peer.exception(timeout=5), RuntimeError)
                failed.result(timeout=5)


if __name__ == '__main__':
    unittest.main()
