"""Simulator process lifetimes. Every rollout has fresh routing and pipe reads."""
import json
import subprocess
from concurrent.futures import FIRST_COMPLETED, ThreadPoolExecutor, wait
from contextlib import ExitStack, contextmanager, nullcontext, suppress
from itertools import chain
from time import perf_counter

from wire import read_reply


def _write(proc, data):
    proc.stdin.write(json.dumps(data).encode() + b'\n')
    proc.stdin.flush()


class WorkerPool:
    """Reuse only the subprocesses across sequential, fully drained rollouts."""

    def __init__(self):
        self._processes = []
        self._resources = ExitStack()
        self._active = self._busy = self._closed = False

    def __enter__(self):
        if self._active or self._closed:
            raise RuntimeError('Expected an unused simulator pool')
        self._active = True
        return self

    def _reserve(self, command, count):
        if self._processes and self._processes[0].args != command:
            raise ValueError('Cannot change runtime in a persistent simulator pool')
        while len(self._processes) < count:
            proc = self._resources.enter_context(subprocess.Popen(
                command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=1 << 20))
            self._processes.append(proc)
        return self._processes[:count]

    def _abort(self):
        # A reader may be waiting for a simulator that needs our next move.
        # Stop every child before joining the reader threads, even if just
        # one worker failed. An interrupted stream cannot be reused.
        self._closed = True
        for proc in self._processes:
            if proc.poll() is None:
                with suppress(ProcessLookupError):
                    proc.kill()

    def __exit__(self, exc_type, exc, tb):
        self._active = False
        try:
            if exc_type or self._closed:
                self._abort()
                return
            # EOF between complete rollouts is the normal persistent shutdown.
            for proc in self._processes:
                proc.stdin.close()
            for proc in self._processes:
                if proc.wait(timeout=10):
                    raise subprocess.CalledProcessError(proc.returncode, proc.args)
        except BaseException:
            self._abort()
            raise
        finally:
            self._closed = True
            self._resources.close()


class _Rollout:
    def __init__(self, procs, readers, config, jobs, parallel, persistent):
        self._procs = procs
        self._readers = readers
        self._binary = config.get('binary', False)
        prefix = config.get('registrationPrefix', False)
        if prefix and (not self._binary or config.get('version') != 2 or config.get('file')
                       or config.get('search') or config.get('refinement') or config.get('timingProbe')):
            raise ValueError('Registration prefix transport requires full v2 binary observations')
        # Local IDs can collide across processes and restart from zero on
        # every command, including in a persistent pool.
        self._prefixes = [{} if prefix else None for _ in procs]
        self._jobs = jobs
        self._done = set()
        self._inflight = {}
        self._pending = {}
        self.remaining = []
        self._bounds = []
        self._closed = False
        # Keep contiguous job partitions so alternating baseline and learner
        # games are spread across workers. Every command starts at local ID 0.
        count = len(procs)
        for w, proc in enumerate(procs):
            first = len(jobs) * w // count
            last = len(jobs) * (w + 1) // count
            slots = parallel * (w + 1) // count - parallel * w // count
            self._bounds.append((first, last))
            self.remaining.append(last - first)
            _write(proc, dict(config, jobs=jobs[first:last], parallel=slots, persistent=persistent))
            self._request(w)

    def _request(self, w):
        if self._readers:
            self._inflight[w] = self._readers.submit(read_reply, self._procs[w].stdout, self._binary, self._prefixes[w])

    def ready(self, target, delay):
        """Collect available replies. Bound only the delay after the first.

        Include all ready workers at dispatch so a large reply or a slowly
        draining final game cannot starve behind faster workers.
        """
        if not self._readers or self._pending or not self._inflight:
            raise RuntimeError('Ready batching requires multiple workers with all replies requested')
        futures = set(self._inflight.values())
        if not any(f.done() for f in futures):
            wait(futures, return_when=FIRST_COMPLETED)
        deadline = perf_counter() + delay
        while True:
            pending = {f for f in futures if not f.done()}
            left = deadline - perf_counter()
            if not pending or len(futures) - len(pending) >= target or left <= 0:
                return tuple(sorted(w for w, f in self._inflight.items() if f.done()))
            wait(pending, timeout=left, return_when=FIRST_COMPLETED)

    def receive(self, w):
        if self._closed or not self.remaining[w] or w in self._pending:
            raise RuntimeError(f'Unexpected read from simulator {w}')
        reply = (self._inflight.pop(w).result() if self._readers
                 else read_reply(self._procs[w].stdout, self._binary, self._prefixes[w]))
        if reply is None:
            raise RuntimeError(f'Simulator {w} stopped with {self.remaining[w]} games remaining')
        batch, results = reply['batch'], reply['results']
        first, last = self._bounds[w]
        seen = set()
        for item in chain(results, batch):
            local = item['i']
            if type(local) is not int or not 0 <= local < last - first:
                raise RuntimeError(f'Unexpected job from simulator {w}')
            i = first + local
            if i in seen or i in self._done:
                raise RuntimeError(f'Unexpected job from simulator {w}')
            item['i'] = i
            seen.add(i)
        for item in batch:
            if (item['side'] not in ('corp', 'runner') or item['pilot'] not in ('net', 'past')
                    or self._jobs[item['i']][item['side']] != item['pilot']):
                raise RuntimeError(f'Unexpected seat or pilot from simulator {w}')
        self._done.update(item['i'] for item in results)
        self.remaining[w] -= len(results)
        if batch:
            self._pending[w] = len(batch)
        elif not results:
            raise RuntimeError(f'Empty response from simulator {w}')
        elif self.remaining[w]:
            # Scripted games can finish without asking for a single action.
            self._request(w)
        return reply

    def send(self, w, answers):
        if self._closed or self._pending.get(w) != len(answers):
            raise RuntimeError(f'Unexpected action count for simulator {w}')
        del self._pending[w]
        _write(self._procs[w], answers)
        self._request(w)


@contextmanager
def rollout(command, config, jobs, pool=None):
    """Omit pool for a one-shot arena, or pass a pool inside its with block."""
    parallel = min(config['parallel'], len(jobs))
    count = min(config.get('workers', 1), parallel)
    with (WorkerPool() if pool is None else nullcontext(pool)) as owner:
        if not owner._active or owner._busy or owner._closed:
            raise RuntimeError('Expected an idle simulator pool inside its context')
        owner._busy = True
        try:
            with ExitStack() as stack:
                try:
                    procs = owner._reserve(command, count)
                    readers = stack.enter_context(ThreadPoolExecutor(count)) if count > 1 else None
                    run = _Rollout(procs, readers, config, jobs, parallel, persistent=pool is not None)
                    stack.callback(setattr, run, '_closed', True)
                    yield run
                    if len(run._done) != len(jobs) or run._pending or run._inflight:
                        raise RuntimeError('Simulator rollout ended with unfinished jobs')
                except BaseException:
                    owner._abort()
                    raise
        finally:
            owner._busy = False
            if owner._closed:
                with suppress(BrokenPipeError):
                    owner._resources.close()
