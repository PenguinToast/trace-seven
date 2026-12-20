"""E856. Check restored assignments, verified admission and speculative lifetime."""
from contextlib import contextmanager
from hashlib import sha256
import json
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import time
from types import ModuleType, SimpleNamespace
import unittest
from unittest.mock import Mock, patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from compact_packet import HEADER
import completed_carry as carry
import completed_gate as gate
import completed_overlay as overlay
import descriptor_carry
import duplex_worker
import native
import native_forward
import stock_gate
import stock_upload
import streaming_resident as stream
from test_descriptor_gate import receipt
from test_circuit_activity import crossover


JOBS = ('test-a', 'test-b')
PLAN = gate.Gate(JOBS)
PACKAGE = Path('.neural/cloud-circuit-e851/inputs.tar.gz')
LIB = Path('.neural/completed-e854/completed_stream.dll')
SPEC = dict(version=2, dimensions=dict(state=48, board=32, actions=36), profile='manual-compact-9-pass')


def marker(i, job='test-b'):
    row = receipt(job, 'lane0', i % 40)
    row['log'][1]['iteration'] = row['upload']['iteration'] = i
    row['stage'].update(carry=True, frames=3, rows=486)
    row['completed'] = (dict(library=gate.PIN, submitted=432, ready=400, joined=True)
                        if gate.overlap(JOBS.index(job), i) else None)
    return row


class Evidence(unittest.TestCase):
    def test_restored_blocks_and_repairs(self):
        for device, job in enumerate(JOBS):
            uses = []
            for i in range(240):
                row = marker(i, job)
                checked = PLAN.verify_marker(row, job, 'lane0', i)
                uses.append(checked['completed'] is not None)
                row['completed'] = {} if not uses[-1] else None
                with self.assertRaises(ValueError):
                    PLAN.verify_marker(row, job, 'lane0', i)
            self.assertEqual(uses[:16], [False]*16)
            self.assertEqual(sum(uses), 112)
            self.assertEqual(uses[16:48:8], [bool(device), not device, not device, bool(device)])
        row = marker(16)
        proof = row['completed']
        for field, value in [('library', 'other'), ('ready', 433), ('ready', True), ('submitted', 431),
                             ('joined', False)]:
            with self.assertRaisesRegex(ValueError, 'completed-game evidence'):
                PLAN.verify_marker(dict(row, completed=dict(proof, **{field: value})), 'test-b', 'lane0', 16)
        row['log'][0]['replayed'] = [47]
        row['stage']['fallback'] = True
        with self.assertRaisesRegex(ValueError, 'completed-game evidence'):
            PLAN.verify_marker(row, 'test-b', 'lane0', 16)
        proof.update(submitted=431, joined=False)
        PLAN.verify_marker(row, 'test-b', 'lane0', 16)

    def test_save_clock_counts_only_accepted_updates(self):
        files, clock = crossover(1)
        for run in clock['runs']:
            run.update(start_iteration=0, end_iteration=240)
        evidence = {}
        for j in range(480):
            i, lane = divmod(j, 2)
            choices = 37+j
            epoch = dict(ppo=dict(choices=choices))
            files[f'lane{lane}/{i:04d}.ready.json'] = json.dumps(
                dict(log=[dict(decisions=choices), epoch, epoch, {}])).encode()
            evidence[j] = dict(completed=dict(ready=421) if gate.overlap(1, i) else None, fallback=j == 39)
        with patch.object(gate.Gate, 'verify_archive', return_value=evidence):
            first, second, *rest = PLAN.blocks('test-b', files, clock)
            self.assertEqual(len(rest), 26)
            self.assertEqual((first['repairs'], first['ready'], first['seconds']), (1, 16*421, 16))
            self.assertEqual(first['decisions'], sum(range(37+32, 37+48)))
            self.assertEqual((second['overlap'], second['interior_s']), (False, 24))
            evidence[38]['completed'] = None
            with self.assertRaisesRegex(ValueError, 'Mixed packing'):
                PLAN.blocks('test-b', files, clock)

    def test_reject_unrelated_arena(self):
        with self.assertRaisesRegex(ValueError, 'E851'):
            overlay.inject(b'not a worker', b'')


