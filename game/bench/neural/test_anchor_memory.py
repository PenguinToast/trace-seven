"""E994. Replay only the same learner's authenticated seat histories."""
from dataclasses import replace
from hashlib import sha256
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from anchor_memory import AGES, LENGTH, PROFILE, Memory, batch, loss
from arena import _record
from model import Policy
from native import _prepare_credit
from test_belief_loss import SPEC, seat


CONFIG = dict(lineage='1'*64, seed=2929, games=1, keep=2, width=16)
POLICY = '2'*64


def sample(turns=5, *, labels=False, width=16, games=1):
    """Use the same menu recorder, post-game labels and CPU credit path as the learner."""
    results, tapes, receipts = [], [], []
    sim = SimpleNamespace(trace=[], digests=[])
    sheets = [seat(s, labels=labels).rows for s in range(2)]
    for j in range(games):
        pending, trace = {}, []
        h = sha256()
        for t in range(turns):
            for side in range(2):
                key = j, ('corp', 'runner')[side]
                row = sheets[side][t%5].copy()
                row[2:4] = -1, 0
                row[9] = j + t
                n = int(row[1])
                move = (t+side) % n
                h.update(row.nbytes.to_bytes(4, 'little') + row.tobytes() + move.to_bytes(4, 'little'))
                trace.append(move)
                logits = np.arange(n, dtype=np.float32)*.4
                output = np.empty((1, n+1+width), dtype=np.float32)
                output[0, :n] = logits - np.log(np.exp(logits).sum())
                output[0, n:] = (1+side)*t/100.
                _record(pending, [key], [row], [move], output, n, True)
        for side, name in enumerate(('corp', 'runner')):
            tape = pending[j, name]
            tape.prior_counts = [i+side for i in range(turns)]
            tape[-1][0][3] = 1-2*side
            tapes.append(tape)
        sim.trace.append(trace)
        sim.digests.append(h.hexdigest())
        results.append(dict(i=j, winner='corp', steps=2*turns+1, forced_passes=1))
        receipts.append(dict(deal=j, winner='corp', steps=2*turns+1, passes=1, digest=h.hexdigest()))
    seqs = _prepare_credit(results, tapes, games, False, None, anchor_menus=True)[0]
    return seqs, tapes, sim, results, receipts


def learner():
    return Policy(dict(SPEC, profile=PROFILE), width=16, depth=2, mechanics=True)


