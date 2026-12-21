"""E1153. Exercise the isolated primary adapter with real Rust packet routing."""
from contextlib import nullcontext
from hashlib import sha256
from io import BytesIO
from pathlib import Path
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arena
from actor_recurrent_cpu import scatter
from actor_route import build
from descriptor_carry import Update
import native
import native_forward
import routed_upload as trial
from routed_upload import graph, stock
from test_actor_route import frame
from test_native_frames import frame as wire


class CPU:
    """Rehearse compact_frame on CPU, preserving the original graph inputs."""
    def __init__(self, key, history, *, static):
        self.key, self.history, self.static = key, history, static

    def upload(self, packet, *shape):
        self.packet, self.shape = packet, shape

    def scatter(self):
        result = scatter(self.packet, self.shape, self.key, self.history)
        self.index = result.index
        for dest, src in zip(self.static, result.static, strict=True):
            dest.copy_(src)


def entry(static, call):
    output = []

    def replay():
        output[:] = call(static)
    return static, SimpleNamespace(replay=replay), output


def stream():
    # A 36-game tail. Each frame retires one deal. Force capacity
    # fallback on the third frame, and the narrow cutoff on the last.
    parts = []
    for turn in range(5):
        pieces = [(0, 1, 0)]*80 if turn == 2 else [(1, 0, 0), (1, 3, 3), (0, 0, 0)]
        rows = []
        for i in range(396+turn, 432):
            raw = bytearray(frame([pieces], actions=2)[1][8:])
            raw[8] = (i+turn) % 2
            rows.append((i, raw))
        done = [(395+turn, 0, turn, 0)] if turn else []
        parts.extend(wire(rows, done))
    return b''.join(parts)


