"""Block samples estimate the *unclipped-gradient* PPO minibatch, including its masks."""
from hashlib import sha256
from pathlib import Path
import random
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch
from torch.nn import functional as F

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import batches, credit, epoch, update
from model import CHANGES
from ppo_blocks import Population, Sampler, probabilities
from resident import Resident
from test_belief_loss import SPEC, learner, seat


LENGTH = 3
ENTROPY, KL, MECHANICS = .071, .63, .31


def fixture():
    seq = seat(1, labels=False)
    # Make the old chosen probabilities differ from the current policy.
    # Block one has two decisions and one forced row. Block two has a forced transition,
    # a decision and padding. Only the first has a cross-block next state.
    forced = seq.rows[3].copy()
    forced[4:52] = seq.rows[1][4:52]
    seq.rows[1] = forced
    for i, probability in enumerate((.2, 1., .5, 1., .32)):
        h = np.arange(16, dtype=np.float32)/30 + i/5
        seq.behavior[i] = (float(np.log(probability)), .25 - i/8, h)
    credit(seq, .8, .95)
    return seq


def reference(net, cache, blocks):
    """Derive each real row's objective from its own seat and actual menu.

    Do not use learner loss code, sampling weights or Resident target masks.
    """
    inputs, hidden, _, answers, *_ = cache.gather(blocks, LENGTH, False)
    logits, values, _, _, effects = net(*inputs, hidden=hidden, selected=answers, compute_belief=False)
    policies, errors, changes = [], [], []
    for k, (s, start) in enumerate(blocks):
        for i in range(start, min(start+LENGTH, len(s.rows))):
            row = s.rows[i]
            index = k*LENGTH+i-start
            errors.append((values[index]-float(s.returns[i])).square())
            if row[1] > 1:
                lp = logits[index, :int(row[1])].log_softmax(0)
                entropy = -(lp.exp()*lp).sum()
                log_ratio = lp[int(row[2])]-float(np.float32(s.behavior[i][0]))
                ratio = log_ratio.exp()
                advantage = float(s.advantages[i])
                policy = torch.minimum(advantage*ratio, advantage*ratio.clamp(.8, 1.2))
                policies.append(-policy - ENTROPY*entropy + KL*(ratio-1-log_ratio))
            if i+1 < len(s.rows):
                delta = torch.tensor(s.rows[i+1][4:52]-row[4:52], dtype=torch.float32)
                changes.append(F.smooth_l1_loss(effects[index], delta[list(CHANGES)].asinh()))
    loss = .25*torch.stack(errors).mean()
    if policies:
        loss = loss + torch.stack(policies).mean()
    if changes:
        loss = loss + MECHANICS*torch.stack(changes).mean()
    net.zero_grad(set_to_none=True)
    loss.backward()
    return {k: p.grad.detach().clone() for k, p in net.named_parameters() if p.grad is not None}