def module(name, source):
    result = ModuleType(name)
    exec(compile(source, name+'.py', 'exec'), vars(result))
    return result


class Simulator:
    """Private two-row games, out of order retirement and an empty final batch."""
    shadow, defer_hashes, retry = True, True, None
    spec = dict(run_history=True, current_links=True, access_links=True, captions=True, forced_passes=True)

    def __init__(self):
        self.remaining = [432]
        self.frames = iter([(range(384), 0, ()), (range(384), 1, ()),
                            (range(384, 432), 0, reversed(range(384))),
                            (range(384, 432), 1, ()), ((), 0, reversed(range(384, 432)))])

    @contextmanager
    def __call__(self, *args):
        yield self

    def receive(self, _):
        group, side, ended = next(self.frames)
        results = [dict(i=i, winner='corp', steps=2, forced_passes=0) for i in ended]
        self.remaining[0] -= len(results)
        if not group:
            return dict(results=results, batch=[])
        n, size = len(group), 52+33*2+36*2
        data = np.zeros((n, size+4), np.int16)
        rows = data[:, 4:]
        rows[:, :3] = 2, 2, 0
        rows[:, 9] = group
        rows[:, [53, 72, 85]] = 11, 2, 22
        rows[:, 117:120], rows[:, 153:156], rows[:, -2:] = (5, 1, 2), (7, 2, 1), -1
        meta = np.zeros((n, 8), np.int32)
        meta[:, 0], meta[:, 1] = group, side
        meta[:, 2] = np.arange(n)*(size+4)+4
        meta[:, 3:6] = (2, 2, size)
        body = bytes(16*len(results))+data.tobytes()
        header = HEADER.pack(0, len(body), n, len(results))
        actor = SimpleNamespace(index=SimpleNamespace(buf=meta))
        stock_upload.Primary.requests(actor, self, header, body, n)
        return dict(results=results, batch=[dict(i=i, pilot='net', row=b'', side=native.SEATS[side]) for i in group])

    def drain_hashes(self):
        pass

    def send(self, *args):
        pass


