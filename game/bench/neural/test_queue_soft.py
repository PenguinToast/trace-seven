"""The critic fork must survive both lane order and sparse checkpoint recovery."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_queue
import queue_soft as q
import soft_results
from test_ordered_learner import marker


class CriticPairTest(unittest.TestCase):
    def test_full_and_short_native_commands_agree_with_independent_reader(self):
        spec = soft_results.protocol()
        for name, seeds in q.SEEDS.items():
            root = Path('.neural')/name
            cfg = soft_results.recipe(spec, name)
            job = q.job(['base/bench/neural/native_trial.py', root.as_posix(), '--window-curve', '40',
                         '--scratch', 'parent.pt', '--past', 'past.pt', '--exe', q.EXE])
            self.assertEqual(cloud_queue.harness_for(job), 'queue_soft.py')
            self.assertEqual(len(job['args']), 10)
            for i, seed in enumerate(seeds):
                soft = i == (1 if name == 'soft-a' else 0)
                flags = ['--critic-loss', 'soft'] if soft else []
                with patch.object(q.curve.driver, 'ROUNDS', 40), patch.object(q.driver, '_command', q.command):
                    full = q.command(root, i, seed, q.EXE, False)
                    pilot = q.driver._smoke_command(root, i, seed, q.EXE, True)
                    for args, smoke in ((full, False), (pilot, True)):
                        ordinary = q._original(root, i, seed, q.EXE, smoke)
                        if smoke:
                            ordinary[ordinary.index('--iterations')+1] = '4'
                        self.assertEqual(args, ordinary+flags)
                q.assignment(cfg.arms[f'lane{i}'], soft)
                with self.assertRaises(ValueError):
                    q.assignment(cfg.arms[f'lane{i}'], not soft)

    def test_reject_a_dropped_pass_swapped_arm_or_boolean_receipt(self):
        log = marker()
        for row in log[-3:-1]:
            row['ppo'].update(soft_forward=2, soft_backward=2)
        self.assertEqual(q.verify_passes(log, True), 4)
        with self.assertRaises(ValueError):
            q.verify_passes(log, False)
        for count in (1, True, None):
            log[-2]['ppo']['soft_backward'] = count
            with self.assertRaises(ValueError):
                q.verify_passes(log, True)

    def test_count_only_log_losses_that_receive_gradients(self):
        f = torch.nn.functional
        learning = SimpleNamespace(F=f)
        def epoch(*args):
            x = torch.zeros(3, requires_grad=True)
            bce = learning.F.binary_cross_entropy_with_logits(x, torch.ones_like(x), reduction='none')
            if connected:
                bce.sum().backward()
            return {'value_mse': 1.}
        learning.epoch = epoch
        run = q.measured(learning, True)
        args = SimpleNamespace(critic_loss='soft')
        connected = False
        with self.assertRaises(ValueError):
            run(None, None, None, args, None)
        self.assertIs(learning.F, f)
        connected = True
        self.assertEqual(run(None, None, None, args, None),
                         dict(value_mse=1., soft_forward=1, soft_backward=1))
        self.assertIs(learning.F, f)


if __name__ == '__main__':
    unittest.main()
