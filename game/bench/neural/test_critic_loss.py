"""Signed critic training on both seats, including forced prompts, padding and resume."""
from contextlib import redirect_stderr
import io
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
import queue_duplex
import test_native_resume as fixture
from learning import _host_batch, update
from resident import Resident
from test_belief_loss import SPEC, learner, seat


class ValueLogitTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_preserve_all_outputs_and_scale_only_the_trunk(self):
        net, _ = learner()
        blocks = [(seat(i, False), 0) for i in (0, 1)]
        x, h, _, a, *_ = _host_batch(net, blocks, 3, True, False)
        base = net(*x, h, selected=a, return_chosen=True)
        grads = []
        for share in (1., .25):
            out = net(*x, h, selected=a, return_chosen=True, critic_share=share, return_value_logit=True)
            torch.testing.assert_close(out[:-1], base, rtol=0, atol=0)
            torch.testing.assert_close(out[-1].tanh(), base[1])
            grads.append(torch.autograd.grad(out[-1].sum(), [net.context[0].weight, net.value[2].weight]))
        self.assertTrue(grads[0][0].abs().sum() > 0)
        torch.testing.assert_close(grads[1][0], .25 * grads[0][0])
        torch.testing.assert_close(grads[1][1], grads[0][1])
        net.eval()
        with self.assertRaisesRegex(ValueError, 'training only'):
            net(*x, h, return_value_logit=True)

    def test_saturated_gradients_include_forced_steps_but_exclude_padding(self):
        net, opt = learner()
        seqs = [seat(i, False) for i in (0, 1)]
        blocks = [(s, 3) for s in seqs]  # forced, voluntary, padding per seat
        resident = Resident(seqs, SPEC, 3, 'cpu', beliefs=False)
        y, valid = resident.gather(blocks, 3, False)[2][:, :2].unbind(1)
        torch.testing.assert_close(valid, torch.tensor([1., 1., 0., 1., 1., 0.]))
        with torch.no_grad():
            net.value[2].weight.zero_()
            net.value[2].bias.copy_(torch.tensor([-20., 20.]))
        kwargs = dict(beliefs=False, backward_only=True, resident=resident)
        plain = update(net, opt, blocks, 3, True, False, **kwargs)
        self.assertFalse(net.value[2].bias.grad.any())
        captured = []

        def keep(module, inputs, out):
            out[-1].retain_grad()
            captured.append(out[-1])

        with net.register_forward_hook(keep):
            soft = update(net, opt, blocks, 3, True, False, critic_loss='soft', **kwargs)
        z, = captured
        self.assertEqual(z.dtype, torch.float32)
        self.assertTrue((z[:3] == -20).all() and (z[3:] == 20).all())
        expected = .25 * 2 * .81 * (z.detach().tanh() - y) * valid / valid.sum()
        torch.testing.assert_close(z.grad, expected)
        torch.testing.assert_close(net.value[2].bias.grad, expected.reshape(2, 3).sum(1))
        torch.testing.assert_close(soft, plain, rtol=0, atol=0)
        torch.testing.assert_close(soft[4], ((z.detach().tanh() - y).square() * valid).sum())

    def test_fractional_targets_and_weighted_batch_guard(self):
        net, opt = learner()
        blocks = [(seat(i, False), 0) for i in (0, 1)]
        y = _host_batch(net, blocks, 3, True, False)[2][:, 0]
        self.assertTrue((y.abs() < 1).all())
        with torch.no_grad():
            net.value[2].weight.zero_()
            net.value[2].bias.copy_(torch.tensor([.63, -.24]))
        update(net, opt, blocks, 3, True, False, beliefs=False, backward_only=True, critic_loss='soft')
        value = net.value[2].bias.detach().tanh()
        expected = .25 * 2 * .81 * (value[:, None] - y.reshape(2, 3)).sum(1) / len(y)
        torch.testing.assert_close(net.value[2].bias.grad, expected)
        for seq, _ in blocks:
            seq.value_weights = seq.returns.copy()
            seq.value_weights.fill(1.)
        with self.assertRaisesRegex(ValueError, 'weighting'):
            update(net, opt, blocks, 3, True, False, beliefs=False, critic_loss='soft')

    def test_only_two_pass_unweighted_native_ppo(self):
        args = queue_duplex.command(Path('test'), 1, 703, 'sim', False)
        self.assertNotIn('critic_loss', vars(native.arguments(args)))
        soft = [*args, '--critic-loss', 'soft']
        self.assertEqual(native.arguments(soft).critic_loss, 'soft')
        for options in (['--critic-loss', 'other'], ['--epochs', '1'], ['--audit-workers', '0'],
                        ['--runner-critic', '.98', '.66'], ['--decision-critic'], ['--freeze-board'],
                        ['--structured-runs'], ['--block-sample', 'uniform'], ['--robust-actor']):
            with self.subTest(options=options), redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                native.arguments(soft + options)