@unittest.skipUnless(PACKAGE.is_file() and LIB.is_file() and stream.LIBRARY.is_file(), 'Local worker fixtures')
class Admission(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)
        names = [overlay.PREFIX+k+'.py' for k in ('arena', 'stream_epoch')]
        with tarfile.open(PACKAGE, 'r|gz') as archive:
            found = {m.name: archive.extractfile(m).read() for m in archive if m.name in names}
        updated = overlay.inject(*(found[k] for k in names))
        cls.arena, cls.epoch = (module(k, updated[p]) for k, p in zip(('arena', 'stream_epoch'), names))
        assert sha256(stream.LIBRARY.read_bytes()).hexdigest() == cls.epoch.LIBRARIES['cpu']

    def exercise(self, mode):
        arena, epoch = self.arena, self.epoch
        folder = Path(self.enterContext(TemporaryDirectory()))
        index = 24 if mode == 'control' else 16
        lane = folder/'test-b'/'lane0'
        path = lane/f'{index:04d}.ready.json'
        info = dict(commands=[['workload', str(lane)]], smoke=False, serial=False, rounds=240, starts=[index]*2)
        stats = dict(frames=4, rows=864, cold=0, dynamic=0, indexed=864, indexed_bytes=128, upload_bytes=128)
        queue = SimpleNamespace(read=lambda p: info if p.name == 'run.json' else marker(int(p.name[:4])), receipt=Mock())
        args = SimpleNamespace(device='cpu', length=16, resident=True, pack_readout=False)
        config = dict(seed=8, version=2, maxSteps=5, parallel=384, profile=True)
        jobs = [dict(index=i, corp='net', runner='net') for i in range(432)]

        def forward(batch, **kw):
            n = len(batch)
            return torch.zeros(n, 2), torch.zeros(n), torch.zeros(n, 192), time.perf_counter()

        def indexed(simulator, play, args, kwargs):
            return play(*args, simulator=simulator, **kwargs), stats

        with (patch.dict(sys.modules, arena=arena, stream_epoch=epoch),
              patch.multiple(gate, LIBRARY=LIB, PIN=carry.WINDOWS),
              patch.object(stock_gate, 'primary', indexed),
              patch.object(stock_upload.Primary, 'requests', return_value=[]),
              patch.object(native_forward, 'Forward', return_value=SimpleNamespace(step=forward, upload_bytes=128)),
              patch.object(arena, 'print', Mock(), create=True),
              patch.object(epoch, 'library', return_value=stream.LIBRARY),
              patch.object(epoch, 'peaks', wraps=epoch.peaks) as peaks,
              patch.object(epoch.shared, 'Ordered'), patch.object(epoch, 'Streamed'),
              PLAN.install(folder, 0, queue)):
            phase = duplex_worker._Gate(folder, 0, info['starts'], False, time.monotonic()+15, None)
            phase.event('rollout')
            model = SimpleNamespace(spec=SPEC, train=Mock(), training=False, eval=Mock())
            results, histories = arena.play(config, jobs, {'net': model},
                                            True, True, simulator=Simulator(), packed_rollout=True)
            self.assertIsNone(arena.descriptor_done)
            self.assertEqual(len(histories), 864)
            with self.assertRaisesRegex(ValueError, 'Unverified descriptor'):
                stream.stage([], SPEC, 'cpu', stream.LIBRARY)
            if mode == 'abort':
                raise RuntimeError('referee stopped')
            row = dict(log=marker(index)['log'])
            if mode == 'repair':
                retry = Simulator()
                retry.shadow, retry.reference, retry.retry = False, True, [0]
                retry.frames = iter([((), 0, (0,))])
                arena.play(config, jobs[:1], {}, False, simulator=retry)
                replacement = histories[0][0]
                changed = replacement[0].copy()
                changed[9] = 12345
                histories[0][0] = (changed, *replacement[1:])
                row['log'][0]['replayed'] = [0]
            seqs, *_ = native._prepare_credit(results, histories, 432, False, None)
            cache, _ = epoch.prepare(args, seqs, SPEC, True, True)
            self.assertEqual(peaks.call_count, int(mode != 'join'))
            self.assertEqual(cache.ordered_peaks, [2, 1])
            self.assertEqual(cache.states[0, 5].item(), 12345 if mode == 'repair' else 0)
            queue.receipt(path, row)
            phase.event('saved')
        sent = queue.receipt.call_args.args[1]
        self.assertEqual(sent['stage']['fallback'], mode == 'repair')
        if mode == 'control':
            self.assertIsNone(sent['completed'])
        else:
            self.assertEqual(sent['completed']['submitted'], 432)
            self.assertEqual(sent['completed']['joined'], mode == 'join')

    def test_real_terminal_order_and_repair(self):
        for mode in ('join', 'control', 'repair'):
            with self.subTest(mode=mode):
                self.exercise(mode)

    def test_referee_failure_drains_and_restores(self):
        original = descriptor_carry.Update
        with patch.object(carry.Completed, 'close', autospec=True, side_effect=carry.Completed.close) as close:
            with self.assertRaisesRegex(RuntimeError, 'referee stopped'):
                self.exercise('abort')
        close.assert_called_once()
        pack = close.call_args.args[0]
        self.assertFalse(pack.owned or pack.jobs)
        self.assertIs(descriptor_carry.Update, original)


if __name__ == '__main__':
    unittest.main()