class BlockDrawTest(unittest.TestCase):
    def setUp(self):
        self.addCleanup(torch.set_num_threads, torch.get_num_threads())
        torch.set_num_threads(1)

    def test_enumerated_preclip_gradient_matches_full_policy_value_and_mechanics(self):
        seq = fixture()
        cache = Resident([seq], SPEC, LENGTH, 'cpu', beliefs=False)
        pop = Population([seq], LENGTH)
        np.testing.assert_array_equal(pop.stats, [[3, 2, 3], [2, 1, 1]])
        blocks = [(seq, 3), (seq, 0)]  # minibatch order differs from storage
        net, opt = learner()
        expected = reference(net, cache, blocks)
        for module in ('effects', 'value', 'policy'):
            self.assertTrue(any(g.abs().max() > 0 for k, g in expected.items() if k.startswith(module+'.')))

        def check_hidden(module, args, kw):
            self.assertTrue(torch.equal(kw['hidden'], torch.from_numpy(seq.behavior[start][2])[None]))

        self.addCleanup(net.register_forward_pre_hook(check_hidden, with_kwargs=True).remove)
        for mode in ('uniform', 'priority'):
            with self.subTest(mode=mode):
                scores = []
                for _, pos in blocks:
                    energy = 0.
                    for i in range(pos, min(pos+3, len(seq.rows))):
                        logp, value, _ = seq.behavior[i]
                        policy = float(seq.advantages[i])*(1-np.exp(logp)) if seq.rows[i][1] > 1 else 0.
                        error = .5*(value-float(seq.returns[i]))*(1-value*value)
                        energy += policy**2+error**2
                    scores.append(energy**.5)
                np.testing.assert_allclose(pop.scores[::-1], scores)
                chance = .5 if mode == 'uniform' else max(.2, min(scores)/sum(scores))
                if mode == 'priority':
                    self.assertLess(chance, .49)
                actual = {k: torch.zeros_like(g) for k, g in expected.items()}
                starts = []
                for roll, prob in ((0., chance), (.999, 1-chance)):
                    sampler = Sampler(pop, mode, SimpleNamespace(random=lambda n: np.full(n, roll)))
                    chosen, draw = sampler.select(blocks)
                    (_, start), = chosen
                    starts.append(start)
                    self.assertEqual((draw.steps, draw.choices, draw.following), (5, 3, 4))
                    self.assertAlmostEqual(float(draw.weights[0])*prob, 1., places=6)
                    with (patch('torch.nn.utils.clip_grad_norm_') as clip, patch.object(opt, 'step')):
                        stats = update(net, opt, chosen, LENGTH, True, False, ENTROPY, KL,
                                       beliefs=False, mechanics_weight=MECHANICS, resident=cache, draw=draw)
                    clip.assert_called_once()
                    self.assertEqual((int(stats[3]), int(stats[0])), (2, 1) if start else (3, 2))
                    for k, p in net.named_parameters():
                        if p.grad is not None:
                            actual[k].add_(p.grad, alpha=float(prob))
                self.assertEqual(sorted(starts), [0, 3])
                torch.testing.assert_close(actual, expected, rtol=2e-5, atol=1e-6)

    def test_odd_leftover_keeps_original_order_weight_and_receipt(self):
        s, t = fixture(), seat(0, labels=False)
        t.rows, t.behavior = t.rows[3:4], t.behavior[3:4]
        credit(t, .8, .95)
        pop = Population([s, t], LENGTH)
        blocks = [(s, 3), (t, 0), (s, 0)]
        np.testing.assert_array_equal(pop.stats[2], [1, 0, 0])
        for roll, expected in ((0., [1, 2]), (.99, [1, 0])):
            sampler = Sampler(pop, 'uniform', SimpleNamespace(random=lambda n: np.full(n, roll)))
            chosen, draw = sampler.select(blocks)
            self.assertEqual([pop.index[id(a), b] for a, b in chosen], expected)
            np.testing.assert_equal(draw.weights, [1., 2.])
            self.assertEqual((draw.steps, draw.choices, draw.following), (6, 3, 4))
            h = sha256(np.array([3, 1, 2, 0, *expected], dtype='<u4').tobytes())
            h.update(np.array([1., 2.], dtype='<f4').tobytes())
            steps, choices = pop.stats[expected, :2].sum(0)
            receipt = sampler.receipt(steps, choices)
            self.assertEqual(receipt, dict(mode='uniform', batches=1, population_blocks=3,
                                           selected_blocks=2, population_steps=6, population_choices=3,
                                           selection_sha256=h.hexdigest()))
            self.assertEqual(sum(map(len, sampler.selected_rows([s, t]))), steps)
            with self.assertRaises(ValueError):
                sampler.receipt(steps, choices+1)
            sampler.select(blocks)
            with self.assertRaises(ValueError):
                sampler.receipt(steps, choices)

    def test_singleton_without_decisions_or_following_trains_only_value(self):
        s = fixture()
        s.rows, s.behavior = s.rows[3:4], s.behavior[3:4]
        credit(s, .8, .95)
        cache = Resident([s], SPEC, LENGTH, 'cpu', beliefs=False)
        net, opt = learner()
        sampler = Population([s], LENGTH).sampler('priority', 4, 0, 0)
        blocks, draw = sampler.select([(s, 0)])
        self.assertEqual((draw.steps, draw.choices, draw.following), (1, 0, 0))
        np.testing.assert_array_equal(draw.weights, [1])
        with patch.object(opt, 'step'):
            stats = update(net, opt, blocks, LENGTH, True, False, beliefs=False, resident=cache, draw=draw)
        self.assertTrue(torch.isfinite(stats).all())
        self.assertTrue(any(p.grad is not None and p.grad.count_nonzero() for p in net.value.parameters()))
        for p in (*net.policy.parameters(), *net.effects.parameters()):
            self.assertTrue(p.grad is None or p.grad.count_nonzero() == 0)
        self.assertEqual(sampler.receipt(1, 0)['selected_blocks'], 1)

    def test_probabilities_invalid_modes_and_incomplete_coverage(self):
        low, high, p, odd = probabilities(np.array([0., 0., 0., 9.]), 'priority')
        np.testing.assert_equal(low, [0, 1])
        np.testing.assert_equal(high, [3, 2])
        np.testing.assert_equal(p, [.2, .5])
        self.assertFalse(len(odd))
        for scores, mode in (([1], 'other'), ([-1], 'uniform'), ([np.nan], 'priority'), ([], 'uniform')):
            with self.assertRaises(ValueError):
                probabilities(np.array(scores), mode)
        s = fixture()
        pop = Population([s], LENGTH)
        sampler = pop.sampler('uniform', 17, 0, 0)
        blocks, draw = sampler.select([(s, 0)])
        with self.assertRaises(ValueError):
            sampler.receipt(3, 2)
        net, opt = learner()
        for options in (dict(beliefs=True), dict(runner_barrier=.01), dict(backward_only=True)):
            with self.assertRaises(ValueError):
                update(net, opt, blocks, LENGTH, True, False, draw=draw, **dict({'beliefs': False}, **options))
        s.value_weights = np.ones(len(s.rows))
        with self.assertRaises(ValueError):
            Population([s], LENGTH)

    def test_both_epochs_keep_shuffle_rng_separate_and_report_actual_coverage(self):
        seqs = [fixture(), seat(0, labels=False)]
        pop = Population(seqs, LENGTH)
        cache = Resident(seqs, SPEC, LENGTH, 'cpu', beliefs=False)
        args = SimpleNamespace(length=LENGTH, batch=9, entropy=.003, kl_penalty=.2,
                               belief_mode='none', profile=True, bucket=True)
        net, opt = learner()
        rng, shuffle = random.Random(2), random.Random(2)
        for i in range(2):
            sampler = pop.sampler('priority', 19, 2, i)
            report = epoch(net, opt, seqs, args, rng, rl=True, resident=cache, sampler=sampler)
            repeated = pop.sampler('priority', 19, 2, i)
            for chunk in batches(seqs, LENGTH, args.batch, shuffle, bucket=True):
                repeated.select(chunk)
            self.assertEqual(rng.getstate(), shuffle.getstate())
            self.assertEqual(report['block_sample'], repeated.receipt(report['steps'], report['choices']))
            self.assertEqual(report['block_sample']['selected_blocks'], 3)
            self.assertEqual(report['block_sample']['population_steps'], 10)
            self.assertEqual(report['padding']['steps']['live'], report['steps'])
            self.assertEqual(report['padding']['steps']['allocated'], 9)


if __name__ == '__main__':
    unittest.main()
