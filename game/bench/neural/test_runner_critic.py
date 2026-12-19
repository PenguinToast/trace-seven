"""E353 checks at the point of credit, before either PPO pass can affect play."""
from contextlib import redirect_stderr
import io
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
from learning import _host_batch, update
from resident import Resident
from test_belief_loss import SPEC, learner, seat


def replay(options=None):
    paths = []
    for s in (1, 0):  # Do not assume a fixed arrival order.
        seq = seat(s, False)
        seq.rows[-1][3] = seq.result
        paths.append([(r, *h) for r, h in zip(seq.rows, seq.behavior, strict=True)])
    seqs, _, digest, behavior, n, info = native._prepare_credit(
        [dict(i=0, winner='corp')], paths, 1, False, None, runner_critic=options)
    return seqs, digest.hexdigest(), behavior.hexdigest(), n, info


class CriticHorizonTests(unittest.TestCase):
    def test_change_only_runner_value_credit_and_weights(self):
        base, actions, raw, count, _ = replay()
        observed = set()
        for decay, weight in ((.95, 1.), (.98, 1.), (.98, .7)):
            seqs, trace, actual, n, info = replay([decay, weight])
            observed.add(actual)
            self.assertEqual((trace, n, info['baseline_behavior_sha256']), (actions, count, raw))
            report = info['runner_critic']
            self.assertEqual(report['changed'] > 0, decay != .95)
            for i, (seq, prior) in enumerate(zip(seqs, base, strict=True)):
                np.testing.assert_array_equal(seq.advantages, prior.advantages)
                np.testing.assert_array_equal(seq.value_weights, np.full(len(seq.rows), weight if i == 0 else 1.,
                                                                         dtype=np.float32))
                if i or decay == .95:
                    np.testing.assert_array_equal(seq.returns, prior.returns)
                target = seq.result
                for j in reversed(range(len(seq.rows))):
                    self.assertEqual(seq.returns[j], np.float32(target))
                    if seq.rows[j][1] > 1:
                        value = seq.behavior[j][1]
                        target = value + (decay if not i else .95)*(target-value)
        self.assertEqual(len(observed), 3)

    def test_runner_loss_scales_derivative_only_on_valid_rows(self):
        net, opt = learner()
        seqs, *_ = replay([.98, .7])
        blocks = [(seqs[0], 3), (seqs[1], 0)]
        staged = Resident(seqs, SPEC, 3, 'cpu', beliefs=False)
        host = _host_batch(net, blocks, 3, True, False)
        torch.testing.assert_close(host, staged.gather(blocks, 3, False), rtol=0, atol=0)
        y, valid, _, _, weight = host[2].unbind(1)
        torch.testing.assert_close(weight, torch.tensor([.7, .7, 0., 1., 1., 1.]))
        values = []

        def retain(module, args, out):
            out[1].retain_grad()
            values.append(out[1])

        with net.register_forward_hook(retain):
            stats = update(net, opt, blocks, 3, True, False, beliefs=False, backward_only=True, resident=staged)
        v, = values
        torch.testing.assert_close(v.grad, .5*(v.detach()-y)*weight/valid.sum())
        torch.testing.assert_close(stats[4], ((v.detach()-y).square()*valid).sum())

    def test_require_full_passes_audits_and_ordinary_actor(self):
        common = ['workload', 'run', '--forced-passes', '--current-links', '--stream-audit',
                  '--audit-workers', '2', '--epochs', '2', '--resident', '--catalogue-padding', '--ppo-no-prefill']
        args = native.arguments([*common, '--runner-critic', '.98', '.7'])
        self.assertEqual(args.runner_critic, [.98, .7])
        self.assertFalse(hasattr(native.arguments(common), 'runner_critic'))
        for options in (['.95', '.7'], ['.98', 'nan'], ['.98', '0'], ['.99', '1'],
                        ['.98', '1', '--epochs', '1'], ['.98', '1', '--audit-workers', '0'],
                        ['.98', '1', '--decision-critic'], ['.98', '1', '--block-sample', 'priority']):
            with self.subTest(options=options), redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                native.arguments([*common, '--runner-critic', *options])
