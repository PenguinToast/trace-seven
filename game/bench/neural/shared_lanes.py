"""E698. One isolated process, two independent audited training threads.

Keep all process-global bindings constant between first spawn and final join.
Switch per policy only by thread identity. The gate still releases a collector
at 32 games remaining and admits only one verified learner at a time.
"""
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack, contextmanager
import json
from pathlib import Path
import sys
import time
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arena
from benchmark_prefill import prefill
from capture_streams import _View
from delivery_training import Actor
from duplex_worker import ACTOR, LEARNER, _Gate
import encoder_graph
from encoder_overlap import _EarlyRelease
import local_delivery
import native
import native_audit
import native_forward
import native_schedule
import ordered_actor
import resident
from shared_capture import SharedDevice
from stream_fixture import require


def dump(path, data):
    with path.open('x') as out:
        json.dump(data, out, allow_nan=False)


class Gate(_Gate):
    def __init__(self, device, folder, slot, deadline):
        super().__init__(folder, slot, [0, 0], False, deadline, None)
        self.device = device

    def wait(self, key):
        start = time.monotonic()
        with self.device.idle():
            while not (self.folder / key).is_file():
                require(not self.device.cancelled.is_set() and time.monotonic() < self.deadline,
                        'Peer failed or phase deadline expired')
                time.sleep(.005)
        return time.monotonic()-start

    def event(self, name):
        self.device.checkpoint()
        self.device.execution[self.slot].synchronize()
        super().event(name)


class LiveActor(Actor):
    """One ordered ledger for exactly one learner, including TS repairs."""
    jobs = None

    def __call__(self, settings, jobs, networks, *, graphs, simulator, **kw):
        if self.session is None:
            self.session = ordered_actor.attach(graphs, self.args, self.teacher_free)
        if simulator.shadow:
            self.primary = simulator
        require(self.jobs is None and graphs['net'] is self.session and kw['packed_rollout']
                and kw['record'] and kw['sample'] and networks['net'] is self.session.net,
                'Concurrent or misrouted actor')
        self.jobs = jobs
        try:
            return self.play(settings, jobs, networks, graphs=graphs, simulator=simulator, **kw)
        finally:
            self.jobs = None

    def forward(self, net, graph, games, *, optimized):
        require(self.jobs and len(self.jobs) == games and optimized and graph is self.session
                and self.session.net is net, 'Unexpected packed actor')
        return self.session.actor(self.jobs)


class Lane:
    def __init__(self, device, folder, slot, deadline, args, log):
        self.device, self.slot, self.args, self.log = device, slot, args, log
        self.gate = Gate(device, folder, slot, deadline)
        self.actor = LiveActor(args, native.play)
        self.release = _EarlyRelease(self.gate, self.actor, tail=True)
        self.receive = native.Driver.receive
        self.audit = native_audit.StreamAudit
        self.stage = resident.Resident
        self.save = native.save

    def run(self):
        try:
            with self.device.lane(self.slot, self.args.seed):
                native.run(self.args)
                require(self.gate.step == 0 and self.gate.index == 2*self.args.iterations+self.slot,
                        'Incomplete shared learner')
                dump(self.args.output/'delivery.json', self.actor.proofs)
                root = self.args.output.parent
                dump(root/f'{self.slot}.handoff.json', self.release.windows)
                dump(root/f'{self.slot}.streams.json',
                     {k: [len(v), len(set(v))] for k, v in self.device.streams[self.slot].items()})
                # Do not retain actor buffers after this lane has parked.
                self.actor.session = None
        except BaseException:
            self.device.abort()
            raise

    def begin(self, *args, **kw):
        if self.gate.index == self.slot:
            self.device.ready()
        self.gate.event('rollout')
        return self.audit(*args, **kw)

    def frame(self, driver, worker):
        self.device.checkpoint()
        with self.device.idle():
            result = self.receive(driver, worker)
        if driver.shadow:
            self.release.frame(driver.remaining[0])
        return result

    def learning(self, *args, **kw):
        self.release.verified()
        self.gate.event('learning')
        return self.stage(*args, **kw)

    def publish(self, path, *args, **kw):
        require(path == self.args.output/f'{self.gate.index//2:04d}.pt' and kw.get('shared_encoder')
                and kw['teacher_free'] is True, 'Unexpected checkpoint')
        self.actor.finish(kw['resume'])
        self.save(path, *args, **kw)
        self.gate.event('saved')


