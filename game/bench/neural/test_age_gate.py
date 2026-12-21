"""E1115. Check real CPU resident targets, the two epochs, and restart evidence."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import age_gate as gate
import duplex_worker
import streaming_resident


def sample():
    def sequence(side, menus):
        n = len(menus)
        return SimpleNamespace(rows=[np.array([1, k, 0, 0, side], np.int16) for k in menus],
                               behavior=[(-.75, .25, np.ones(4, np.float32))]*n,
                               returns=np.linspace(0., .5, n, dtype=np.float32),
                               advantages=np.resize(np.array([.3, -.1, .8], np.float32), n))
    return [sequence(0, [2, 2]), sequence(1, [1, 2, 1, 3]*132),
            sequence(0, [1, 4]), sequence(1, [3, 1, 3])]


def cache(sequences):
    return streaming_resident._Cache(sequences, 'cpu', [len(s.rows) for s in sequences])


def log(i):
    count = 269
    return [dict(iteration=i, teacher_free=True, games=2, decisions=count,
                 rollout_sha256='3'*64, behavior_sha256='4'*64),
            dict(ppo=dict(choices=count)), dict(ppo=dict(choices=count)),
            dict(shared=dict(device='cpu'), effective_lr=3e-6)]


class Gate(unittest.TestCase):
    def test_exact_clock_across_blocks_singletons_and_resets(self):
        seqs = sample()
        originals = [seq.advantages.copy() for seq in seqs]
        resident = cache(seqs)
        expected = resident.targets.clone()
        ordinary = gate.stage(resident, seqs, False)
        self.assertTrue(torch.equal(resident.targets, expected))
        self.assertEqual(ordinary['changed'], 0)
        self.assertEqual(ordinary['mass'], 266)
        proof = gate.stage(resident, seqs, True)
        self.assertEqual((proof['counts'], proof['late'], proof['corp']), ([264, 2], 8, 3))
        self.assertEqual(proof['before'], ordinary['after'])
        pos = 0
        weights = []
        for seq, original in zip(seqs, originals, strict=True):
            np.testing.assert_array_equal(seq.advantages, original)
            prior = 0
            for row in seq.rows:
                if row[4] == 1 and row[1] > 1:
                    w = 1.4269149573503586/(1+prior/128)**.5
                    expected[pos, 3] = float(expected[pos, 3])*w
                    weights.append(w)
                    prior += 1
                pos += 1
        self.assertAlmostEqual(proof['mass'], sum(weights))
        self.assertAlmostEqual(proof['squared'], sum(w*w for w in weights))
        self.assertTrue(torch.equal(resident.targets, expected))
        with self.assertRaisesRegex(ValueError, 'Wrong seat or credit'):
            gate.stage(resident, seqs, True)  # no double application
        seqs[1].rows[16][4] = 0
        with self.assertRaisesRegex(ValueError, 'Wrong seat or credit'):
            gate.stage(cache(seqs), seqs, True)

    def test_ppo_gradient_change_is_exactly_the_runner_surrogate(self):
        import learning

        class Independent(torch.nn.Module):
            device = torch.device('cpu')

            def __init__(self):
                super().__init__()
                self.scores = torch.nn.Parameter(torch.full((32,), .03))
                self.values = torch.nn.Parameter(torch.zeros(32))
                self.effects = torch.nn.Parameter(torch.ones(32, len(learning.CHANGES)))

            def forward(self, *args, **kwargs):
                scores = torch.stack((self.scores, torch.zeros_like(self.scores)), 1)
                return scores, self.values, None, None, self.effects

        # One complete recurrent block per side. Use the real compact gather,
        # two legal choices per row, nonzero entropy and KL derivatives.
        seqs = []
        for side in (0, 1):
            n = 16
            seqs.append(learning.Sequence([np.array([1, 2, 0, 0, side])]*n, 1,
                                          [(-.75, .25, np.ones(4, np.float32))]*n,
                                          np.full(n, .5, np.float32), np.full(n, .3, np.float32)))
        resident = cache(seqs)
        resident.rows = torch.arange(32).view(2, 16)
        resident.valid = torch.ones(2, 16, dtype=torch.bool)
        resident.shapes = [(1, 2, False, 16)]*2
        resident.info = torch.tensor([[0, 1, 0, 2, 0, 0]]*32)
        resident.bpos, resident.apos = torch.arange(1), torch.arange(2)
        resident.states = torch.zeros(33, learning.STATE)
        resident.board = torch.ones(1, 32)
        resident.actions = torch.ones(2, 36)
        net = Independent()
        opt = torch.optim.AdamW(net.parameters())

        def gradients(enabled):
            gate.stage(resident, seqs, enabled)
            learning.update(net, opt, [(s, 0) for s in seqs], 16, True, False, .003, .2,
                            beliefs=False, resident=resident, backward_only=True)
            return [p.grad.clone() for p in net.parameters()]

        policy, critic, mechanics = gradients(False)
        other, values, effects = gradients(True)
        self.assertTrue(torch.equal(critic, values) and torch.equal(mechanics, effects))
        self.assertTrue(torch.equal(policy[:16], other[:16]))
        p = torch.sigmoid(torch.tensor(.03))
        delta = .3*(torch.tensor(gate._weights(16))-1)
        torch.testing.assert_close(other[16:]-policy[16:], -delta*(p.log()+.75).exp()*(1-p)/32,
                                   atol=2e-9, rtol=1e-5)

    def test_unchanged_target_table_required_through_both_epochs(self):
        seqs = sample()
        resident = cache(seqs)
        proof = gate.stage(resident, seqs, True)
        layout = SimpleNamespace(cache=resident)
        ordered = SimpleNamespace(plan=SimpleNamespace(layout=layout), run=lambda **kw: None)
        passes = gate._Passes(ordered, resident, proof)
        passes.run(resident=resident)
        with self.assertRaisesRegex(ValueError, 'Incomplete'):
            passes.finish()
        with self.assertRaisesRegex(ValueError, 'changed before'):
            passes.run(resident=cache(seqs))
        ordered.run = lambda resident: resident.targets[:, 0].zero_()
        with self.assertRaisesRegex(ValueError, 'changed during'):
            passes.run(resident=resident)

    def test_resume_crossed_arms_and_fail_closed_receipts(self):
        for device in (0, 1):
            for slot in (0, 1):
                with self.subTest(device=device, slot=slot):
                    self.resume(device, slot)

    def resume(self, device, slot):
        folder = Path('worker')
        root = folder/gate.JOBS[device]
        lane = root/f'lane{slot}'
        info = dict(smoke=True, commands=[['native', str(root/f'lane{s}')] for s in (0, 1)],
                    starts=[2, 2], rounds=4)
        receipts, views = [], []
        queue = SimpleNamespace(read=lambda _: info, receipt=lambda path, row: receipts.append(row))
        barrier = SimpleNamespace(index=4+slot, step=2)
        args = SimpleNamespace(epochs=2, lr=3e-6, output=lane, device='cpu')

        def prepare(config, sequences, spec, teacher_free, shared):
            barrier.step = 3
            resident = cache(sequences)
            plan = SimpleNamespace(layout=SimpleNamespace(cache=resident))
            ordered = SimpleNamespace(plan=plan, run=lambda resident: views.append(resident.targets.clone()),
                                      finish=lambda: True)
            return resident, ordered

        stream = SimpleNamespace(prepare=prepare)
        with (patch.dict(sys.modules, stream_epoch=stream), patch.object(duplex_worker, '_Gate', lambda: barrier),
              gate.install(folder, slot, queue, device)):
            duplex_worker._Gate()
            for i in (2, 3):
                barrier.index, barrier.step = 2*i+slot, 2
                seqs = sample()
                resident, ordered = stream.prepare(args, seqs, {}, True, True)
                row = dict(log=log(i))
                path = lane/f'{i:04d}.ready.json'
                ordered.run(resident=resident)
                with self.assertRaisesRegex(ValueError, 'Wrong staged'):
                    queue.receipt(path, row)
                ordered.run(resident=resident)
                self.assertTrue(ordered.finish())
                self.assertTrue(torch.equal(views[-1], views[-2]))
                self.assertEqual(torch.equal(views[-1], cache(seqs).targets), slot == device)
                queue.receipt(path, row)
                with self.assertRaisesRegex(ValueError, 'Missing or repeated'):
                    queue.receipt(path, row)
        self.assertIs(stream.prepare, prepare)
        self.assertEqual([r['age']['iteration'] for r in receipts], [2, 3])
        proof = receipts[-1]['age']
        self.assertIs(proof['enabled'], device != slot)
        gate.verify(proof, device, 3, True, slot=slot, log=log(3))
        for bad in (dict(iteration=2), dict(enabled=slot == device), dict(slot=1-slot),
                    dict(behavior_sha256='5'*64), dict(rollout_sha256='6'*64), dict(changed=-1),
                    dict(counts=[264, True]), dict(late=9), dict(mass=float('nan')),
                    dict(passes=[proof['after']]), dict(corp=2), dict(extra=True)):
            with self.assertRaises(ValueError):
                gate.verify(dict(proof, **bad), device, 3, True, slot=slot, log=log(3))


if __name__ == '__main__':
    unittest.main()