class Anchors(unittest.TestCase):
    def test_unverified_or_changed_trajectories_and_labels_are_rejected(self):
        source = Memory(**CONFIG)
        with self.assertRaises(ValueError):
            source.accept(0, POLICY, *sample(labels=True))
        for failure in ('missing', 'result', 'moves', 'row', 'menu', 'memory', 'chosen', 'timing'):
            with self.subTest(case=failure), self.assertRaises(ValueError):
                seqs, tapes, sim, results, verdicts = sample()
                if failure == 'missing':
                    verdicts.pop()
                elif failure == 'result':
                    results[0]['winner'] = 'runner'
                elif failure == 'moves':
                    sim.trace[0][0] = 1
                elif failure == 'row':
                    seqs[0].rows[3][9] += 1
                elif failure == 'menu':
                    tapes[0][0][4][1] += .2
                elif failure == 'memory':
                    seqs[0].behavior[0][2][:] = 1
                elif failure == 'chosen':
                    tapes[0][0][4][:] = tapes[0][0][4][::-1]
                else:
                    tapes[0].prior_counts[2] = 1
                source.accept(0, POLICY, seqs, tapes, sim, results, verdicts)
        self.assertEqual(source.draw(0, 2, pass_index=0), ())

    def test_winner_never_changes_sampling_state_inputs_or_targets(self):
        rollout = sample(20)
        seqs, _, _, results, verdicts = rollout
        before = Memory(**CONFIG).accept(0, POLICY, *rollout)
        for seq in seqs:
            seq.result *= -1
            seq.rows[-1][3] = seq.result
            seq.advantages *= -1
            seq.returns *= -1
        results[0]['winner'] = verdicts[0]['winner'] = 'runner'
        after = Memory(**CONFIG).accept(0, POLICY, *rollout)
        self.assertNotEqual(before.history[0].verdict, after.history[0].verdict)
        self.assertEqual(before.draw(1, 2, pass_index=1), after.draw(1, 2, pass_index=1))

    def test_owned_data_truncation_forced_rows_and_no_target_inputs(self):
        net = learner()
        rollout = sample(turns=18)
        memory = Memory(**dict(CONFIG, keep=4)).accept(0, POLICY, *rollout)
        chunks = memory.draw(1, 4, pass_index=0)
        inputs, fixed, active = batch(chunks, net)
        self.assertEqual(set((c.start, c.seat) for c in chunks), {(0, 0), (0, 1), (16, 0), (16, 1)})
        self.assertEqual(int(active.sum()), 30)
        for i, chunk in enumerate(chunks):
            for raw in chunk.rows:
                row = np.frombuffer(raw, dtype='<i2')
                self.assertEqual(tuple(row[2:4]), (-1, 0))
                self.assertEqual(len(row), 52+32*row[0]+36*row[1])
            pos = i*LENGTH
            self.assertTrue((inputs[0][pos:pos+LENGTH, 0] == chunk.seat).all())
            self.assertFalse(active[pos+3])
            self.assertAlmostEqual(float(inputs[-1][i, 0]), (1+chunk.seat)*chunk.start/100)
        for seq, tape in zip(*rollout[:2], strict=True):
            for row, _, _, hidden, menu in tape:
                row[:] = -123
                hidden[:] = np.nan
                menu[:] = np.nan
            seq.advantages[:] = 1.e4
            seq.returns[:] = -1.e4
        again, same, mask = batch(chunks, net)
        for x, y in zip((*inputs, fixed, active), (*again, same, mask), strict=True):
            self.assertTrue(torch.equal(x, y))
            self.assertFalse(y.requires_grad)
        with self.assertRaises(ValueError):
            batch((replace(chunks[0], seat=1-chunks[0].seat),), net)

    def test_policy_only_kl_and_gradients_match_direct_unpadded_forward(self):
        torch.manual_seed(994)
        net = learner()
        chunks = Memory(**CONFIG).accept(0, POLICY, *sample()).draw(1, 2, pass_index=1)
        inputs, fixed, active = batch(chunks, net)
        actual = loss(net, chunks)
        self.assertGreater(actual.item(), 0.)
        actual.backward()
        grads = {k: x.grad.clone() for k, x in net.named_parameters() if x.grad is not None}
        self.assertFalse(any(k.startswith(('belief.', 'effects.', 'value.')) for k in grads))
        self.assertTrue(any(k.startswith('policy.') for k in grads))
        self.assertTrue(any(k.startswith('history.') for k in grads))
        net.zero_grad(set_to_none=True)
        terms = []
        for i, c in enumerate(chunks):
            pos = i*LENGTH
            rows = slice(pos, pos+len(c.rows))
            logits = net(*(x[rows] for x in inputs[:3]), inputs[3][i:i+1], compute_belief=False)[0]
            for j, target in enumerate(c.targets):
                prior = torch.tensor(np.frombuffer(target, dtype='<f4'))
                n = len(prior)
                if n > 1:
                    now = logits[j, :n].log_softmax(0)
                    terms.append((now.exp() * (now-prior)).sum())
        self.assertEqual(len(terms), int(active.sum()))
        expected = torch.stack(terms).mean()
        torch.testing.assert_close(actual, expected)
        expected.backward()
        for k, param in net.named_parameters():
            if k in grads:
                torch.testing.assert_close(param.grad, grads[k], atol=1e-6, rtol=1e-4)

    def test_replay_order_eviction_and_resume(self):
        rollout = sample(18)
        memory = Memory(**CONFIG)
        for i in range(AGES+2):
            snapshot, pin = memory.snapshot()
            restored = Memory.restore(snapshot, pin, cursor=i, **CONFIG)
            self.assertEqual(restored, memory)
            for k in (0, 1):
                self.assertEqual(memory.draw(i, 3, pass_index=k), restored.draw(i, 3, pass_index=k))
            memory = memory.accept(i, POLICY, *rollout)
            self.assertEqual(memory.snapshot(), restored.accept(i, POLICY, *rollout).snapshot())
        self.assertEqual([entry.update for entry in memory.history], list(range(2, AGES+2)))
        with self.assertRaises(ValueError):
            memory.draw(0, 8, pass_index=0)
        with self.assertRaises(ValueError):
            memory.draw(memory.cursor+1, 8, pass_index=1)
        with self.assertRaises(ValueError):
            memory.accept(memory.cursor-1, POLICY, *rollout)
        for bad in ({'lineage': 'a'*64}, {'seed': 12}, {'cursor': memory.cursor}, {'keep': 1}):
            with self.assertRaises(ValueError):
                Memory.restore(snapshot, pin, **(CONFIG | {'cursor': i} | bad))
        with self.assertRaises(ValueError):
            Memory.restore(snapshot+b' ', pin, cursor=i, **CONFIG)


def benchmark():
    """Offline CPU fixture, four board entries and 1–3 options per seat observation."""
    from time import perf_counter

    if torch.cuda.is_available():
        raise ValueError('Hide CUDA for this isolated diagnostic')
    torch.manual_seed(994)
    torch.set_num_threads(1)
    # Deliberately repeat one synthetic rollout for storage and timing only.
    rollout = sample(turns=224, games=432, width=192)
    net = Policy(dict(SPEC, profile=PROFILE), width=192, depth=3, mechanics=True)
    memory = Memory(CONFIG['lineage'], CONFIG['seed'], 192)
    timings = []
    for i in range(AGES):
        start = perf_counter()
        memory = memory.accept(i, POLICY, *rollout)
        timings.append(perf_counter()-start)
    start = perf_counter()
    payload, pin = memory.snapshot()
    saved = perf_counter()-start
    begin = perf_counter()
    restored = Memory.restore(payload, pin, lineage=memory.lineage, cursor=AGES, seed=memory.seed, width=192)
    elapsed = perf_counter()-begin
    blocks = memory.draw(AGES, 64, pass_index=0)
    if memory != restored or blocks != restored.draw(AGES, 64, pass_index=0):
        raise ValueError('Changed restart replay')
    times = []
    for _ in range(3):
        net.zero_grad(set_to_none=True)
        now = perf_counter()
        objective = loss(net, blocks)
        objective.backward()
        times.append(perf_counter()-now)
    return dict(rows=sum(len(s.rows) for s in rollout[0]), capture_s=sum(timings)/AGES,
                bytes=len(payload), sha256=pin, save_s=saved, restore_s=elapsed, kl=float(objective.detach()),
                active=int(batch(blocks, net)[2].sum()), kl_backward_s=times)


if __name__ == '__main__':
    if sys.argv[1:] == ['--benchmark']:
        import json
        print(json.dumps(benchmark(), allow_nan=False))
    else:
        unittest.main()
