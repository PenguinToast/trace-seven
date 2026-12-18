"""The full-v2 league expands one pinned learner and resumes without rearming."""
from contextlib import redirect_stderr
from io import StringIO
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import latent_fork
import scale
import train
from model import Policy, load, save
from test_latent_fork import SPEC


class LatentScaleTest(unittest.TestCase):
    def setUp(self):
        torch.set_num_threads(1)
        torch.manual_seed(13)
        self.root = Path(self.enterContext(TemporaryDirectory()))
        self.parent = self.root / 'parent.pt'
        self.past = self.root / 'past.pt'
        net = Policy(SPEC, width=16, depth=3, mechanics=True)
        opt = torch.optim.AdamW(net.parameters())
        sum(p.square().sum() for p in net.parameters()).backward()
        opt.step()
        save(self.parent, net, opt, 13, games=48, teacher_free=True)
        save(self.past, net, opt, 9, games=32, teacher_free=True)
        self.plan = dict(at=48, parent=scale.digest(self.parent), tokens=16, fraction=.01, seed=29)
        self.enterContext(patch.object(train, 'schema', return_value=SPEC))
        self.enterContext(patch.object(train, 'report'))
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled())
        self.addCleanup(torch.set_float32_matmul_precision, torch.get_float32_matmul_precision())

    def options(self, *, start=48, source=None, plan=None):
        return train.arguments(['ppo', '--output', str(self.root / f'{start+16}.pt'), '--device', 'cpu',
                                '--checkpoint', str(source or self.parent), '--past', str(self.past),
                                '--start', str(start), '--games', '16', '--matched', '--opponent', 'league',
                                '--pool', 'varied', '--teacher-free', '--selective', '--beliefs', '--deterministic',
                                '--gae', '.8', '--value-lambda', '.95', '--latent-fork', json.dumps(plan or self.plan)])

    def test_unchanged_assignments_before_and_after_expansion(self):
        argv = ['out', '--imitation', 'seed', '--rival', 'other', '--deals', 'matched']
        with self.assertRaises(SystemExit), redirect_stderr(StringIO()):
            scale.arguments(argv + ['--split-fraction', '.01'])
        opts = scale.arguments(argv + ['--fork-latents', '16'])
        self.assertEqual((opts.fork_latents, opts.split_fraction, opts.split_seed), (16, 0., 29))
        fixed = dict(lane='scratch', anchor=dict(games=48, models=dict(scratch=self.plan['parent'])),
                     config=dict(width=16, depth=3, mechanics=True), games=8, training='matched',
                     latent_fork=self.plan)
        control = list(scale.schedule(80, 16, lane='scratch', at=48))
        trial = list(scale.schedule(80, 16, lane='scratch', at=48, latent_fork=self.plan))
        self.assertEqual(trial, control[:3] + [dict(step, latent_fork=self.plan) for step in control[3:]])
        for first, second in zip(control, trial, strict=True):
            self.assertEqual(scale.assignments(fixed, first), scale.assignments(fixed, second))
            cfg = scale.checkpoint_config(fixed, second)
            self.assertEqual(cfg.get('latent_tokens', 8), 8 if first['start'] < 48 else 16)
        self.assertNotIn('latent_tokens', fixed['config'])
        for change in (dict(at=32), dict(lane=None), dict(scratch_gae=.9), dict(scratch_routes=True),
                       dict(terminal_mix=0.), dict(separate_value_context=True), dict(archive_lag=32)):
            with self.subTest(change=change), self.assertRaises(ValueError):
                list(scale.schedule(80, 16, latent_fork=self.plan, **dict(dict(lane='scratch', at=48), **change)))

    def test_depth_keeps_assignments_and_opponents_and_rejects_mixed_studies(self):
        argv = ['out', '--imitation', 'seed', '--rival', 'other', '--deals', 'matched', '--fork-depth', 'two-read']
        self.assertEqual(scale.arguments(argv).fork_depth, 'two-read')
        for opts in (['--fork-latents', '16'], ['--split-fraction', '.1']):
            with self.assertRaises(SystemExit), redirect_stderr(StringIO()):
                scale.arguments(argv + opts)
        plan = dict(at=48, parent=self.plan['parent'], depth=5, layout='two-read', seed=109)
        fixed = dict(lane='scratch', anchor=dict(games=48, models=dict(scratch=plan['parent'])),
                     config=dict(width=192, depth=3, mechanics=True), games=8, training='matched', depth_fork=plan)
        control = list(scale.schedule(80, 16, lane='scratch', at=48))
        trial = list(scale.schedule(80, 16, lane='scratch', at=48, depth_fork=plan))
        self.assertEqual(trial, control[:3] + [dict(step, depth_fork=plan) for step in control[3:]])
        for first, second in zip(control, trial, strict=True):
            self.assertEqual(scale.assignments(fixed, first), scale.assignments(fixed, second))
            cfg = scale.checkpoint_config(fixed, second)
            self.assertEqual(cfg['depth'], 3 if first['start'] < 48 else 5)
        for change in (dict(latent_fork=self.plan), dict(separate_value_context=True), dict(critic_share=.25)):
            with self.assertRaises(ValueError):
                list(scale.schedule(80, 16, lane='scratch', at=48, depth_fork=plan, **change))
        with self.assertRaises(ValueError):
            scale.checkpoint_config(fixed, control[-1])

    def test_real_optimizer_splits_once_then_restores_exact_child_and_moments(self):
        original, parent = load(self.parent, SPEC, 'cpu')
        before = torch.get_rng_state()
        train.expanded_learner(self.options(), SPEC, 'cpu')
        self.assertTrue(torch.equal(before, torch.get_rng_state()))
        saved = []

        def update(networks, opt, step, args, rng, metadata, *_):
            net = networks['net']
            q = net.queries
            self.assertEqual(networks['past'].queries.size(0), 8)
            self.assertEqual(metadata['latent_fork'], self.plan)
            self.assertTrue(metadata['teacher_free'])
            if not saved:
                self.assertTrue(torch.equal(q, original.queries.repeat_interleave(2, 0)))
                moment = parent['optimizer']['state'][0]['exp_avg']
                self.assertTrue(torch.equal(opt.state[q]['exp_avg'], moment.repeat_interleave(2, 0)/2))
            else:
                torch.testing.assert_close((net.state_dict(), opt.state_dict()), saved[0], rtol=0, atol=0)
            opt.zero_grad()
            q.sum().backward()
            opt.step()
            self.assertFalse(torch.equal(q[::2], q[1::2]))
            saved.append((net.state_dict(), opt.state_dict()))
            save(args.output, net, opt, step + 1, **dict(metadata, games=args.start+16))

        with patch.object(train, 'improve', update), patch.object(
                latent_fork, 'split_after_step', wraps=latent_fork.split_after_step) as split:
            train.main(self.options())
            train.main(self.options(start=64, source=self.root / '64.pt'))
            split.assert_called_once()
        self.assertEqual(scale.digest(self.parent), self.plan['parent'])
        final, state = load(self.root / '80.pt', SPEC, 'cpu')
        self.assertEqual(final.config, dict(original.config, latent_tokens=16))
        self.assertEqual((state['metadata']['games'], state['step']), (80, 15))

    def test_no_split_control_and_untrusted_or_late_parent_rejected(self):
        zero = dict(self.plan, tokens=32, fraction=0.)
        with patch.object(train, 'improve') as improve, patch.object(latent_fork, 'split_after_step') as split:
            train.main(self.options(plan=zero))
            self.assertEqual(improve.call_args.args[0]['net'].queries.size(0), 32)
            split.assert_not_called()
        for change in (dict(plan=dict(self.plan, parent='0'*64)), dict(start=64), dict(start=32)):
            with self.subTest(change=change), self.assertRaises(ValueError):
                train.expanded_learner(self.options(**change), SPEC, 'cpu')
        args = self.options()
        args.reset_optimizer = True
        with self.assertRaises(ValueError):
            train.expanded_learner(args, SPEC, 'cpu')
        untrusted = torch.load(self.past, map_location='cpu', weights_only=True)
        untrusted['metadata']['teacher_free'] = False
        torch.save(untrusted, self.past)
        with self.assertRaisesRegex(ValueError, 'Teacher-free training'):
            train.main(self.options())


if __name__ == '__main__':
    unittest.main()
