"""E851. Indexed production actors, ordinary row staging and two verified PPO passes."""
from contextlib import contextmanager, ExitStack
from time import perf_counter_ns, thread_time_ns
from functools import cache
from inspect import getsource, unwrap
from textwrap import dedent
from unittest.mock import patch

import descriptor_gate
import stock_gate
from circuit_rule import ROUNDS, SEEDS, rate, require


CARRY = False


def carry(device, iteration):
    require(type(device) is int and device in (0, 1) and type(iteration) is int
            and 0 <= iteration < ROUNDS, 'Invalid circuit cursor')
    return CARRY


@cache
def _adapt(fn, old, new):
    source = dedent(getsource(fn))
    require(source.count(old) == 1, 'Changed circuit hook in '+fn.__name__)
    namespace = {}
    exec(compile(source.replace(old, new), fn.__code__.co_filename, 'exec'), fn.__globals__, namespace)
    return namespace[fn.__name__]


def verify(log):
    import shared_epoch
    import stream_epoch
    warm = log[-1]['warm_rate']
    name, = [job for job, seeds in SEEDS.items() if warm['seed'] in seeds]
    slot = SEEDS[name].index(warm['seed'])
    require(type(warm['seed']) is int and warm['rate'] == rate(name, slot), 'Wrong circuit rate')
    # Keep E841's kernel, loss, padding, coverage and two-pass checks.
    checker = _adapt(shared_epoch.verify, "warm['rate'] == 3e-6", "warm['rate'] in (3e-6, 6e-6)")
    with patch.object(shared_epoch, 'verify', checker):
        return stream_epoch.verify(log)


def large_pipe(device, i):
    """Same transport on both learners, complementary assignments across devices."""
    require(type(device) is int and device in (0, 1) and type(i) is int and 0 <= i < ROUNDS,
            'Invalid transfer block')
    return i >= 16 and (((i - 16)//8 % 4 in (1, 2)) != bool(device))


def capacity(pipe, request):
    """Only change this new child's observation pipe. Leave repairs and the OS defaults alone."""
    import fcntl
    fd = pipe.fileno()
    before = fcntl.fcntl(fd, fcntl.F_GETPIPE_SZ)
    error = 0
    if request > before:
        try:
            fcntl.fcntl(fd, fcntl.F_SETPIPE_SZ, request)
        except OSError as exc:
            # Some hosts restrict anonymous pipe size or exhaust the per-user quota.
            # Classify actual capacity on readback. Never retry or drop a game here.
            error = exc.errno
    return dict(before=before, after=fcntl.fcntl(fd, fcntl.F_GETPIPE_SZ), request=request, error=error)


class ReceiveClock:
    """Separate pipe reads from decoding on the actor thread without changing a frame.

    Header time includes any upstream delay until the next frame is ready.
    Body reads include copies and stalls. Neither is a Rust compute timer.
    A deferred digest can overlap GPU work, so report it separately.
    """
    def __init__(self):
        self.stats = {}
        self.header = True

    def measure(self, label, fn):
        info = self.stats.setdefault(label, dict(calls=0, wall_ns=0, cpu_ns=0))

        def timed(*args, **kwargs):
            start = perf_counter_ns()
            cpu = thread_time_ns()
            result = fn(*args, **kwargs)
            info['cpu_ns'] += thread_time_ns() - cpu
            info['wall_ns'] += perf_counter_ns() - start
            info['calls'] += 1
            return result

        return timed

    @contextmanager
    def watch(self, simulator, *, sampled, request):
        create = type(simulator).__call__

        @contextmanager
        def observed(instance, *args, **kwargs):
            with create(instance, *args, **kwargs) as driver, ExitStack() as hooks:
                pipe = driver.process.stdout
                if request is not None:
                    self.capacity = capacity(pipe, request)
                if not sampled:
                    yield driver
                    return
                header = self.measure('header', pipe.read)
                body = self.measure('body', pipe.read)

                def read(size):
                    fn = header if self.header else body
                    self.header = not self.header
                    result = fn(size)
                    self.stats['bytes'] = self.stats.get('bytes', 0) + len(result)
                    return result

                hooks.enter_context(patch.object(pipe, 'read', read))
                for method in ('_requests', 'on_complete', 'drain_hashes'):
                    fn = getattr(driver, method)
                    if fn is not None:
                        hooks.enter_context(patch.object(driver, method, self.measure(method, fn)))
                yield driver

        with patch.object(type(simulator), '__call__', observed):
            yield


@contextmanager
def sample_receive(queue, device, smoke):
    """Instrument one of eight primary updates. Repairs keep their ordinary timers."""
    import early_duplex
    play, publish = early_duplex.EarlyGate.play, queue.receipt
    pending = {}

    def measured(gate, original, *args, simulator, **kwargs):
        i = gate.index//2
        if not simulator.shadow:
            return play(gate, original, *args, simulator=simulator, **kwargs)
        clock = ReceiveClock()
        sampled = i % 8 == 0
        request = None if smoke else (1 << 20 if large_pipe(device, i) else 0)
        with clock.watch(simulator, sampled=sampled, request=request):
            result = play(gate, original, *args, simulator=simulator, **kwargs)
        pending[i] = dict(receive_clock=clock.stats) if sampled else {}
        if not smoke:
            pending[i]['pipe_capacity'] = clock.capacity
        return result

    def commit(path, row):
        i = row['upload']['iteration']
        if i in pending:
            row = dict(row, **pending.pop(i))
        publish(path, row)

    with patch.object(early_duplex.EarlyGate, 'play', measured), patch.object(queue, 'receipt', commit):
        yield


class Gate(descriptor_gate.Crossover):
    def verify_marker(self, row, job, lane, i, *, smoke=False):
        with patch.object(descriptor_gate, 'enabled', carry):
            return super().verify_marker(row, job, lane, i, smoke=smoke)

    @contextmanager
    def install(self, folder, slot, queue, *, streamed=True):
        install = _adapt(unwrap(stock_gate.Crossover.install),
                         "if info['smoke'] else 40", f"if info['smoke'] else {ROUNDS}")
        info = queue.read(folder/'run.json')
        from pathlib import Path
        device = self.jobs.index(Path(info['commands'][slot][1]).parent.name)
        with (sample_receive(queue, device, info['smoke']),
              patch.object(descriptor_gate, 'enabled', carry),
              patch.object(stock_gate.Crossover, 'install', install),
              super().install(folder, slot, queue, streamed=streamed)):
            yield

    def verify_archive(self, job, files):
        check = _adapt(stock_gate.Crossover.verify_archive, 'range(40)', f'range({ROUNDS})')
        return check(self, job, files)

    def blocks(self, job, files, clock):
        raise ValueError('E851 does not alternate descriptor treatments')


CROSSOVER = Gate(tuple(SEEDS))
