"""E698. Two policy threads sharing one device, with exclusive graph capture.

Both learners keep their own execution stream for the entire run. A live lane
can use CUDA freely until its next checkpoint. A parked lane must do no CUDA
work at all. PyTorch's graph context drains the previously submitted work
before capture, so a checkpoint itself needs no device fence.
"""
from contextlib import contextmanager, ExitStack
import threading
from unittest.mock import patch

import torch

import arena
import inference
import native_resume
import ppo_graph
from capture_streams import _View
from stream_fixture import require


def _no_restore(*args, **kwargs):
    raise ValueError('Shared capture requires fresh, separately seeded learners')


class SharedDevice:
    def __init__(self, timeout=120., *, _cuda=None):
        self.cuda = torch.cuda if _cuda is None else _cuda
        self.timeout = timeout
        self.cancelled = threading.Event()
        self._local = threading.local()
        self._cv = threading.Condition()
        self._seeds = {}
        self._rng = {}
        self._active = set()
        self._done = set()
        self._queue = []
        self.streams = [dict(actor=[], ppo=[]) for _ in range(2)]

    def __enter__(self):
        cuda = self.cuda
        require(self.timeout > 0 and cuda.device_count() == 1 and not self._seeds
                and arena.torch is native_resume.torch is inference.torch is ppo_graph.torch is torch,
                'Use a fresh, single-device worker')
        origin = cuda.current_stream()
        self.execution = [cuda.Stream() for _ in range(2)]
        self._capture = [{role: cuda.Stream() for role in roles} for roles in self.streams]
        all_streams = self.execution + [s for roles in self._capture for s in roles.values()]
        require(len({s.cuda_stream for s in all_streams}) == 6
                and all(s.device == origin.device and s != origin for s in all_streams),
                'Expected separate execution and capture streams')
        for stream in self.execution:
            stream.wait_stream(origin)
        with ExitStack() as stack:
            # Never change the actual torch or torch.cuda modules. In particular
            # torch.cuda.graph's own device-wide fence must remain intact.
            stack.enter_context(patch.object(arena, 'torch', _View(torch, initial_seed=self._seed)))
            rng = _View(cuda, get_rng_state=self._cuda_state, set_rng_state=_no_restore)
            stack.enter_context(patch.object(native_resume, 'torch', _View(
                torch, get_rng_state=self._cpu_state, set_rng_state=_no_restore, cuda=rng)))
            for module, role in ((inference, 'actor'), (ppo_graph, 'ppo')):
                stack.enter_context(patch.object(module, 'torch', self._graph_view(role)))
            self._patches = stack.pop_all()
        return self

    def __exit__(self, exc_type, exc, tb):
        try:
            if exc_type is None:
                require(not self.cancelled.is_set() and self._done == {0, 1}
                        and not self._active and not self._queue, 'Incomplete shared run')
                self.cuda.synchronize()
                self._check_rng()
        finally:
            self._patches.close()

    def abort(self):
        with self._cv:
            self.cancelled.set()
            self._cv.notify_all()

    def _wait(self, ready):
        if not self._cv.wait_for(lambda: self.cancelled.is_set() or ready(), self.timeout):
            self.abort()
            raise TimeoutError('Shared CUDA handoff timed out')
        if self.cancelled.is_set():
            raise RuntimeError('Shared CUDA peer failed')

    def slot(self):
        slot = getattr(self._local, 'slot', None)
        require(slot is not None, 'Expected an active policy thread')
        return slot

    @contextmanager
    def lane(self, slot, seed):
        """Serialize all initialization up to ready(), including manual_seed."""
        require(not hasattr(self._local, 'slot'), 'Nested policy threads')
        self._local.slot = slot
        try:
            with self._cv:
                require(type(slot) is int and slot in (0, 1) and slot not in self._seeds
                        and type(seed) is int and seed not in self._seeds.values(),
                        'Expected two separate policy seeds and slots')
                self._seeds[slot] = seed
                self._wait(lambda: slot == 0 or 0 in self._rng)
            stream = self.execution[slot]
            with self.cuda.stream(stream):
                yield
                require(slot in self._active, 'Learner exited before ready')
                stream.synchronize()
            with self._cv:
                self._done.add(slot)
                self._park(slot)
        except BaseException:
            self.abort()
            raise
        finally:
            del self._local.slot

    def ready(self):
        slot = self.slot()
        require(slot not in self._rng and torch.initial_seed() == self._seeds[slot]
                and self.cuda.current_stream() == self.execution[slot], 'Wrong learner initialization')
        self.execution[slot].synchronize()
        with self._cv:
            self._rng[slot] = (torch.get_rng_state().clone(), self.cuda.get_rng_state().clone())
            self._cv.notify_all()
            self._wait(lambda: len(self._rng) == 2)
            self._resume(slot)

    def _seed(self):
        slot = self.slot()
        require(slot in self._active, 'Actor requested RNG before ready')
        return self._seeds[slot]

    def _check_rng(self):
        # Serialized setup ends with lane 1. The E689 recipe uses NumPy
        # for PPO order and seat-local Python RNGs for moves. Check before
        # publication as well as on exit, not just the stored lane copies.
        cpu, gpu = self._rng[1]
        require(torch.equal(torch.get_rng_state(), cpu)
                and torch.equal(self.cuda.get_rng_state(), gpu),
                'Unexpected Torch RNG use during shared training')

    def _cpu_state(self):
        require(self.slot() in self._active, 'Snapshot outside active learner')
        self._check_rng()
        return self._rng[self.slot()][0].clone()

    def _cuda_state(self):
        require(self.slot() in self._active, 'Snapshot outside active learner')
        self._check_rng()
        return self._rng[self.slot()][1].clone()

    def _park(self, slot):
        require(slot in self._active, 'Expected a running policy')
        self._active.remove(slot)
        self._cv.notify_all()

    def _resume(self, slot):
        self._wait(lambda: not self._queue)
        self._active.add(slot)

    def checkpoint(self):
        """Allow a waiting capture between actor frames or PPO minibatches."""
        slot = self.slot()
        with self._cv:
            require(slot in self._active, 'Checkpoint outside active learner')
            if self._queue or self.cancelled.is_set():
                self._park(slot)
                self._resume(slot)

    @contextmanager
    def idle(self):
        """Only wrap a CPU-only wait. Rejoin before any CUDA or stream call."""
        slot = self.slot()
        with self._cv:
            self._park(slot)
        try:
            yield
        finally:
            with self._cv:
                self._resume(slot)

    def _graph_view(self, role):
        def request(device=None):
            slot = self.slot()
            require(slot in self._active and self.cuda.current_stream(device) == self.execution[slot],
                    'Capture requested outside lane stream')
            stream = self._capture[slot][role]
            self.streams[slot][role].append(stream.cuda_stream)
            return stream

        @contextmanager
        def capture(graph, *, stream):
            slot = self.slot()
            require(stream is self._capture[slot][role] and self.cuda.current_stream() == stream,
                    'Unexpected graph capture stream')
            with self._cv:
                # If both threads request capture, both park. Keep the mutex
                # through capture and release queued owners in request order
                # before either lane resumes ordinary CUDA work.
                self._park(slot)
                self._queue.append(slot)
                try:
                    self._wait(lambda: self._queue[0] == slot and not self._active)
                    with self.cuda.graph(graph, stream=stream):
                        yield
                except BaseException:
                    self.abort()
                    raise
                finally:
                    self._queue.remove(slot)
                    self._cv.notify_all()
                self._resume(slot)

        return _View(torch, cuda=_View(self.cuda, Stream=request, graph=capture))
