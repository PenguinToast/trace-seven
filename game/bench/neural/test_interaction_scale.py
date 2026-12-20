"""Verify the archived diagonal-head scale calculation without any captures."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import interaction_scale as scale


class InteractionScaleTest(unittest.TestCase):
    def test_direct_fp32_residual_gradient_and_trajectory_sums(self):
        # Two games with one intervening forced row. It occupies a real
        # minibatch slot but must not tick the voluntary GAE clock.
        shape = np.array([[0, 0, 5, 2, 3], [0, 0, 4, 1, 2], [0, 1, 3, 2, 2],
                          [0, 0, 4, 2, 3], [1, 0, 5, 2, 3], [1, 1, 3, 2, 2]])
        scores = np.zeros((5, 14))
        scores[:, :4] = shape[shape[:, 3] > 1][:, [0, 1, 3, 4]]
        scores[:, 10] = [.04, .01, .04, .04, .01]
        data = {k: scores[:, i] for i, k in enumerate(('game', 'seat', 'count', 'phase'))}
        data.update(z=np.array([1, -1, 1, -1, 1]), v=np.array([0., .5, .25, -.2, .3]))
        moves = torch.arange(20, dtype=torch.float32).reshape(5, 2, 2)/10
        context = torch.tensor([[2., 1.], [-1., .5], [3., 1.], [2., 2.], [.2, 1.]])
        logits = torch.tensor([[0., 1.], [.5, 0.], [0., -.5], [-1., 0.], [.5, 1.]])
        weights = torch.zeros(2, 2, requires_grad=True)
        seats = data['seat'].astype(int)
        residual = (moves*context[:, None]*weights[seats, None]).sum(-1)
        selected = (logits+residual).log_softmax(1)[:, 0]
        centered = moves-(logits.softmax(1)[:, :, None]*moves).sum(1, keepdim=True)
        data.update(chosen=centered[:, 0].numpy(), draw=centered[:, 1].numpy(), context=context.numpy())
        sequences, grad, metrics = scale.prepare(data, shape, scores, 0)
        credit = torch.tensor([.85, -1.5, .75, -.8, .7])
        expected, = torch.autograd.grad((selected*credit).mean(), weights)
        batches = scale.schedule(sequences, grad, seats, 541)
        np.testing.assert_allclose(batches, np.stack([expected.numpy()]*2), atol=1e-7)
        w = np.array([1., 2.])
        draw = (data['draw']*data['context'])[[0, 2, 3]] @ w
        stats = metrics[0].score(w)
        self.assertAlmostEqual(stats['rms'], np.sqrt(np.mean(draw**2)))
        self.assertAlmostEqual(stats['trajectory_rms'], np.sqrt(((draw[0]+draw[1])**2+draw[2]**2)/2))
        self.assertAlmostEqual(stats['sibling_rms'], .2)
        with self.assertRaisesRegex(ValueError, 'Mismatched'):
            scale.prepare(data, shape, scores[::-1], 0)

    def test_zero_moment_inherited_counter_and_clipping_match_adamw(self):
        rng = np.random.default_rng(789)
        g = rng.normal(size=(27, 2, 2, 5)).astype(np.float32)
        g[1::2] *= .003
        g[1:4, :, 1] = 0.
        gain = 2.
        for age in (0, 10000):
            first, end, norm = scale.adam(g, gain, age)
            np.testing.assert_allclose(norm, np.linalg.norm(g*gain, axis=(-1, -2)))
            for seed in range(2):
                w = torch.nn.Parameter(torch.zeros(2, 5))
                optimizer = torch.optim.AdamW([w], lr=scale.RATE)
                optimizer.state[w] = dict(step=torch.tensor(float(age)), exp_avg=torch.zeros_like(w),
                                          exp_avg_sq=torch.zeros_like(w))
                for i, grad in enumerate(g[:, seed]):
                    w.grad = -gain*torch.from_numpy(grad)
                    torch.nn.utils.clip_grad_norm_([w], 1.)
                    optimizer.step()
                    if i == 0:
                        np.testing.assert_allclose(first[seed], gain*w.detach().numpy(), atol=2e-10)
                np.testing.assert_allclose(end[seed], gain*w.detach().numpy(), atol=2e-10)

    def test_empty_forced_block_is_a_zero_gradient_step(self):
        sequences = [SimpleNamespace(rows=[(2, 1, -1)])]
        grads = scale.schedule(sequences, np.zeros((0, 4), np.float32), np.array([], dtype=int), 557)
        np.testing.assert_array_equal(grads, np.zeros((2, 2, 4)))
        self.assertFalse(scale.adam(grads, 1., 10000)[1].any())


if __name__ == '__main__':
    unittest.main()