class Integration:
    def setUp(self):
        torch.set_num_threads(1)
        self.enterContext(patch.object(stock, 'WINDOWS' if self.path.suffix == '.dll' else 'LINUX',
                                       sha256(self.path.read_bytes()).hexdigest()))
        hook = stock.Hook
        self.enterContext(patch.object(stock, 'Hook', lambda index, d, pinned: hook(index, d)))
        self.enterContext(patch.object(stock, 'Compact', CPU))
        self.enterContext(patch.object(trial, 'Compact', CPU))
        self.enterContext(patch.object(trial, '_router', trial.Router))
        self.enterContext(patch.object(arena, 'descriptor_rows', None, create=True))
        # Replace CUDA capture and graph replay only. Run the actual policy
        # forward, representative gather and E1108 receive projection.
        def init(capture, net, bf16, compact):
            capture.net = net
        self.enterContext(patch.object(trial.RolloutGraphs, '__init__', init))
        self.enterContext(patch.object(trial._Capture, '_capture',
                                       lambda c, static: entry(static, c._forward)))

    @torch.inference_mode()
    def test_same_actor_through_retirements_overflow_and_new_weights(self):
        spec = dict(version=2, profile='manual-compact-9-pass', cardIds=['fixture'],
                    dimensions=dict(state=48, board=32, actions=36))
        with torch.random.fork_rng(devices=[]), patch.object(
                graph.model, 'card_features', return_value=torch.ones(2, 8)):
            torch.random.default_generator.manual_seed(1153)
            net = graph.model.Policy(spec, width=192, depth=3).eval()
        graphs = SimpleNamespace(net=net, entries={}, compact=True, lean=False, bf16=True, replays=0)
        for n in (32, 64):
            static = (torch.empty(n, 48, dtype=torch.int32), torch.empty(n, 160, 32, dtype=torch.int32),
                      torch.empty(n, 32, 36, dtype=torch.int32), torch.empty(n, 192))
            graphs.entries[n, 160, 32] = entry(static, lambda x: graph.forward(net, x))

        def play(verify):
            runtime = dict(Driver=native.Driver)
            update = Update(True)
            context = trial.install(self.path, verify=verify) if verify is not None else nullcontext()
            with context as stats, stock.upload(runtime, self.path) as actor, update.collect():
                proc = SimpleNamespace(stdin=BytesIO(), stdout=BytesIO(stream()))
                jobs = [dict(corp='net', runner='net', index=i) for i in range(432)]
                d = runtime['Driver'](proc, jobs, 384, True, shadow=True, defer_hashes=True)
                d.started, d.remaining = 396, [36]
                memory = native_forward.Forward(net, graphs, 432, optimized=True)
                outputs = []
                for _ in range(5):
                    batch = d.receive(0)['batch']
                    scores, value, hidden, _ = memory.step(batch, bf16=True)
                    outputs.extend(x.clone() for x in (scores, value, hidden))
                    saved = arena.descriptor_rows(batch)
                    self.assertEqual([x.tobytes() for x in saved], [x['row'] for x in batch])
                    d.send(0, [0]*len(batch))
                proof = actor.finish()
            self.assertIs(stock.Primary, trial.STOCK)
            self.assertIs(runtime['Driver'], native.Driver)
            if verify is not None:
                self.assertIsNone(actor.index.router)
                self.assertIsNone(actor.index.route)
            return proof, stats, [h.digest() for h in d.hashes], [*outputs, memory._history]

        before = None
        for step in range(2):
            dense, _, hashes, reference = play(None)
            proof, stats, actual, outputs = play(step == 0)
            self.assertEqual(actual, hashes)
            self.assertEqual(stats['calls'], 2)
            self.assertEqual(stats['rows'], 35+33)
            self.assertEqual(stats['checked'], 2 if not step else 0)
            self.assertEqual(stats['captures'], 1-step)
            self.assertEqual((stats['dense_calls'], stats['dense_rows']), (3, 36+34+32))
            self.assertEqual(stats['bytes'], 2*64*160*7)
            self.assertEqual(proof, dict(dense, upload_bytes=dense['upload_bytes']+stats['bytes']))
            for x, y in zip(reference, outputs, strict=True):
                torch.testing.assert_close(x, y, rtol=1e-5, atol=1e-5)
            if before is not None:
                self.assertFalse(torch.equal(before, outputs[4]))
            before = outputs[4]
            net.value[-2].bias.add_(.5)


class RoutedTests(unittest.TestCase):
    def test_cannot_accept_stale_or_aliased_history(self):
        dense = [torch.zeros(4, 1) for _ in range(4)]
        actions = torch.ones(4, 1, 2, dtype=torch.int32)
        result = [t.clone() for t in dense]
        result[3][-1] += 1  # Padding is outside the policy output.
        trial._check(dense, result, actions, 3)
        with self.assertRaisesRegex(ValueError, 'diverged'):
            trial._check(dense, result, actions, 4)
        with self.assertRaisesRegex(ValueError, 'Overlapping'):
            trial._check(dense, dense, actions, 3)
        actions[1, 0, 1] = 0
        with self.assertRaisesRegex(ValueError, 'mask'):
            trial._check(dense, result, actions, 3)

    def test_partial_or_nested_trials_restore_the_stock_path(self):
        with patch.object(trial, '_router', return_value=None):
            with self.assertRaisesRegex(ValueError, 'No complete'):
                with trial.install('unused'):
                    with self.assertRaisesRegex(ValueError, 'Nested'):
                        with trial.install('unused'):
                            self.fail()
        self.assertIs(stock.Primary, trial.STOCK)

    def test_cpu_rehearsal(self):
        with tempfile.TemporaryDirectory() as temp:
            library = build(temp, prehashed=True)
            subprocess.run([sys.executable, '-IB', __file__, '--ffi', library], check=True)


if __name__ == '__main__':
    if sys.argv[1:2] == ['--ffi']:
        class Loaded(Integration, unittest.TestCase):
            path = Path(sys.argv[2])

        unittest.main(argv=[__file__, 'Loaded'])
    else:
        unittest.main()
