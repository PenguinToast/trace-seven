"""E547 CPU checks for decision time, isolated PPO gradients and resume."""
from copy import deepcopy
import io
from pathlib import Path
import random
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import action_delta as delta
import learning
from model import batch_rows
from resident import Resident
from test_belief_loss import learner, seat


def history(side):
    seq = seat(side, labels=False)
    seq.rows[-1][3] = seq.result
    seq.behavior = [(logp, v, h) for (logp, _, h), v in zip(
        seq.behavior, (.25, -.5, .75, -.75, 1.), strict=True)]
    learning.credit(seq, .8, .95)
    return seq


def epoch(policy, opt, head, *, resident=False, lessons=False):
    sequences = [history(0), history(1), history(0), history(1)]
    delta.prepare(sequences, 2, ordinary=1 if lessons else 2)
    args = SimpleNamespace(length=3, batch=6, entropy=.003, kl_penalty=.2, belief_mode='none')
    cache = Resident(sequences, policy.spec, args.length, policy.device, beliefs=False) if resident else None
    # Use the existing outcome hook, changing only the choice of target slicer.
    with patch.object(learning, 'flatline', delta):
        return learning.epoch(policy, opt, sequences, args, random.Random(2), rl=True, hazard=head, resident=cache)


class ActionDeltaTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def exact(self, first, second):
        torch.testing.assert_close(first, second, rtol=0, atol=0)

    def test_only_same_seat_voluntary_rows_tick_even_across_block_boundaries(self):
        a, b = history(0), history(1)
        original = [x.copy() for x in (a.returns, a.advantages, b.returns, b.advantages)]
        receipt = delta.prepare([a, b], 1)
        self.assertEqual((receipt['choices'], receipt['terminal']), ([4, 4], [2, 2]))
        self.assertEqual(a.action_delta.tolist(), [.5, 1.5, .25, delta.MASK, 0.])
        self.assertEqual(b.action_delta.tolist(), [.5, 1.5, -1.75, delta.MASK, -2.])
        for old, new in zip(original, (a.returns, a.advantages, b.returns, b.advantages), strict=True):
            np.testing.assert_array_equal(old, new)
        self.assertFalse(a.action_delta.flags.writeable)
        labels = delta.batch_labels([(b, 3), (a, 0), (a, 3)], 3)
        self.assertEqual(labels.tolist(), [delta.MASK, -2., delta.MASK, .5, 1.5, .25, delta.MASK, 0., delta.MASK])
        # Changing an unobserved label, a forced-row forecast or the other
        # player's private value cannot change this seat's target.
        a.rows[0][-1] = 123
        a.behavior[3] = (0., 1., None)
        b.behavior[0] = (0., -1., None)
        np.testing.assert_equal(delta.label(a), a.action_delta)
        self.assertNotEqual(delta.prepare([a, b], 1)['labels_sha256'], receipt['labels_sha256'])
        self.assertEqual(delta.targets([.5], -1).tolist(), [-1.5])
        self.assertEqual(delta.targets([], 1).tolist(), [])

    def test_forced_only_tails_lesson_mask_and_invalid_evidence(self):
        def one(side):
            result = 1-2*side
            return learning.Sequence([[1, 2, 1, 0, side], [1, 1, 0, result, side]], result,
                                     [(0., .5, None), (0., -.5, None)])

        seqs = [one(side) for _ in range(432) for side in (0, 1)]
        receipt = delta.prepare(seqs, 432)
        self.assertEqual((receipt['choices'], receipt['terminal']), ([430, 430], [430, 430]))
        self.assertEqual(seqs[-5].action_delta.tolist(), [-1.5, delta.MASK])
        self.assertIsNone(delta.batch_labels([(s, 0) for s in seqs[-4:]]+[(seqs[0], 1)], 16))
        for column, bad in ((1, 0), (2, 2), (2, -1), (3, 1), (4, 1)):
            seq = one(0)
            seq.rows[0][column] = bad
            with self.assertRaises(ValueError):
                delta.label(seq)
        with self.assertRaisesRegex(ValueError, 'pair'):
            delta.prepare([one(0), one(0)], 1)
        for bad in (float('inf'), float('nan'), -1.01):
            with self.assertRaises(ValueError):
                delta.targets([bad], -1)
        with self.assertRaises(ValueError):
            delta.batch_labels([(one(0), 0)], 1)

    def test_resolved_projection_uses_only_selected_valid_features(self):
        net, _ = learner()
        rows = [history(0).rows[0]]*3
        x = batch_rows(rows, 'cpu', net.spec)
        h = torch.zeros(3, net.width)
        normal = net(*x, h)
        chosen = net(*x, h, selected=torch.tensor([0, 1, 0]), return_chosen=True)
        self.assertEqual(len(normal), 4)
        self.exact(normal, chosen[:4])
        self.assertFalse(torch.equal(chosen[-1][0], chosen[-1][1]))
        labels = np.array([1., -.5, delta.MASK], dtype=np.float32)
        grads = []
        for mode in delta.MODES:
            head = delta.ActionDelta(net, mode)
            features = chosen[-1].detach().clone().requires_grad_()
            loss = head.loss(features, labels)
            self.assertAlmostEqual(loss.item(), .625 * delta.WEIGHT)
            self.assertEqual(head.report()['choices'], 2)
            loss.backward()
            self.assertTrue(features.grad is None or not features.grad.count_nonzero())
            head.optimizer.step()
            head.optimizer.zero_grad(set_to_none=True)
            features.grad = None
            head.loss(features, labels).backward()
            grads.append([p.grad.clone() for p in head.head.parameters()])
            if mode == 'detached':
                self.assertIsNone(features.grad)
            else:
                self.assertGreater(features.grad[:2].abs().sum().item(), 0.)
                self.assertEqual(features.grad[2].count_nonzero(), 0)
            # Neither a differentiable target nor an invalid mask is admitted.
            with self.assertRaises(ValueError):
                head.loss(features, torch.tensor(labels, requires_grad=True))
            with self.assertRaises(ValueError):
                head.loss(features, np.full(3, delta.MASK, dtype=np.float32))
        self.exact(*grads)

    def test_detached_matches_plain_ppo_even_with_a_clipped_probe(self):
        for resident in (False, True):
            base, opt = learner()
            probe, other = learner()
            rng = torch.get_rng_state()
            head = delta.ActionDelta(probe, 'detached')
            self.exact(rng, torch.get_rng_state())
            self.assertFalse({id(p) for p in head.head.parameters()} & {id(p) for p in probe.parameters()})
            with torch.no_grad():
                head.head[-1].bias.fill_(100.)
            for _ in range(2):
                plain = epoch(base, opt, None, resident=resident)
                result = epoch(probe, other, head, resident=resident)
                report = result.pop('hazard')
                self.assertEqual(report['choices'], 16)
                self.assertGreater(report['mse'], 9000.)
                self.assertEqual(plain, result)
                self.exact(base.state_dict(), probe.state_dict())
                self.exact(opt.state_dict(), other.state_dict())

    def test_lesson_and_forced_only_batches_cannot_advance_auxiliary_adamw(self):
        net, optimizer = learner()
        head = delta.ActionDelta(net, 'shared')
        epoch(net, optimizer, head)
        before = head.snapshot()
        sequences = [history(0), history(1), history(0), history(1)]
        delta.prepare(sequences, 2, ordinary=1)
        with patch.object(learning, 'flatline', delta):
            for index, start, length in ((0, 3, 1), (2, 0, 5)):
                learning.update(net, optimizer, [(sequences[index], start)], length,
                                rl=True, amp=False, beliefs=False, hazard=head)
        after = head.snapshot()
        self.assertGreater(before['steps'], 0)
        for key in ('head', 'optimizer', 'steps'):
            self.exact(after[key], before[key])

    def test_shared_updates_policy_and_restores_the_next_optimizer_step_exactly(self):
        for mode in delta.MODES:
            policy, opt = learner()
            head = delta.ActionDelta(policy, mode)
            report = epoch(policy, opt, head, lessons=True)['hazard']
            state = head.snapshot()
            self.assertEqual((report['choices'], report['batches']), (8, state['steps']))
            if mode == 'shared':
                base, other = learner()
                epoch(base, other, None, lessons=True)
                self.assertFalse(torch.equal(base.readout.out.weight, policy.readout.out.weight))
            dst = io.BytesIO()
            torch.save(state, dst)
            dst.seek(0)
            restored = delta.ActionDelta(policy, mode, torch.load(dst, weights_only=True, map_location='cpu'))
            features = torch.arange(32).reshape(2, 16).float()
            for h in (head, restored):
                h.optimizer.zero_grad(set_to_none=True)
                h.loss(features, np.array([-1., .5], np.float32)).backward()
                h.optimizer.step()
            after, resumed = head.snapshot(), restored.snapshot()
            self.assertEqual(after['steps'], state['steps']+1)
            for key in ('head', 'optimizer'):
                self.exact(after.pop(key), resumed.pop(key))
            self.assertEqual(after, resumed)
            for bad in (dict(state, mode='other'), dict(state, steps=state['steps']+1), dict(state, horizon=3)):
                with self.assertRaises(ValueError):
                    delta.ActionDelta(policy, mode, bad)
            for key in ('step', 'exp_avg', 'exp_avg_sq'):
                bad = deepcopy(state)
                bad['optimizer']['state'][0][key].fill_(float('nan'))
                with self.assertRaisesRegex(ValueError, 'optimizer'):
                    delta.ActionDelta(policy, mode, bad)


if __name__ == '__main__':
    unittest.main()