@contextmanager
def fixed_prefill(enabled):
    require(enabled is False and not torch.utils.deterministic.fill_uninitialized_memory,
            'Expected fixed memory setting for shared training')
    yield


@contextmanager
def dispatch(device, lanes):
    """Bind globals once. No per-batch mutation of other threads' functions."""
    def lane():
        return lanes[device.slot()]

    def emit(*args, **kw):
        print(*args, file=lane().log, **kw)

    original = encoder_graph.Plan.update

    def update(plan, net, *args, **kw):
        device.checkpoint()
        require(lane().actor.session.net is net, 'Wrong model in PPO')
        return original(plan, net, *args, **kw)

    def sync(*args, **kw):
        device.checkpoint()
        device.execution[device.slot()].synchronize()

    # The native timer's peak is now cumulative across both roles. Reset
    # it once in the main thread, never on a peer's in-flight iteration.
    cuda = _View(torch.cuda, synchronize=sync, reset_peak_memory_stats=lambda *a, **k: None)
    def assert_settings(value):
        require(torch.get_num_threads() == 2 and torch.are_deterministic_algorithms_enabled()
                and not torch.is_deterministic_algorithms_warn_only_enabled()
                and torch.get_float32_matmul_precision() == 'high' and value in (2, True, 'high'),
                'Changed process-wide torch settings')

    with ExitStack() as hooks:
        def bind(module, name, fn, create=False):
            hooks.enter_context(patch.object(module, name, fn, create=create))
        bind(native, 'torch', _View(torch, cuda=cuda, set_num_threads=assert_settings,
                                    use_deterministic_algorithms=assert_settings,
                                    set_float32_matmul_precision=assert_settings))
        bind(native, 'print', emit, True)
        bind(arena, 'print', emit, True)
        bind(native, 'play', lambda *a, **k: lane().release(*a, **k))
        bind(native, 'save', lambda *a, **k: lane().publish(*a, **k))
        bind(native.Driver, 'receive', lambda driver, worker: lane().frame(driver, worker))
        bind(native_audit, 'StreamAudit', lambda *a, **k: lane().begin(*a, **k))
        bind(native_forward, 'Forward', lambda *a, **k: lane().actor.forward(*a, **k))
        bind(resident, 'Resident', lambda *a, **k: lane().learning(*a, **k))
        bind(encoder_graph.Plan, 'update', update)
        bind(native_schedule, 'prefill', fixed_prefill)
        yield


def train(folder, commands, deadline):
    require(len(commands) == 2 and torch.cuda.device_count() == 1 and '4090' in torch.cuda.get_device_name(),
            'Isolated 4090 required')
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    torch.cuda.set_per_process_memory_fraction(ACTOR + LEARNER)
    torch.cuda.reset_peak_memory_stats()
    configs = [native.arguments(argv) for argv in commands]
    require(all(x.output == folder/(a+'-graph') and not getattr(x, 'resume', None) and x.carry_adam
                and x.ppo_no_prefill and x.shared_encoder and x.overlap_credit and x.repair_mismatches
                and x.persistent_audit and x.stream_audit and x.epochs == 2
                and not hasattr(x, 'audit_chunk') and not hasattr(x, 'early_frame')
                and not any(getattr(x, k, False) for k in ('split_cohorts', 'pipeline', 'two_step_credit'))
                for a, x in zip('ab', configs))
            and configs[0].seed != configs[1].seed, 'Wrong pilot recipe')
    with ExitStack() as files, SharedDevice() as device:
        lanes = [Lane(device, folder, i, deadline, a,
                      files.enter_context(a.output.with_suffix('.log').open('x'))) for i,a in enumerate(configs)]
        with prefill(False), local_delivery.ordered(), dispatch(device, lanes), ThreadPoolExecutor(2) as pool:
            tasks = [pool.submit(worker.run) for worker in lanes]
            failures = [err for task in tasks if (err := task.exception()) is not None]
            if failures:
                # A cancelled peer may finish before the failing worker.
                raise BaseExceptionGroup('Shared policy workers failed', failures)
    dump(folder/'shared.json', dict(peak_bytes=torch.cuda.max_memory_allocated(),
                                    reserved=torch.cuda.max_memory_reserved(),
                                    cap=ACTOR + LEARNER, workers=2))
