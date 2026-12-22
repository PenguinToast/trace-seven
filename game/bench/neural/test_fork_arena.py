"""A retry owns both seat memories even when the ordinary trace is unchanged."""
from hashlib import sha256
from types import SimpleNamespace
import unittest

import numpy as np
import torch

from fork_arena import Recorder, align
from fork_history import target
from test_fork_history import row


def driver(ids, *, primary=False):
    return SimpleNamespace(jobs=[dict(index=i) for i in ids], shadow=primary,
                           hashes=[sha256() for _ in ids], trace=[[] for _ in ids])


def step(see, sim, j, observation, move, value, memories, *, indexed=False):
    raw = observation.tobytes()
    if indexed:
        raw = memoryview(raw)
    sim.hashes[j].update(len(raw).to_bytes(4, 'little')+raw)
    scores = np.array([[*np.log([.25, .625, .125]), value, 0., 0.]], dtype=np.float32)
    see([dict(i=j, row=raw)], SimpleNamespace(_history=memories), scores, 3, [move])
    sim.trace[j].append(move)
    sim.hashes[j].update(move.to_bytes(4, 'little'))


def receipts(original, replaced):
    original.digests = [h.hexdigest() for h in original.hashes]
    ends = [dict(i=i, steps=len(t), forced_passes=0, winner='runner')
            for i, t in enumerate(original.trace)]
    audit = [dict(deal=i, winner='runner', steps=e['steps'], passes=0, digest=original.digests[i])
             for i, e in enumerate(ends)]
    return ends, dict(checked=audit, replayed=replaced, disputed=replaced)


class RecorderTest(unittest.TestCase):
    def test_sparse_observation_keeps_prefix_clock_and_late_action_evidence(self):
        def play(sparse, tamper=False, single_only=False, indexed=False):
            recorder = Recorder(1, 'A', 31, width=2, sparse=sparse, single_only=single_only)
            original = driver([0], primary=True)
            see = recorder.bind(original)
            memory = torch.arange(4, dtype=torch.float32).view(2, 2)
            for r in (row(1), row(7, 0), row(7), row(8), row(9), row(10), row(10, 0)):
                step(see, original, 0, r, 1, .25, None if single_only else memory, indexed=indexed)
            if tamper:
                original.trace[0][-1] = 2
            return recorder.verified(original, *receipts(original, []))['data'][0]

        full, fast = play(False), play(True)
        indexed = play(True, indexed=True)
        single = play(True, single_only=True, indexed=True)
        self.assertTrue({'after', 'clocks', 'observed'}.isdisjoint(single))
        for key in ('offset', 'tick', 'bootstrap', 'pair', 'before', 'future', 'prefix'):
            self.assertEqual(full[key], fast[key])
            self.assertEqual(full[key], indexed[key])
            self.assertEqual(full[key], single[key])
        self.assertEqual(fast['offset'], 1)
        self.assertEqual(full['clocks'].times, fast['clocks'].times)
        self.assertEqual(full['clocks'].times, indexed['clocks'].times)
        torch.testing.assert_close(full['after'], fast['after'])
        with self.assertRaisesRegex(ValueError, 'unverified'):
            play(True, True)
        for position in (2, 3, 4, -1):
            wrong = row(1)
            wrong[position] = 2
            sim = driver([0], primary=True)
            with self.assertRaisesRegex(ValueError, 'outside fork'):
                step(Recorder(1, 'A', 31, width=2, sparse=True).bind(sim),
                     sim, 0, wrong, 1, .25, torch.zeros(2, 2))

    def test_retry_same_trace_different_outputs_and_compact_slot(self):
        recorder = Recorder(3, 'A', 31, width=2)
        original = driver(range(3), primary=True)
        observe = recorder.bind(original)
        memory = torch.arange(12, dtype=torch.float32).view(6, 2)
        for i in range(3):
            step(observe, original, i, row(7), 1, .25, memory)
            step(observe, original, i, row(8, 0), 2, -.5, memory)
        old = recorder.history.data[2]
        repair = driver([2])
        retry = recorder.bind(repair)
        restored = memory[:2]+40
        step(retry, repair, 0, row(7), 1, -.25, restored)
        step(retry, repair, 0, row(8, 0), 2, .25, restored)
        self.assertEqual(repair.hashes[0].digest(), original.hashes[2].digest())
        with self.assertRaisesRegex(ValueError, 'Stale'):
            observe([], None, np.empty((0, 6)), 3, [])
        with self.assertRaisesRegex(ValueError, 'fresh TS'):
            recorder.bind(driver([2]))
        live = recorder.verified(original, *receipts(original, [2]))
        a, b, c = live['data']
        self.assertEqual([r['before'] for r in (a, b, c)], [.25, .25, -.25])
        self.assertEqual(c['pair'], old['pair'])
        self.assertEqual(c['offset'], 0)
        self.assertEqual(recorder.history.options, [3]*3)
        torch.testing.assert_close(b['after'], memory[2:4])
        torch.testing.assert_close(c['after'], restored)
        with self.assertRaisesRegex(ValueError, 'stale'):
            recorder.verified(original, *receipts(original, [2]))

    def test_discard_a_retired_opening_and_reject_wrong_verdict(self):
        recorder = Recorder(2, 'A', 31, width=2)
        sim = driver(range(2), primary=True)
        see = recorder.bind(sim)
        memory = torch.zeros(4, 2)
        for i in range(2):
            step(see, sim, i, row(target('A', 31, i)), 0, .25, memory)
        fresh = driver([1])
        step(recorder.bind(fresh), fresh, 0, row(1), 2, .75, memory)
        sim.hashes[1], sim.trace[1] = fresh.hashes[0], fresh.trace[0]
        ends, proof = receipts(sim, [1])
        with self.assertRaisesRegex(ValueError, 'repair'):
            recorder.verified(sim, ends, dict(proof, replayed=[]))
        ends[1]['winner'] = 'corp'
        with self.assertRaisesRegex(ValueError, 'TS disagreement'):
            recorder.verified(sim, ends, proof)
        live = recorder.verified(sim, *receipts(sim, [1]))
        root, retired = live['data']
        self.assertEqual(retired, {})
        corp = SimpleNamespace(result=-1)
        runner = SimpleNamespace(result=1, rows=[row(root['turn'])],
                                 behavior=[(root['pair'].old[0], root['before'], None)])
        runner.rows[0][2] = root['pair'].live
        sequences = [corp, runner, corp, SimpleNamespace(result=1)]
        self.assertEqual(align(live, sequences, {0: .5}), [(runner, 0, root['pair'], .5)])
        with self.assertRaisesRegex(ValueError, 'Extraneous'):
            align(live, sequences, {0: .5, 1: .75})
        runner.behavior[0] = (root['pair'].old[0], .75, None)
        with self.assertRaisesRegex(ValueError, 'Unmatched'):
            align(live, sequences, {0: .5})


if __name__ == '__main__':
    unittest.main()
