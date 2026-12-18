"""Controlled depth growth from one complete full-v2 Scratch update."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from depth_fork import depth_child, depth_config, validate_depth_fork
from model import Policy


SPEC = dict(version=2, cardIds=['hedge_fund', 'sure_gamble'],
            dimensions=dict(state=48, board=32, actions=36))
PLAN = dict(at=245760, parent='8a'*32, seed=103, layout='two-read', depth=5)


def batch():
    """Three successive observations for each seat, with a prior move and padding."""
    state = torch.zeros(6, 48, dtype=torch.int)
    state[:, 0] = torch.tensor([0, 0, 0, 1, 1, 1])
    state[:, 5] = torch.tensor([2, 5, 6, 1, 4, 6])
    board = torch.zeros(6, 5, 32, dtype=torch.int)
    board[:, :, :2] = torch.tensor([[1, 1], [2, 2], [0, 14], [0, 16], [0, 22]])
    board[:, 3, 21] = 3
    board[:, 4, 3] = torch.arange(1, 7)
    actions = torch.zeros(6, 3, 36, dtype=torch.int)
    actions[:, :, 1] = torch.tensor([1, 2, 3])
    actions[:, 2, 3] = 3
    actions[::2, 2] = 0
    return state, board, actions, torch.randn(2, 192) * .1


def backward(net, inputs):
    net.zero_grad(set_to_none=True)
    logits, value, belief, history, mechanics = net(*inputs, selected=torch.zeros(6, dtype=torch.long))
    (-logits.log_softmax(1)[:, 0].mean() + value.square().mean() + belief.square().mean()
     + history.square().mean() + mechanics.square().mean()).backward()
    return tuple(x.detach() for x in (logits, value, belief, history, mechanics))


class DepthForkTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)
        with torch.random.fork_rng(devices=[]):
            torch.random.default_generator.manual_seed(52)
            cls.net = Policy(SPEC, width=192, depth=3, mechanics=True)
            cls.inputs = batch()
            opt = torch.optim.AdamW(cls.net.parameters(), amsgrad=True)
            backward(cls.net, cls.inputs)
            opt.step()
        cls.state = dict(schema=SPEC, catalog_hash=cls.net.catalog_hash, config=cls.net.config,
                         model=cls.net.state_dict(), optimizer=opt.state_dict(), step=1034,
                         metadata=dict(games=245760, teacher_free=True, belief_mode='shared'))

    def test_zero_outputs_match_ancestry_and_policy_with_distinct_board_attention(self):
        original = deepcopy(self.state)
        baseline = backward(self.net, self.inputs)
        rng = torch.get_rng_state()
        for layout, reads in [('two-read', [0, 2]), ('alternating', [0, 2, 4])]:
            plan = dict(PLAN, layout=layout)
            net, child = depth_child(self.state, plan)
            self.assertTrue(torch.equal(torch.get_rng_state(), rng))
            cfg = dict(self.net.config, depth=5)
            if layout == 'two-read':
                cfg['depth_layout'] = layout
            self.assertEqual(net.config, cfg)
            self.assertEqual(depth_config(self.net.config, plan), cfg)
            self.assertEqual(child['metadata'], dict(self.state['metadata'], depth_fork=plan))
            self.assertIsNot(child['metadata']['depth_fork'], plan)
            self.assertEqual(child['step'], self.state['step'])
            if layout == 'two-read':
                reference = net.state_dict()
            else:
                torch.testing.assert_close(net.state_dict(), reference, atol=0, rtol=0)
            observed = []
            for i, block in enumerate(net.blocks):
                block.register_forward_pre_hook(lambda _, args, slot=i: observed.append(slot)
                                                if len(args) > 1 and args[1] is not None else None)
            actual = backward(net, self.inputs)
            self.assertEqual(observed, reads)
            torch.testing.assert_close(actual, baseline, atol=0, rtol=0)
            for name, p in self.net.named_parameters():
                counterpart = net.get_parameter(name)
                self.assertNotEqual(p.data_ptr(), counterpart.data_ptr())
                torch.testing.assert_close(p.grad, counterpart.grad, atol=0, rtol=0)
        for key, value in self.state.items():
            if key in ('model', 'optimizer'):
                torch.testing.assert_close(value, original[key], atol=0, rtol=0)
            else:
                self.assertEqual(value, original[key])

    def test_adam_moments_follow_existing_layers_and_reload_after_new_layers_learn(self):
        net, child = depth_child(self.state, dict(PLAN, layout='alternating'))
        opt = torch.optim.AdamW(net.parameters())
        opt.load_state_dict(child['optimizer'])
        for i, (name, _) in enumerate(self.net.named_parameters()):
            expected = self.state['optimizer']['state'][i]
            torch.testing.assert_close(opt.state[net.get_parameter(name)], expected, atol=0, rtol=0)
        self.assertEqual(len(opt.state), len(list(self.net.parameters())))
        backward(net, self.inputs)
        for block in net.blocks[3:]:
            self.assertNotIn(block.out.weight, opt.state)
            self.assertEqual(block.kv.weight.grad.count_nonzero(), 0)
            for projection in (block.out, block.ff[-1]):
                self.assertGreater(projection.weight.grad.norm(), 0)
        opt.step()
        self.assertEqual(opt.state[net.history.weight_ih_l0]['step'], 2)
        self.assertEqual(opt.state[net.blocks[4].out.weight]['step'], 1)

        reloaded = Policy(SPEC, **child['config'])
        reloaded.load_state_dict(net.state_dict())
        resumed = torch.optim.AdamW(reloaded.parameters())
        resumed.load_state_dict(deepcopy(opt.state_dict()))
        for model, optimizer in ((net, opt), (reloaded, resumed)):
            backward(model, self.inputs)
            for block in model.blocks[3:]:
                self.assertGreater(block.kv.weight.grad.norm(), 0)
            optimizer.step()
        torch.testing.assert_close(net.state_dict(), reloaded.state_dict(), atol=0, rtol=0)
        torch.testing.assert_close(opt.state_dict(), resumed.state_dict(), atol=0, rtol=0)

    def test_reject_wrong_shape_seed_boundary_or_lineage_before_expansion(self):
        self.assertIs(validate_depth_fork(PLAN), PLAN)
        for change in [dict(depth=5.), dict(depth=4), dict(seed=True), dict(seed=-1), dict(seed=2**63),
                       dict(layout='other'), dict(parent='a'*63), dict(parent='A'*64), dict(at=0),
                       dict(at=True), dict(fraction=0.)]:
            with self.subTest(change=change), self.assertRaises(ValueError):
                validate_depth_fork(dict(PLAN, **change))
        for change in [dict(width=256), dict(depth=4), dict(mechanics=1), dict(latent_tokens=16)]:
            with self.subTest(change=change), self.assertRaises(ValueError):
                depth_config(dict(self.net.config, **change), PLAN)
        for change in [dict(teacher_free=False), dict(games=245759), dict(depth_fork=PLAN),
                       dict(latent_fork={}), dict(inference_only=True), dict(average={})]:
            state = dict(self.state, metadata=dict(self.state['metadata'], **change))
            with self.subTest(change=change), self.assertRaises(ValueError):
                depth_child(state, PLAN)
        for change in [dict(optimizer={}), dict(schema=dict(SPEC, profile='manual-compact-6-pass'))]:
            with self.assertRaises(ValueError):
                depth_child(dict(self.state, **change), PLAN)
