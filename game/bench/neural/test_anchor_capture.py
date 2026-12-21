"""E1002. CPU contracts on the real packed recorder, credit and repair paths.

The driver below emits synthetic compact rows and mimics final TS receipts for
unit tests. It does not substitute for a live independent verifier. The same
suite runs with the sealed modules ahead of this directory on sys.path.
"""
from contextlib import contextmanager, nullcontext
from copy import copy
from dataclasses import replace
from hashlib import sha256
from pathlib import Path
import random
import sys
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.append(str(Path(__file__).resolve().parent))
import anchor_capture as capture
from anchor_memory import Memory, PROFILE, batch
import arena
from descriptor_carry import Frames
from model import Policy
from native import _prepare_credit
from native_audit import replace_games, retire_disputes
from test_belief_loss import SPEC, seat


CONFIG = dict(lineage='b'*64, seed=19, games=3, keep=4, width=16)
POLICY = 'c'*64


class Driver:
    spec = dict(run_history=True, current_links=True, access_links=True,
                captions=True, forced_passes=True)
    defer_hashes = True

    def __init__(self, indices, turns):
        self.retry = list(indices)
        self.jobs = [dict(index=i, corp='net', runner='net') for i in indices]
        self.remaining = [len(indices)]
        self.trace = [[] for _ in indices]
        self.hashers = [sha256() for _ in indices]
        self.sheets = [seat(i, labels=False).rows for i in (0, 1)]
        self.tick, self.steps = 0, 2*turns
        self.frames = Frames()

    @contextmanager
    def __call__(self, *args):
        yield self

    def receive(self, worker):
        if self.tick == self.steps:
            self.remaining[worker] = 0
            self.digests = [h.hexdigest() for h in self.hashers]
            results = [dict(i=i, winner='runner' if j%2 else 'corp',
                            steps=self.steps+1, forced_passes=1) for i, j in enumerate(self.retry)]
            return dict(results=results, batch=[])
        self.batch = []
        for i, j in enumerate(self.retry):
            side = (self.tick+j)%2
            row = self.sheets[side][(self.tick//2+j)%5].copy()
            row[2:4] = -1, 0
            row[9] += j
            self.batch.append(dict(i=i, pilot='net', side=('corp', 'runner')[side],
                                   row=memoryview(row.tobytes())))
        return dict(results=[], batch=self.batch)

    def drain_hashes(self):
        for item, h in zip(self.batch, self.hashers, strict=True):
            raw = item['row']
            h.update(len(raw).to_bytes(4, 'little'))
            h.update(raw)

    def retain(self, batch):
        # Same decoder layout and actual private descriptor storage as primary.
        entries = np.zeros((len(batch), 8), dtype=np.int32)
        data = bytearray()
        for i, item in enumerate(batch):
            row = np.frombuffer(item['row'], dtype='<i2')
            data.extend(bytes(8))
            entries[i, :6] = i, row[4], len(data)//2, row[0], row[1], len(row)
            data.extend(row.tobytes())
        return self.frames.retain(data, entries)

    def send(self, worker, moves):
        for trace, h, move in zip(self.trace, self.hashers, moves, strict=True):
            trace.append(move)
            h.update(move.to_bytes(4, 'little'))
        self.tick += 1


def rollout(net, indices=(0, 1, 2), turns=19, *, mode='primary', menus=False, order=True):
    sim = Driver(indices, turns)
    # Only the sealed overlay exposes descriptor retention. A normal source
    # checkout uses the equivalent direct copy for the synchronous path.
    primary = mode == 'primary' and hasattr(arena, 'descriptor_rows')
    with patch.object(arena, 'descriptor_rows', sim.retain) if primary else nullcontext():
        results, tapes = arena.play(dict(seed=123, parallel=3, maxSteps=100), sim.jobs, {'net': net},
                                    sample=True, record=True, simulator=sim, record_order=order,
                                    record_menu=menus, packed_rollout=True, pinned_readback=mode == 'pinned')
    return results, tapes, sim


def prepare(results, tapes, sim):
    verdicts = [dict(deal=r['i'], winner=r['winner'], steps=r['steps'], passes=r['forced_passes'],
                     digest=sim.digests[r['i']]) for r in results]
    # The sealed credit function accepts ordinary behavior only. Keep a
    # full-menu reference for comparison without touching its row objects.
    ordinary = tapes
    if len(tapes[0][0]) == 5:
        ordinary = []
        for tape in tapes:
            view = copy(tape)
            view[:] = [step[:4] for step in tape]
            ordinary.append(view)
    sequences = _prepare_credit(results, ordinary, len(results), False, None)[0]
    return sequences, tapes, sim, results, verdicts


class SparseTests(unittest.TestCase):
    def setUp(self):
        torch.manual_seed(119)
        self.net = Policy(dict(SPEC, profile=PROFILE), width=16, depth=2, mechanics=True).eval()
        self.memory = Memory(**CONFIG)

    def test_packed_primary_and_readbacks_equal_full_recorder_without_new_draws(self):
        for mode in ('primary', 'retry', 'pinned'):
            with self.subTest(mode=mode):
                baseline = rollout(self.net, mode=mode, order=False)
                full = prepare(*rollout(self.net, mode=mode, menus=True))
                expected = self.memory.accept(0, POLICY, *full)
                sparse = prepare(*rollout(self.net, mode=mode))
                self.assertEqual(sparse[2].trace, baseline[2].trace)
                self.assertEqual(sparse[2].digests, baseline[2].digests)
                self.assertEqual(sparse[2].trace, full[2].trace)
                self.assertTrue(all(len(s) == 4 for t in sparse[1] for s in t))
                rng = random.getstate(), torch.get_rng_state(), np.random.get_state()
                with patch.object(capture, '_menu', wraps=capture._menu) as spy:
                    successor = capture.accept(self.memory, 0, POLICY, *sparse)
                    retained = sum(len(c.rows) for c in successor.history[0].chunks)
                    self.assertEqual(spy.call_count, retained)
                    self.assertLess(retained, sum(map(len, sparse[1])))
                self.assertEqual(rng[0], random.getstate())
                self.assertTrue(torch.equal(rng[1], torch.get_rng_state()))
                np.testing.assert_equal(rng[2], np.random.get_state())
                self.assertEqual(expected.snapshot(), successor.snapshot())
                for tape in sparse[1]:
                    for row, _, _, hidden in tape:
                        row[:] = 5
                        hidden[:] = 3
                self.assertEqual(expected.snapshot(), successor.snapshot())

    def test_disputed_and_retired_replacements_use_global_order_and_final_receipts(self):
        # One retired game and one disagreement. Retry jobs are renumbered 0,1.
        results, tapes, sim = rollout(self.net)
        stale = prepare(results, tapes, sim)[4]
        results[2]['winner'] = None
        kept = retire_disputes(results, tapes[:4], [1])
        recovered, fresh, retry = rollout(self.net, [1, 2], turns=21, mode='retry')
        merged = replace_games(results, kept, sim, recovered, fresh, retry)
        args = prepare(results, merged, sim)
        memory = replace(self.memory, keep=12)
        with self.assertRaises(ValueError):
            capture.accept(memory, 0, POLICY, *args[:-1], stale)
        with self.assertRaises(ValueError):
            capture.accept(memory, 0, POLICY, args[0], tapes, *args[2:])
        successor = capture.accept(memory, 0, POLICY, *args)
        counts = {(c.deal, c.seat): len(c.rows) for c in successor.history[0].chunks if c.start}
        self.assertEqual(counts, {(j, side): 3 if j == 0 else 5 for j in range(3) for side in (0, 1)})

    @torch.no_grad()
    def test_replaying_later_blocks_recreates_every_voluntary_behavior_menu(self):
        # Every fixture has a second chunk. Its correct starting state is
        # this seat's hidden state *before* acting at observation 16.
        memory = replace(self.memory, keep=12)
        for mode in ('primary', 'retry', 'pinned'):
            with self.subTest(mode=mode):
                args = prepare(*rollout(self.net, mode=mode))
                successor = capture.accept(memory, 0, POLICY, *args)
                chunks = [c for c in successor.history[0].chunks if c.start]
                self.assertEqual(len(chunks), 6)
                inputs, fixed, active = batch(chunks, self.net)
                self.assertTrue(inputs[-1].abs().sum(dim=1).gt(0).all())
                logits = self.net(*inputs, compute_belief=False)[0].float()
                valid = active[:, None] & (inputs[2][:, :, 1] != 0)
                torch.testing.assert_close(logits.log_softmax(1)[valid], fixed[valid], rtol=0, atol=2e-6)

    def test_fail_closed_on_changed_layout_padding_or_menu(self):
        seqs, tapes, sim, results, receipts = prepare(*rollout(self.net, turns=5))
        memory = replace(self.memory, keep=6)
        self.assertRaises(ValueError, capture.enable_order, b'unknown', b'arena')
        row, chosen, value, hidden = tapes[0][0]
        self.assertEqual(int(row[1]), 2)
        frame = hidden.base[0]
        for bad in ('detached', 'offset', 'padding', 'illegal', 'value', 'order', 'labels'):
            saved = frame.copy()
            order = tapes[0].prior_counts
            before = tapes[0][0]
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                if bad in ('detached', 'offset'):
                    other = hidden.copy() if bad == 'detached' else frame[-17:-1]
                    tapes[0][0] = (row, chosen, value, other)
                    seqs[0].behavior[0] = (chosen, value, other)
                elif bad == 'padding':
                    frame[2] = -7.
                elif bad == 'illegal':
                    frame[1-int(row[2])] = -100.
                elif bad == 'value':
                    frame[3] += 1
                elif bad == 'order':
                    tapes[0].prior_counts = None
                else:
                    row[-1] = 0
                capture.accept(memory, 0, POLICY, seqs, tapes, sim, results, receipts)
            tapes[0].prior_counts = order
            frame[:] = saved
            row[-1] = -1
            tapes[0][0], seqs[0].behavior[0] = before, before[1:]
        self.assertEqual(memory.cursor, 0)

    def test_restore_replays_same_past_only_and_rejects_malformed_history(self):
        args = prepare(*rollout(self.net))
        successor = capture.accept(self.memory, 0, POLICY, *args)
        self.assertFalse(self.memory.draw(0, 1, pass_index=0))
        payload, digest = successor.snapshot()
        restored = capture.restore(payload, digest, cursor=1, **CONFIG)
        for epoch in range(2):
            self.assertEqual(restored.draw(1, 3, pass_index=epoch), successor.draw(1, 3, pass_index=epoch))
        self.assertEqual(capture.accept(restored, 1, POLICY, *args), capture.accept(successor, 1, POLICY, *args))
        with self.assertRaises(ValueError):
            capture.restore(payload, digest, cursor=2, **CONFIG)
        with self.assertRaises(ValueError):
            capture.restore(payload+b' ', digest, cursor=1, **CONFIG)
        generation, = successor.history
        block, *others = generation.chunks
        for invalid in (others[0], replace(block, hidden=b''), replace(block, deal=3),
                        replace(block, rows=(*block.rows[:-1], block.rows[-1]+bytes(8))),
                        replace(block, targets=(bytes(4), *block.targets[1:]))):
            damaged = replace(successor, history=(replace(generation, chunks=(invalid, *others)),))
            with self.assertRaises(ValueError):
                capture.restore(*damaged.snapshot(), cursor=1, **CONFIG)


if __name__ == '__main__':
    unittest.main()
