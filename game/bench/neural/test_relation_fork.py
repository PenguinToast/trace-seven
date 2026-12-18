"""Real CPU gradients, AdamW and trainer checkpoints on a small linked board."""
from collections import Counter
from contextlib import redirect_stderr
from copy import deepcopy
import hashlib
from io import StringIO
import json
import os
from pathlib import Path
import random
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import Policy, load, save
from relation_fork import check_resume, relation_child, relation_config, validate_relation_fork
from test_depth_fork import SPEC, backward, batch
import train


class RelationForkTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.addClassCleanup(torch.set_num_threads, torch.get_num_threads())
        torch.set_num_threads(1)
        cls.enterClassContext(torch.random.fork_rng(devices=[]))
        cls.root = Path(cls.enterClassContext(TemporaryDirectory()))
        cls.parent, cls.past = cls.root / 'parent.pt', cls.root / 'past.pt'
        cls.spec = dict(SPEC, cardIds=['cleaver', 'palisade'])
        torch.random.default_generator.manual_seed(33)
        cls.net = Policy(cls.spec, width=192, depth=3, mechanics=True)
        cls.inputs = batch()
        board = cls.inputs[1]
        board[:, :2, 1] = torch.tensor([13, 15])  # installed breaker and protecting ice
        board[:, 1, 21] = 3
        opt = torch.optim.AdamW(cls.net.parameters(), amsgrad=True)
        for path, games in ((cls.past, 32), (cls.parent, 48)):
            backward(cls.net, cls.inputs)
            opt.step()
            save(path, cls.net, opt, games * 10, games=games, teacher_free=True, belief_mode='shared')
        cls.plan = dict(at=48, seed=103, parent=hashlib.sha256(cls.parent.read_bytes()).hexdigest(), mode='server')
        cls.state = torch.load(cls.parent, weights_only=True, map_location='cpu')

    def options(self, plan, source=None, start=48, extra=()):
        path = self.root / f"{plan['mode'] if plan else 'base'}-{start}.pt"
        argv = ['ppo', '--device', 'cpu', '--output', str(path), '--seed', '103',
                '--checkpoint', str(source or self.parent), '--past', str(self.past),
                '--start', str(start), '--games', '16', '--matched', '--opponent', 'league',
                '--pool', 'varied', '--teacher-free', '--selective', '--beliefs', '--deterministic',
                '--gae', '.8', '--value-lambda', '.95']
        if plan is not None:
            argv += ['--relation-fork', json.dumps(plan)]
        return train.arguments([*argv, *extra])

    def test_zero_output_preserves_all_predictions_gradients_and_old_moments(self):
        baseline = backward(self.net, self.inputs)
        before = torch.get_rng_state()
        heads = []
        for mode in ('server', 'breaker'):
            plan = dict(self.plan, mode=mode)
            net, state = relation_child(self.state, plan)
            self.assertTrue(torch.equal(before, torch.get_rng_state()))
            self.assertEqual(net.config, dict(self.net.config, relation_attention=mode))
            self.assertEqual(state['metadata'], dict(self.state['metadata'], relation_fork=plan))
            self.assertIsNot(state['metadata']['relation_fork'], plan)
            self.assertEqual(state['step'], self.state['step'])
            self.assertEqual(state['catalog_hash'], self.state['catalog_hash'])
            heads.append(net.relation.qkv.weight.detach().clone())
            opt = torch.optim.AdamW(net.parameters())
            opt.load_state_dict(state['optimizer'])
            torch.testing.assert_close(backward(net, self.inputs), baseline, atol=0, rtol=0)
            for i, (name, original) in enumerate(self.net.named_parameters()):
                value = net.get_parameter(name)
                self.assertNotEqual(value.data_ptr(), self.state['model'][name].data_ptr())
                # Adding a zero residual changes backward accumulation order.
                # The predictions and the optimizer history remain bit exact.
                torch.testing.assert_close(value.grad, original.grad, atol=1e-8, rtol=1e-6)
                slots = self.state['optimizer']['state'][i]
                torch.testing.assert_close(opt.state[value], slots, atol=0, rtol=0)
                for key, t in slots.items():
                    self.assertNotEqual(opt.state[value][key].data_ptr(), t.data_ptr())
            for p in net.relation.parameters():
                self.assertNotIn(p, opt.state)
            self.assertGreater(net.relation.out.weight.grad.norm(), 0)
            self.assertEqual(net.relation.qkv.weight.grad.count_nonzero(), 0)
            opt.step()
            self.assertEqual(opt.state[net.relation.out.weight]['step'], 1)
            self.assertEqual(opt.state[net.queries]['step'], 3)
            backward(net, self.inputs)
            self.assertGreater(net.relation.qkv.weight.grad.norm(), 0)
        torch.testing.assert_close(*heads, atol=0, rtol=0)
        changed, _ = relation_child(self.state, dict(self.plan, seed=104))
        self.assertFalse(torch.equal(heads[0], changed.relation.qkv.weight))
        torch.testing.assert_close(self.net.state_dict(), self.state['model'], atol=0, rtol=0)

    def test_driver_matches_control_rng_and_continues_trained_attention_once(self):
        self.enterContext(patch.dict(os.environ))
        self.enterContext(patch.object(train, 'schema', return_value=self.spec))
        log = self.enterContext(patch.object(train, 'report'))
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled())
        self.addCleanup(torch.set_float32_matmul_precision, torch.get_float32_matmul_precision())
        draws = []

        def update(networks, opt, step, args, rng, metadata, *_):
            net = networks['net']
            log.assert_called_with(**metadata)
            draws.append((torch.get_rng_state(), train.rollout_jobs(args, 0, rng)))
            self.assertEqual(step, args.start * 10)
            if args.start > 48:
                self.assertGreater(net.relation.out.weight.norm(), 0)
                self.assertEqual(opt.state[net.relation.qkv.weight]['step'], 1)
                self.assertEqual(opt.state[net.queries]['step'], 3)
            backward(net, self.inputs)
            opt.step()
            save(args.output, net, opt, step + 160, **dict(metadata, games=args.start + 16))

        with patch.object(train, 'improve', update):
            train.main(self.options(None))
            for mode in ('server', 'breaker'):
                plan = dict(self.plan, mode=mode)
                first = self.options(plan)
                train.main(first)
                second = self.options(plan, first.output, 64)
                train.main(second)
                net, state = load(second.output, self.spec, 'cpu')
                self.assertEqual(net.config['relation_attention'], mode)
                self.assertEqual(state['metadata']['relation_fork'], plan)
                self.assertEqual(state['metadata']['games'], 80)
                for altered in (None, dict(plan, mode='server' if mode == 'breaker' else 'breaker'),
                                dict(plan, parent='b'*64)):
                    with self.assertRaises(ValueError):
                        train.main(self.options(altered, first.output, 64))
                with self.assertRaisesRegex(ValueError, 'matching relation fork'):
                    train.make_optimizer(net, state, self.options(None))
                state['optimizer']['state'].pop(len(list(net.parameters()))-1)
                with self.assertRaisesRegex(ValueError, 'AdamW'):
                    check_resume(net, state, plan, 80)
        self.assertEqual(len(draws), 5)
        for i, (rng, jobs) in enumerate(draws):
            torch.testing.assert_close(rng, draws[0][0], atol=0, rtol=0)
            if i in (1, 3):
                self.assertEqual(jobs, draws[0][1])

    def test_turn_memory_rollout_is_neutral_then_two_pass_ppo_resumes_exactly(self):
        from arena import _decide
        from resident import Resident
        from test_belief_loss import seat

        @torch.no_grad()
        def rollout(net):
            net.eval()
            memory, pending = {}, {}
            fixtures = [seat(i).rows for i in range(2)]
            streams = {(0, side): random.Random(i) for i, side in enumerate(('corp', 'runner'))}
            for t in range(19):  # One full PPO block and a short tail per seat
                requests = []
                for i, (_, side) in enumerate(streams):
                    row = fixtures[i][t % 5].copy()
                    row[52+32] = 2  # map the second design into the two-card schema
                    row[2], row[6], row[9] = -1, t // 5, t
                    requests.append(dict(i=0, pilot='net', side=side, row=row.tobytes()))
                _decide(requests, dict(net=net), memory, pending, streams, True, Counter(), False, 1.)
            net.train()
            return list(pending.values())

        plan = dict(self.plan, mode='turn_memory')
        args = self.options(plan)
        recent, _ = relation_child(self.state, dict(plan, mode='recent'))
        net, state = train.expanded_learner(args, self.spec, 'cpu')
        torch.testing.assert_close(net.state_dict(), recent.state_dict(), rtol=0, atol=0)
        sequences = []
        for i, (base, arm) in enumerate(zip(rollout(recent), rollout(net), strict=True)):
            self.assertEqual([(r[2], p, v) for r, p, v, _ in base], [(r[2], p, v) for r, p, v, _ in arm])
            self.assertEqual(arm[16][3].shape, (448,))
            self.assertFalse((arm[16][3][192:] == base[16][3][192:]).all())
            seq = train.Sequence([r[0] for r in arm], 1 - 2*i, [r[1:] for r in arm])
            train.credit(seq, args.gae, args.value_lambda)
            sequences.append(seq)
        opt = train.make_optimizer(net, state, args)
        cache = Resident(sequences, self.spec, args.length, net.device)
        step = state['step']
        rng = random.Random(args.seed)
        for _ in range(2):
            metrics = train.epoch(net, opt, sequences, args, rng, rl=True, resident=cache)
            self.assertEqual(metrics['choices'], 30)
            step += metrics['choices']
        self.assertGreater(net.relation.out.weight.norm(), 0)
        self.assertGreater(opt.state[net.relation.query.weight]['exp_avg'].norm(), 0)
        save(args.output, net, opt, step, **dict(state['metadata'], games=49))
        again = self.options(plan, args.output, 49)
        restored, checkpoint = train.expanded_learner(again, self.spec, 'cpu')
        resumed = train.make_optimizer(restored, checkpoint, again)
        self.assertEqual((restored.relation.kind, checkpoint['step']), ('turn_memory', step))
        torch.testing.assert_close(restored.state_dict(), net.state_dict(), rtol=0, atol=0)
        torch.testing.assert_close(resumed.state_dict(), opt.state_dict(), rtol=0, atol=0)
        for altered in (dict(plan, mode='recent'), dict(plan, parent='e'*64)):
            with self.assertRaises(ValueError):
                train.expanded_learner(self.options(altered, args.output, 49), self.spec, 'cpu')

    def test_turn_memory_rejects_incompatible_identity_or_ancestry(self):
        plan = dict(self.plan, mode='turn_memory')
        net, state = relation_child(self.state, plan)
        path = self.root / 'invalid-turn.pt'
        for bad in (dict(teacher_free=False), dict(games=47), dict(relation_fork=dict(plan, mode='recent'))):
            torch.save(dict(state, metadata=dict(state['metadata'], **bad)), path)
            with self.assertRaises(ValueError):
                load(path, self.spec, 'cpu')
        with self.assertRaisesRegex(ValueError, 'full v2'):
            Policy(dict(self.spec, profile='manual-compact-6'), **net.config)
        # The parameters alone cannot distinguish the two selection routines.
        net.config['relation_attention'] = 'recent'
        with self.assertRaisesRegex(ValueError, 'implementation'):
            save(path, net, None, 0, relation_fork=dict(plan, mode='recent'))

    def test_reject_mixed_modes_bad_parent_or_changed_schedule(self):
        self.assertIs(validate_relation_fork(self.plan), self.plan)
        for bad in (dict(seed=True), dict(seed=-1), dict(seed=2**63), dict(at=0), dict(at=1.),
                    dict(parent='A'*64), dict(parent='b'*63), dict(mode='both'), dict(tokens=8)):
            with self.subTest(plan=bad), self.assertRaises(ValueError):
                validate_relation_fork(dict(self.plan, **bad))
        for bad in (dict(width=256), dict(depth=5), dict(mechanics=1), dict(action_attention=True),
                    dict(relation_attention='server')):
            with self.assertRaises(ValueError):
                relation_config(dict(self.net.config, **bad), self.plan)
        for bad in (dict(inference_only=True), dict(teacher_free=False), dict(used_past_style=True),
                    dict(games=47), dict(critic_share=.1), dict(memory_credit='connected'), dict(unknown_arm=True),
                    dict(depth_fork={}), dict(latent_fork={}), dict(relation_fork=self.plan)):
            with self.subTest(meta=bad), self.assertRaises(ValueError):
                relation_child(dict(self.state, metadata=dict(self.state['metadata'], **bad)), self.plan)
        optimizer = deepcopy(self.state['optimizer'])
        optimizer['param_groups'][0]['params'].reverse()
        for bad in (dict(optimizer=optimizer), dict(catalog_hash='wrong'),
                    dict(schema=dict(self.spec, profile='manual-compact-6'))):
            with self.assertRaises(ValueError):
                relation_child(dict(self.state, **bad), self.plan)
        for flag in ('--depth-fork', '--latent-fork', '--memory-credit'):
            with self.assertRaises(SystemExit), redirect_stderr(StringIO()):
                self.options(self.plan, extra=[flag, 'connected' if flag == '--memory-credit' else '{}'])
        for change in (dict(seed=104), dict(epochs=1), dict(start=47), dict(length=32),
                       dict(teacher_free=False), dict(matched=False), dict(reset_optimizer=True),
                       dict(manual=True), dict(route_features=True), dict(separate_value_context=True),
                       dict(critic_share=.25), dict(ready_ms=2), dict(pump_gae=True), dict(latent_tokens=8)):
            args = self.options(self.plan)
            vars(args).update(change)
            with self.subTest(change=change), self.assertRaises(ValueError):
                train.expanded_learner(args, self.spec, 'cpu')
        with self.assertRaisesRegex(ValueError, 'digest'):
            train.expanded_learner(self.options(dict(self.plan, parent='b'*64)), self.spec, 'cpu')


if __name__ == '__main__':
    unittest.main()
