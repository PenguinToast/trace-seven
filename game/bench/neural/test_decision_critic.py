"""Decision-dependent value loss must not change actor credit or recurrent input."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
from learning import _host_batch, decision_critic, update
from resident import Resident
from test_belief_loss import SPEC, learner, seat
import test_native_resume as fixture
import test_uncertainty


def menus(seq, confident=()):
    records = []
    for i, (row, (_, v, h)) in enumerate(zip(seq.rows, seq.behavior, strict=True)):
        n = int(row[1])
        p = np.full(n, 1./n)
        if i in confident:
            p[:] = .005 / (n - 1)
            p[0] = .995
        logp = np.log(p).astype(np.float32)
        seq.behavior[i] = float(logp[row[2]]), v, h
        records.append(logp)
    return records


class ValueLoss(unittest.TestCase):
    def test_fixed_seat_weight_even_for_unlikely_sample_and_opposite_result(self):
        a, b, c, d = seqs = [seat(s, False) for s in (0, 1, 1, 0)]
        logged = [menus(a, (1,)), menus(b), menus(c), menus(d)]
        self.assertLess(np.exp(a.behavior[1][0]), .01)
        a.result = -a.result
        credit = [(s.advantages.copy(), s.returns.copy()) for s in seqs]
        report = decision_critic(seqs, logged)
        self.assertEqual(report['corp']['quiet'], 3)
        self.assertEqual(report['runner']['quiet'], 2)
        np.testing.assert_allclose(a.value_weights, np.array([1, .25, 1, .25, 1]) * 10/7.75)
        for group in ((a, d), (b, c)):
            self.assertAlmostEqual(sum(float(s.value_weights.sum()) for s in group), 10., places=5)
        for seq, original in zip(seqs, credit):
            np.testing.assert_array_equal((seq.advantages, seq.returns), original)

    def test_tail_weight_and_value_derivative_match_with_and_without_staging(self):
        net, opt = learner()
        seqs = [seat(s, False) for s in (0, 1)]
        decision_critic(seqs, [menus(s) for s in seqs])
        blocks = [(seqs[1], 3), (seqs[0], 0)]
        cache = Resident(seqs, SPEC, 3, 'cpu', beliefs=False)
        host = _host_batch(net, blocks, 3, True, False)
        torch.testing.assert_close(host, cache.gather(blocks, 3, False), rtol=0, atol=0)
        y, valid, _, _, weights = host[2].unbind(1)
        self.assertEqual(weights[2], 0)
        self.assertEqual(weights[0], weights[1]/4)
        for resident in (cache, None):
            values = []
            def save_value(module, inputs, output):
                output[1].retain_grad()
                values.append(output[1])
            with net.register_forward_hook(save_value):
                stats = update(net, opt, blocks, 3, True, False, beliefs=False,
                               backward_only=True, resident=resident)
            v, = values
            torch.testing.assert_close(v.grad, .5 * (v.detach()-y) * weights / valid.sum())
            torch.testing.assert_close(stats[4], ((v.detach()-y).square()*valid).sum())
        seqs[0].value_weights = None
        with self.assertRaisesRegex(ValueError, 'Mixed critic'):
            Resident(seqs, SPEC, 3, 'cpu')


class Restart(unittest.TestCase):
    setUp = fixture.NativeResumeTest.setUp
    args = fixture.NativeResumeTest.args
    simulate = fixture.NativeResumeTest.simulate
    play = test_uncertainty.TrialTests.play
    assert_identical = fixture.NativeResumeTest.assert_identical

    def test_original_rollout_and_unchanged_gae_with_locked_restart(self):
        logs = []
        for name, options in [('base', []), ('focused', ['--decision-critic'])]:
            args = self.args(name, '--resumable', *options)
            records = []
            with patch.object(native, 'print', create=True, side_effect=lambda s, **kw: records.append(s)):
                self.simulate(args)
            logs.append(next(json.loads(s) for s in records if '"iteration"' in s))
        base, focused = logs
        self.assertEqual(base['rollout_sha256'], focused['rollout_sha256'])
        self.assertEqual(base['behavior_sha256'], focused['baseline_behavior_sha256'])
        self.assertNotEqual(base['behavior_sha256'], focused['behavior_sha256'])
        checkpoint = args.output / '0000.pt'
        resume = ['--resume', checkpoint, '--resume-sha256', fixture.digest(checkpoint)]
        with self.assertRaises(ValueError):
            self.simulate(self.args('wrong', *resume))
        restored = self.args('restart', *resume, '--decision-critic')
        self.simulate(restored)
        final, replay = [torch.load(f / '0002.pt', weights_only=True) for f in (args.output, restored.output)]
        self.assert_identical(replay, final)
