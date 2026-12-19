"""CPU checks for the transfer schedule and PPO-only allocation switch."""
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
import native_schedule as schedule
import test_native_resume as fixtures


class NativeScheduleTest(unittest.TestCase):
    def setUp(self):
        self.env = fixtures.NativeResumeTest()
        self.env.setUp()
        self.addCleanup(self.env.doCleanups)
        self.flags = ('--lr', '3e-6', '--catalogue-padding', '--ppo-no-prefill')
        self.fast = (*self.flags, '--conversion-rounds', '2')
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled(),
                        warn_only=torch.is_deterministic_algorithms_warn_only_enabled())
        torch.use_deterministic_algorithms(True)

    def test_schedule_rejects_confounds_and_leaves_original_recipe_untouched(self):
        plain = self.env.args('plain')
        self.assertNotIn('ppo_no_prefill', vars(plain))
        self.assertNotIn('conversion_rounds', vars(plain))
        self.assertIsNone(native._schedule(plain))
        for extra in (('--conversion-rounds', '0'), ('--conversion-rounds', '3'), ('--lr', '1e-5'),
                      ('--epochs', '1'), ('--pump-gae',), ('--action-attention-lr', '.01'),
                      ('--mechanics-weight', '0'), ('--paired-actor', 'control', '--current-links'),
                      ('--decision-critic',), ('--audit-workers', '0')):
            with self.subTest(extra=extra), redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                self.env.args('wrong', *self.fast, *extra)
        with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
            self.env.args('wrong', '--ppo-no-prefill')
        path = self.env.folder / 'mixed.pt'
        net = native.Policy(self.env.spec, width=16, depth=2, mechanics=True)
        native.save(path, net, native.native_optimizer(net, .001), 1, teacher_free=False)
        with self.assertRaisesRegex(ValueError, 'teacher-free'):
            self.env.simulate(self.env.args('mixed', *self.fast, '--checkpoint', path))

    def test_lazy_restore_matches_direct_adamw_and_restores_base_after_failure(self):
        # queue_native.worker loads optimizer groups from *inside* the first epoch.
        x, y = (torch.nn.Parameter(torch.ones(3)) for _ in range(2))
        opt, ref = (torch.optim.AdamW([p], lr=3e-6) for p in (x, y))
        settings = torch.utils.deterministic
        args = self.env.args('ramp', *self.fast)
        for i, lr in enumerate((1e-5, 1e-5, 3e-6)):
            cfg = schedule.settings(args, i)
            self.assertEqual(cfg, dict(effective_lr=lr, ppo_no_prefill=True))
            ref.param_groups[0]['lr'] = lr
            with schedule.epoch_scope(opt, **cfg):
                self.assertFalse(settings.fill_uninitialized_memory)
                opt.load_state_dict(opt.state_dict())
                for _ in range(2):
                    x.grad = y.grad = torch.tensor([1., -1., .25])
                    opt.step()
                    ref.step()
                    self.assertTrue(torch.equal(x, y))
            self.assertTrue(settings.fill_uninitialized_memory)
            self.assertEqual(opt.param_groups[0]['lr'], 3e-6)
        with self.assertRaisesRegex(RuntimeError, 'aborted'):
            with schedule.epoch_scope(opt, **schedule.settings(args, 0)):
                opt.step()
                raise RuntimeError('aborted')
        self.assertTrue(settings.fill_uninitialized_memory)
        opt.step()
        self.assertEqual(opt.param_groups[0]['lr'], 3e-6)
        torch.use_deterministic_algorithms(True, warn_only=True)
        with self.assertRaisesRegex(RuntimeError, 'strict deterministic'):
            with schedule.epoch_scope(opt, **schedule.settings(args, 0)):
                self.fail('Unsafe prefill context')

    def test_exact_restart_inside_conversion_and_on_switch_with_verified_metadata(self):
        worker = self.env
        arm = worker.args('fast', *self.fast, '--resumable')
        output = []
        with patch.object(native, 'print', lambda row, **kw: output.append(json.loads(row)), create=True):
            worker.simulate(arm)
        self.assertEqual([r['effective_lr'] for r in output if 'total_s' in r], [1e-5, 1e-5, 3e-6])
        for row in output:
            for field in ('effective_lr', 'ppo_no_prefill'):
                self.assertEqual(field in row, 'total_s' in row)
            if 'total_s' in row:
                self.assertIs(row['ppo_no_prefill'], True)

        def read(args, i):
            return torch.load(args.output / f'{i:04d}.pt', map_location='cpu', weights_only=True)

        def resume(i, target, *flags):
            path = arm.output / f'{i:04d}.pt'
            return worker.args(target, '--resume', path, '--resume-sha256', fixtures.digest(path), *flags)

        for i in (0, 1):
            state = read(arm, i)
            self.assertEqual(state['optimizer']['param_groups'][0]['lr'], 3e-6)
            for data in (state['metadata'], state['metadata']['resume']['config']):
                self.assertEqual(data['conversion_rounds'], 2)
                self.assertIs(data['ppo_no_prefill'], True)
            restored = resume(i, f'again-{i}', *self.fast)
            worker.simulate(restored)
            worker.assert_identical(read(arm, 2), read(restored, 2))
        for flags in (self.flags, (*self.flags, '--conversion-rounds', '1'),
                      ('--lr', '3e-6', '--catalogue-padding', '--conversion-rounds', '2')):
            with self.assertRaisesRegex(ValueError, 'recipe'):
                worker.simulate(resume(0, 'wrong', *flags))
        corrupt = read(arm, 0)
        corrupt['metadata']['ppo_no_prefill'] = 1
        torch.save(corrupt, arm.output / '0000.pt')
        with self.assertRaisesRegex(ValueError, 'metadata'):
            worker.simulate(resume(0, 'wrong', *self.fast))

    def test_control_toggle_changes_neither_updates_nor_sampling(self):
        worker = self.env
        plain = worker.args('plain', *self.flags[:-1])
        control = worker.args('control', *self.flags)
        states = []
        for args in (plain, control):
            worker.simulate(args)
            states.append(torch.load(args.output / '0002.pt', map_location='cpu', weights_only=True))
        self.assertEqual(worker.seen[:3], worker.seen[3:])
        for k in ('model', 'optimizer'):
            worker.assert_identical(states[0][k], states[1][k])
        self.assertNotIn('ppo_no_prefill', states[0]['metadata'])
        self.assertIs(states[1]['metadata']['ppo_no_prefill'], True)
        self.assertNotIn('conversion_rounds', states[1]['metadata'])


if __name__ == '__main__':
    unittest.main()
