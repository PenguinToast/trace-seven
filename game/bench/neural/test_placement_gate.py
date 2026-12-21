"""E1056. Exercise the duplex hooks on CPU and isolate kernel mutations in Linux children."""
from contextlib import contextmanager
from copy import deepcopy
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import time
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import duplex_worker
import placement_gate as gate
from test_stock_gate import ARENA, INDEXED, PLAN, tagged


LAYOUT = [[[i, i+16] for i in range(k, k+8)] for k in (0, 8)]
LEFT, RIGHT = (frozenset(i for pair in group for i in pair) for group in LAYOUT)
ALL = LEFT | RIGHT


class Assignment(unittest.TestCase):
    def test_absolute_round_order_survives_resume_and_flips_devices(self):
        a = [None]*8 + [v for x in (None, 0, 1, None, 1, None, None, 0) for v in [x]*4]
        for i, expected in enumerate(a):
            self.assertEqual(gate.assigned(0, i), expected)
            self.assertEqual(gate.assigned(1, i), None if expected is None else 1-expected)
            self.assertEqual(gate.target(LAYOUT, 0, i), {None: ALL, 0: LEFT, 1: RIGHT}[expected])
        for args in ((False, 0), (2, 0), (0, True), (0, -1), (1, 40)):
            with self.assertRaises(ValueError):
                gate.assigned(*args)

    def test_partition_must_cover_two_complete_caches_with_real_siblings(self):
        def sysfs(path):
            cpu = next(int(p[3:]) for p in path.parts if p.startswith('cpu') and p[3:].isdigit())
            core = cpu % 16
            return {'physical_package_id': '0', 'id': str(core//8), 'core_id': str(core),
                    'thread_siblings_list': f'{core},{core+16}' if cpu != broken else '2,3'}[path.name]

        broken = None
        with (patch.object(os, 'sched_getaffinity', create=True, return_value=ALL) as affinity,
              patch.object(Path, 'read_text', autospec=True, side_effect=sysfs)):
            self.assertEqual(gate.topology(), LAYOUT)
            broken = 21
            with self.assertRaisesRegex(ValueError, 'siblings'):
                gate.topology()
            affinity.return_value = RIGHT
            with self.assertRaisesRegex(ValueError, 'unrestricted'):
                gate.topology()
        for wrong in ([0], [0, 0], [16, 0], [0, 17], [False, 16], [0, 32]):
            layout = deepcopy(LAYOUT)
            layout[0][0] = wrong
            with self.assertRaises(ValueError):
                gate.groups(layout)
        for layout in (LAYOUT[:1], LAYOUT[::-1], [LAYOUT[0][1:], LAYOUT[1]]):
            with self.assertRaises(ValueError):
                gate.groups(layout)

    def test_evidence_rejects_wrong_update_mask_or_incomplete_process_samples(self):
        row = dict(layout=LAYOUT, device=1, iteration=12, cpus=sorted(RIGHT), start=1., ready=2.,
                   end=3., before=[2]*13, after=[3]*13, actor=6)
        gate.verify(row, 1, 12, False)
        for key, bad in [('device', True), ('iteration', 13), ('cpus', sorted(LEFT)), ('cpus', sorted(ALL)),
                         ('start', 2.5), ('ready', float('nan')), ('end', float('inf')), ('end', 2.),
                         ('before', [1]*12), ('after', [1]*12+[0]), ('actor', False), ('extra', 1)]:
            with self.subTest(field=key), self.assertRaises(ValueError):
                gate.verify(dict(row, **{key: bad}), 1, 12, False)
        with self.assertRaises(ValueError):
            gate.verify(row, 1, 1, True)
        for children in ([], [SimpleNamespace(pid=91)]*12):
            with self.assertRaisesRegex(ValueError, 'verifier'):
                gate.sample(children, RIGHT)


# Keep both classes in the same globals, like the private runpy entrypoint.
# stock_gate.primary unwraps Manual.__call__ to find and replace its Driver.
class Driver:
    shadow = True
    _requests = None

    def __init__(self, process):
        self.process = process
        self.remaining = [432]

    def receive(self, left):
        self.remaining[0] = left


class Manual:
    shadow, defer_hashes, retry = True, True, None

    @contextmanager
    def __call__(self):
        yield Driver(self.process)


class Hooks(unittest.TestCase):
    def test_resumed_duplex_rollout_samples_indexed_primary_and_excludes_retry(self):
        folder = Path(self.enterContext(TemporaryDirectory()))
        lane = folder/'test-a/lane1'
        info = dict(commands=[[], ['workload', str(lane)]], starts=[36, 35], rounds=40, serial=False,
                    smoke=False, script=str(Path(__file__).resolve()), start=0., deadline=time.monotonic()+15)
        (folder/'run.json').write_text(json.dumps(info))
        (folder/'checked-0').touch()
        published = Mock()
        queue = SimpleNamespace(prefix=lambda: [None]*35, receipt=published,
                                read=lambda p: info if p.name == 'run.json' else
                                tagged('test-a', 'lane1', int(p.name[:4])))
        children = [SimpleNamespace(pid=i) for i in range(100, 112)]
        actor = SimpleNamespace(pid=250)
        events = []

        class AuditWorkers:
            def acquire(self, command, width):
                events.append('acquire')
                return children, 1

        def sample(process, mask, *, apply):
            events.append((process.pid if process else None, mask, apply))
            return 7 if process is actor else 2

        class Indexed(Driver):
            pass

        @contextmanager
        def upload(runtime, library):
            self.assertIs(runtime['Driver'], Driver)
            with patch.object(sys.modules[__name__], 'Driver', Indexed):
                yield SimpleNamespace(finish=lambda: INDEXED)

        def collect(*, simulator, packed_rollout):
            if not simulator.shadow:
                return 'repair'
            simulator.process = actor
            with simulator() as driver:
                self.assertEqual(isinstance(driver, Indexed), iteration[0] >= 36)
                driver.receive(20)
                self.assertTrue((folder/f'collected-{2*iteration[0]+1}').is_file())
                driver.receive(0)
            arena.print(json.dumps(dict(arena=ARENA)))

        audit = SimpleNamespace(AuditWorkers=AuditWorkers, StreamAudit=Mock())
        arena = SimpleNamespace(play=collect, print=Mock())
        stream = SimpleNamespace(prepare=Mock())
        iteration = [35]

        def train(*args):
            queue.prefix()
            workers = audit.AuditWorkers()
            with self.assertRaisesRegex(ValueError, 'Out-of-order'):
                workers.acquire([], 12)
            for i in range(35, 40):
                iteration[0] = i
                # Supply the other lane's handoff files, leaving this gate's clock real.
                for event in ('collected', 'saved'):
                    (folder/f'{event}-{2*i}').touch()
                audit.StreamAudit()
                with self.assertRaisesRegex(ValueError, 'Missing verifier'):
                    arena.play(simulator=Manual(), packed_rollout=True)
                with self.assertRaisesRegex(ValueError, 'Out-of-order'):
                    workers.acquire([], 11)
                self.assertIs(workers.acquire([], 12)[0], children)
                with self.assertRaisesRegex(ValueError, 'Out-of-order'):
                    workers.acquire([], 12)
                arena.play(simulator=Manual(), packed_rollout=True)
                retry = SimpleNamespace(shadow=False, reference=True, retry=[9])
                self.assertEqual(arena.play(simulator=retry, packed_rollout=True), 'repair')
                stream.prepare()
                path = lane/f'{i:04d}.ready.json'
                row = tagged('test-a', 'lane1', i)
                del row['upload']
                with self.assertRaisesRegex(ValueError, 'Wrong placement'):
                    queue.receipt(path, dict(row, placement={}))
                queue.receipt(path, row)

        cuda = Mock()
        cuda.device_count.return_value = 1
        cuda.get_device_name.return_value = '4090'
        cuda.memory_reserved.return_value = 0
        cuda.get_device_properties.return_value.total_memory = 100
        original = Manual.__call__, AuditWorkers.acquire, arena.play
        with (patch.object(sys, 'path', sys.path.copy()),
              patch.dict(sys.modules, arena=arena, stream_epoch=stream, streaming_resident=Mock(),
                         native_audit=audit, stock_upload=SimpleNamespace(upload=upload),
                         queue_catalogue=SimpleNamespace(queue=queue, worker=train),
                         resident=Mock(), torch=SimpleNamespace(cuda=cuda)),
              # The CPU stub can finish in a single low-resolution Windows clock tick.
              patch.object(time, 'monotonic', time.perf_counter),
              patch.object(gate, 'monotonic', time.perf_counter),
              patch.object(gate, 'topology', return_value=LAYOUT),
              patch.object(gate, 'tasks', side_effect=sample),
              PLAN.install(folder, 1, queue, streamed=True), gate.install(folder, 1, queue, 0)):
            duplex_worker._child(folder, 1)
        self.assertEqual(original, (Manual.__call__, AuditWorkers.acquire, arena.play))
        self.assertEqual(published.call_count, 5)
        clock = [json.loads(line) for line in (folder/'1.jsonl').read_bytes().splitlines()]
        self.assertEqual([e['event'] for e in clock], list(duplex_worker.PHASES)*5)
        expected = []
        for k, call in enumerate(published.call_args_list):
            i = k+35
            path, row = call.args
            proof = row.pop('placement')
            gate.verify(proof, 0, i, False)
            self.assertEqual((path, row), (lane/f'{i:04d}.ready.json', tagged('test-a', 'lane1', i)))
            self.assertEqual(proof['actor'], 7)
            self.assertLessEqual(clock[4*k]['clock'], proof['start'])
            self.assertLessEqual(proof['end'], clock[4*k+3]['clock'])
            mask = ALL if i == 35 else LEFT
            expected.extend([(None, mask, True), 'acquire'])
            for apply in (True, False):
                expected.extend((pid, mask, apply) for pid in (None, *range(100, 112)))
                if apply:
                    expected.append((actor.pid, mask, False))
        self.assertEqual(events, expected)

    def test_smoke_resume_never_claims_affinity(self):
        folder = Path(self.enterContext(TemporaryDirectory()))
        lane = folder/'test-b/lane0'
        path = lane/'0003.ready.json'
        info = dict(commands=[['workload', str(lane)]], starts=[3, 3], rounds=4, smoke=True)
        queue = SimpleNamespace(read=lambda _: info, receipt=Mock())
        with patch.object(gate, 'topology', side_effect=AssertionError), gate.install(folder, 0, queue, 1):
            queue.receipt(path, {})
        queue.receipt.assert_called_once_with(path, {'placement': None})


@unittest.skipUnless(sys.platform == 'linux', 'Linux kernel thread affinity')
class Kernel(unittest.TestCase):
    def test_only_fresh_children_and_their_threads_are_rebound(self):
        allowed = os.sched_getaffinity(0)
        if len(allowed) < 2:
            self.skipTest('Need two CPUs for the affinity transition')
        first, second = sorted(allowed)[:2]
        helper = """
import os, sys, threading
os.nice(10)
sys.path.insert(0, sys.argv[1])
import placement_gate
done = threading.Event()
thread = threading.Thread(target=done.wait, args=(15,))
thread.start()
try:
    count = placement_gate.tasks(None, {int(sys.argv[2])}, apply=True)
    print(thread.native_id, count, flush=True)
    sys.stdin.buffer.read(1)
finally:
    done.set()
    thread.join()
"""
        with subprocess.Popen([sys.executable, '-IB', '-c', helper, str(HERE), str(first)],
                              stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
            try:
                tid, count = map(int, child.stdout.readline().split())
                self.assertEqual(count, 2)
                self.assertEqual(gate.tasks(child, {first}, apply=False), 2)
                with self.assertRaisesRegex(ValueError, 'affinity'):
                    gate.tasks(child, {second}, apply=False)
                self.assertEqual(gate.tasks(child, {second}, apply=True), 2)
                for task in (child.pid, tid):
                    self.assertEqual(os.sched_getaffinity(task), {second})
            finally:
                child.stdin.close()
        self.assertEqual(child.returncode, 0)
        self.assertEqual(os.sched_getaffinity(0), allowed)
        with self.assertRaisesRegex(ValueError, 'exit'):
            gate.tasks(child, {first}, apply=True)


if __name__ == '__main__':
    unittest.main()