class CriticResumeTest(unittest.TestCase):
    setUp = fixture.NativeResumeTest.setUp
    args = fixture.NativeResumeTest.args
    play = fixture.NativeResumeTest.play
    simulate = fixture.NativeResumeTest.simulate
    assert_identical = fixture.NativeResumeTest.assert_identical

    def test_reject_non_scratch_before_actor_or_optimizer(self):
        parent = self.folder/'imitation.pt'
        model, opt = learner()
        native.save(parent, model, opt, 1, teacher_free=False)
        args = self.args('invalid', '--current-links', '--stream-audit', '--catalogue-padding',
                         '--ppo-no-prefill', '--critic-loss', 'soft', '--transfer', '--checkpoint', parent)
        with self.assertRaisesRegex(ValueError, 'teacher-free'):
            self.simulate(args)
        self.assertFalse(args.output.exists())
        self.assertFalse(self.seen)

    def test_two_pass_adamw_resume_locks_loss_and_retains_initial_credit(self):
        self.spec = dict(SPEC, profile='manual-compact-9-pass')
        common = ['--current-links', '--stream-audit', '--overlap-credit', '--catalogue-padding',
                  '--ppo-no-prefill']
        soft = ['--critic-loss', 'soft']
        stream = self.enterContext(patch('native_audit.StreamAudit'))
        stream.return_value.__enter__.return_value.finish.return_value = [
            dict(deal=i, winner='corp', steps=10, passes=0, digest='a'*64) for i in range(2)]
        plain = self.args('plain', *common, '--resumable')
        full = self.args('full', *common, *soft, '--resumable')
        self.simulate(plain)
        self.simulate(full)

        def read(args, index):
            return torch.load(args.output/f'{index:04d}.pt', weights_only=True, map_location='cpu')

        left, right = read(plain, 0), read(full, 0)
        self.assertEqual(left['metadata']['resume']['audit'], right['metadata']['resume']['audit'])
        self.assertNotIn('critic_loss', left['metadata'])
        self.assertNotIn('critic_loss', json.loads((plain.output/'args.json').read_bytes()))
        self.assertEqual(right['metadata']['critic_loss'], 'soft')
        self.assertEqual(json.loads((full.output/'args.json').read_bytes())['critic_loss'], 'soft')
        self.assertEqual(left['config'], right['config'])
        self.assertEqual(left['model'].keys(), right['model'].keys())
        self.assertFalse(torch.equal(left['model']['value.2.weight'], right['model']['value.2.weight']))
        checkpoint = full.output/'0000.pt'
        restart = ['--resume', checkpoint, '--resume-sha256', fixture.digest(checkpoint)]
        with self.assertRaisesRegex(ValueError, 'recipe'):
            self.simulate(self.args('changed', *common, *restart))
        restored = self.args('restored', *common, *soft, *restart)
        self.simulate(restored)
        self.assert_identical(read(full, 2), read(restored, 2))


if __name__ == '__main__':
    unittest.main()
