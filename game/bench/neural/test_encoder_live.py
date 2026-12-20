"""Exercise the transition between actor graphs and verified two-pass PPO."""
from copy import deepcopy
import os
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import encoder_live
from encoder_matched import verify_passes
from encoder_overlap import same
from inference import RolloutGraphs
from learning import epoch
from native import arguments, check_queued_state, native_optimizer
from resident import Resident
from test_encoder_pack import fixture
from test_inference import inputs
from model import Policy


def recipe(*extra):
    return arguments(['games', 'target', '--current-links', '--forced-passes', '--audit-workers', '1',
                      '--epochs', '2', '--resident', '--catalogue-padding', '--queued-ppo', '--length', '16',
                      '--batch', '1024', '--lr', '3e-6', '--shared-encoder', *extra])


class LiveEncoderTest(unittest.TestCase):
    def test_overlapping_lanes_must_preserve_optimizer_and_rng_tensors(self):
        saved = dict(model={'policy': torch.ones(3)}, optimizer=[dict(exp_avg=torch.zeros(3))],
                     metadata=dict(resume=dict(rng=dict(cuda=torch.zeros(2, dtype=torch.uint8)))))
        same(saved, deepcopy(saved))
        for component in ('optimizer', 'rng'):
            changed = deepcopy(saved)
            if component == 'optimizer':
                changed['optimizer'][0]['exp_avg'][2] = 1e-12
            else:
                changed['metadata']['resume']['rng']['cuda'][0] = 1
            with self.assertRaisesRegex(ValueError, 'tensor changed'):
                same(saved, changed)

    def test_reject_unsupported_objective_or_teacher_before_staging(self):
        net, _, _ = fixture()
        args = recipe()
        with self.assertRaisesRegex(ValueError, 'Scratch'):
            encoder_live.check(args, net, False)
        for attr, value in [('mechanics_weight', 0.), ('reference', True), ('audit_workers', 0),
                            ('length', 32), ('epochs', 1), ('critic_loss', 'soft'), ('block_sample', 'uniform')]:
            with self.subTest(attr=attr), patch.object(args, attr, value, create=True), self.assertRaises(ValueError):
                encoder_live.check(args, net, True)

    @unittest.skipUnless(os.getenv('TRACE7_ENCODER_LIBRARY'), 'Set TRACE7_ENCODER_LIBRARY to run the live planner')
    def test_self_clone_changes_only_actor_credit_on_the_audited_encoder_path(self):
        net, seqs, _ = fixture()
        net.configure_indexing('padding')
        host = Resident(seqs, net.spec, 16, 'cpu', beliefs=False)
        targets = host.targets.clone()
        gradients = {}
        # Compare raw gradients before global clipping can rescale the critic.
        # The fixture has one minibatch, with varied positive Corp advantages
        # and a losing Runner whose voluntary choices all have negative credit.
        for mode in ('dense', 'ordinary', 'positive', 'uniform'):
            args = recipe('--self-clone', mode) if mode in ('positive', 'uniform') else recipe()
            cache, plan = host, None
            if mode != 'dense':
                library = encoder_live.check(args, net, True)
                cache, plan = encoder_live.stage(host, 'cpu', args, library)
            opt = native_optimizer(net, args.lr)
            actor, critic = [], []
            with (patch.object(opt, 'step') as step,
                  net.policy[-1].weight.register_hook(lambda g: actor.append(g.clone())),
                  net.value[-2].weight.register_hook(lambda g: critic.append(g.clone()))):
                epoch(net, opt, seqs, args, np.random.default_rng(633), rl=True, resident=cache, encoder=plan)
            step.assert_called_once()
            self.assertTrue(torch.equal(cache.targets, targets))
            gradients[mode] = actor[0], critic[0]
        ordinary, value = gradients['ordinary']
        torch.testing.assert_close(ordinary, gradients['dense'][0], atol=3e-6, rtol=5e-4)
        for mode in ('positive', 'uniform'):
            policy, unchanged = gradients[mode]
            self.assertTrue(torch.equal(value, unchanged))
            self.assertTrue(torch.equal(ordinary[1], policy[1]))
            self.assertFalse(torch.allclose(ordinary[0], policy[0]))
        self.assertFalse(torch.allclose(gradients['positive'][0], gradients['uniform'][0]))

    @unittest.skipUnless(os.getenv('TRACE7_ENCODER_LIBRARY'), 'Set TRACE7_ENCODER_LIBRARY to run the live planner')
    def test_eager_training_preserves_two_pass_schedule_and_releases_grads(self):
        net, seqs, _ = fixture()
        args = recipe()
        library = encoder_live.check(args, net, True)
        host = Resident(seqs, net.spec, 16, 'cpu', beliefs=False)
        cache, plan = encoder_live.stage(host, 'cpu', args, library)
        self.assertIs(host.index, cache.index)
        self.assertIs(host.board, cache.board)
        dense = deepcopy(net)
        results = []
        for model, data, encoder in [(dense, host, None), (net, cache, plan)]:
            opt = native_optimizer(model, args.lr)
            rng = np.random.default_rng(633)
            model.configure_indexing('padding')
            passes = [epoch(model, opt, seqs, args, rng, rl=True, resident=data, encoder=encoder) for _ in range(2)]
            check_queued_state(model, opt)
            results.append((rng.bit_generator.state, [p['padding'] for p in passes]))
        self.assertEqual(*results)
        self.assertTrue(any(p.grad is not None for p in net.parameters()))
        with self.assertRaisesRegex(ValueError, 'Incomplete'):
            encoder_live.finish(plan, opt, passes[0]['steps'], passes[0]['choices'], passes[:1])
        report = encoder_live.finish(plan, opt, sum(len(s.rows) for s in seqs),
                                     sum(r[1] > 1 for s in seqs for r in s.rows), passes)
        self.assertEqual(report['dynamic'], 2)
        self.assertEqual(report['captures'], 0)
        self.assertTrue(all(p.grad is None for p in net.parameters()))
        for a, b in zip(dense.parameters(), net.parameters(), strict=True):
            torch.testing.assert_close(a, b, atol=1e-5, rtol=1e-5)

    @unittest.skipUnless(torch.cuda.is_available(), 'Needs CUDA')
    def test_rollout_graph_can_coexist_with_training_capture(self):
        net = Policy(dict(version=2, dimensions=dict(board=32, actions=36),
                          cardIds=['sure_gamble', 'palisade']), width=32, depth=2).cuda().eval()
        actor = RolloutGraphs(net, False, compact=True)
        data = inputs('cuda', 1, 3, 2)
        with torch.inference_mode():
            expected = actor(*data)[0].clone()
        self.assertEqual(len(actor.entries), 1)
        graph = torch.cuda.CUDAGraph()
        x = torch.ones(4, requires_grad=True, device='cuda')
        stream = torch.cuda.Stream()
        stream.wait_stream(torch.cuda.current_stream())
        with torch.cuda.stream(stream):
            for _ in range(3):
                x.square().sum().backward()
            x.grad = None
            with torch.cuda.graph(graph, stream=stream):
                x.square().sum().backward()
        torch.cuda.current_stream().wait_stream(stream)
        graph.replay()
        torch.testing.assert_close(x.grad, 2*x)
        with torch.inference_mode():
            torch.testing.assert_close(actor(*data)[0], expected)

    def test_incomplete_or_uncharged_batches_invalidate_throughput(self):
        p = dict(steps=899, choices=600, batches=2, padding=dict(
            actions=dict(allocated=6400), board=dict(allocated=12000)))
        timer = dict(epochs_s=[1., 1.], rollout_s=1., credit_s=.2, staging_s=.2, save_s=.1, total_s=3.5,
                     encoder=dict(eligible=2, dynamic=2, captures=1, capture_host_s=.1,
                                  readout=12800, projected=8200, dense=36800))
        verify_passes([p, p], timer, 899, 600, True)
        for key, wrong in [('dynamic', 1), ('captures', 0), ('capture_host_s', 3.), ('readout', 12799)]:
            with patch.dict(timer['encoder'], {key: wrong}), self.assertRaises(ValueError):
                verify_passes([p, p], timer, 899, 600, True)
        with self.assertRaisesRegex(ValueError, 'clock'):
            verify_passes([p, p], dict(timer, total_s=3.), 899, 600, True)


if __name__ == '__main__':
    unittest.main()
