"""E1165. Compare the actual staged PPO cache to the independent E726 target."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import duplex_worker
import fast_credit
import lag_gate as gate
import native
import streaming_resident
import two_step_credit


def sample(prepare=fast_credit.prepare, *, blocks=False):
    rng = np.random.default_rng(1165)
    results = [dict(i=0, winner='runner'), dict(i=1, winner='corp')]
    trajectories = []
    for game in range(1 if blocks else 2):
        for side in (0, 1):
            if blocks:
                menus = [2]*16
            elif game == 0:
                menus = [2, 1, 2] if not side else [1, 2, 1, 3]*132+[2, 1, 3, 1]
            else:
                menus = [1, 4] if not side else [1, 2, 1]
            result = 1 if side != game else -1
            values = rng.uniform(-1, 1, len(menus)).astype(np.float32).tolist()
            if not blocks and (game, side) == (0, 1):
                values[-4], values[-2] = .63, -.90  # delayed penultimate advantage changes sign
            history = []
            for j, (legal, value) in enumerate(zip(menus, values, strict=True)):
                row = np.array([1, legal, 0, result if j == len(menus)-1 else 0, side], np.int16)
                history.append((row, -.75, value, np.ones(4, np.float32)))
            trajectories.append(history)
    n = len(trajectories)//2
    return prepare(results[:n], trajectories, n, False, None)[0]


def cache(sequences):
    return streaming_resident._Cache(sequences, 'cpu', [len(s.rows) for s in sequences])


def log(i):
    count = 270
    return [dict(iteration=i, teacher_free=True, games=2, decisions=count,
                 rollout_sha256='3'*64, behavior_sha256='4'*64),
            dict(ppo=dict(choices=count)), dict(ppo=dict(choices=count)),
            dict(shared=dict(device='cpu'), effective_lr=3e-6)]


class Gate(unittest.TestCase):
    def test_staged_credit_matches_unrounded_two_step_with_forced_actions_and_multiple_games(self):
        for prepare in (native._prepare_credit, fast_credit.prepare):
            with self.subTest(prepare=prepare.__name__):
                seqs = sample(prepare)
                resident = cache(seqs)
                original = resident.targets.numpy().copy()
                expected = original.copy()
                normal = gate.stage(resident, seqs, False)
                self.assertEqual(normal['changed'], 0)
                self.assertEqual(resident.targets.numpy().tobytes(), original.tobytes())
                pos = 0
                for s in seqs:
                    side, active, delayed = two_step_credit._seat(s)
                    if side:
                        expected[pos:pos+len(active), 3] = delayed
                    pos += len(active)
                seq = seqs[1]
                before = seq.advantages.copy()
                proof = gate.stage(resident, seqs, True)
                self.assertEqual(resident.targets.numpy().tobytes(), expected.tobytes())
                self.assertEqual(cache(seqs).targets.numpy().tobytes(), original.tobytes())
                self.assertEqual(normal['before'], proof['before'])
                self.assertEqual((proof['counts'], proof['corp'], proof['eligible']), ([266, 1], 3, 265))
                self.assertEqual(proof['changed'], int(np.count_nonzero(original[:, 3] != expected[:, 3])))
                self.assertEqual(proof['flips'], int(np.count_nonzero(original[:, 3]*expected[:, 3] < 0)))
                self.assertGreater(proof['flips'], 0)
                self.assertLess(before[-4], 0)
                actual = expected[len(seqs[0].rows):len(seqs[0].rows)+len(before), 3]
                self.assertEqual(actual[-4], np.float32(.37))
                # Adding .2 times the next stored advantage would lose precision.
                used = np.flatnonzero([r[1] > 1 for r in seq.rows])
                naive = before[used[:-1]].astype(float) + .2*before[used[1:]].astype(float)
                self.assertTrue(np.any(actual[used[:-1]] != naive.astype(np.float32)))
                with self.assertRaisesRegex(ValueError, 'ordinary credit'):
                    gate.stage(resident, seqs, True)

    def test_corruption_rejected_before_any_write(self):
        for field in ('returns', 'advantages', 'behavior', 'rows', 'cache', 'result'):
            with self.subTest(field=field):
                seqs = sample()
                runner = seqs[-1]
                if field in ('returns', 'advantages'):
                    getattr(runner, field)[0] += .125
                if field == 'behavior':
                    runner.behavior[-1] = (-.75, float('nan'), np.ones(4, np.float32))
                if field == 'rows':
                    runner.rows[0][4] = 0
                if field == 'result':
                    runner.result *= -1
                resident = cache(seqs)
                if field == 'cache':
                    resident.targets[-1, 0] += .125
                original = resident.targets.numpy().tobytes()
                with self.assertRaises(ValueError):
                    gate.stage(resident, seqs, True)
                self.assertEqual(original, resident.targets.numpy().tobytes())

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
        seqs = sample(blocks=True)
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
        delayed = two_step_credit._seat(seqs[1])[2]
        delta = torch.from_numpy(delayed-seqs[1].advantages)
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
        self.assertEqual([r['lag']['iteration'] for r in receipts], [2, 3])
        proof = receipts[-1]['lag']
        self.assertIs(proof['enabled'], device != slot)
        gate.verify(proof, device, 3, True, slot=slot, log=log(3))
        for bad in (dict(iteration=2), dict(enabled=slot == device), dict(slot=1-slot),
                    dict(behavior_sha256='5'*64), dict(rollout_sha256='6'*64), dict(changed=-1),
                    dict(counts=[266, True]), dict(eligible=1), dict(flips=-1), dict(flips=266),
                    dict(changed=266), dict(flips=True), dict(counts=[267, 0]),
                    dict(passes=[proof['after']]), dict(corp=2), dict(extra=True)):
            with self.assertRaises(ValueError):
                gate.verify(dict(proof, **bad), device, 3, True, slot=slot, log=log(3))


if __name__ == '__main__':
    unittest.main()
