"""CPU tests for branching and continuing the matched recurrent-credit experiment."""
from contextlib import redirect_stderr
from io import StringIO
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import train
from model import Policy, load, save
from test_latent_fork import SPEC


class MemoryTrainTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.addClassCleanup(torch.set_num_threads, torch.get_num_threads())
        torch.set_num_threads(1)
        cls.enterClassContext(torch.random.fork_rng(devices=[]))
        cls.root = Path(cls.enterClassContext(TemporaryDirectory()))
        cls.parent = cls.root / 'parent.pt'
        cls.past = cls.root / 'past.pt'
        net = Policy(SPEC, width=192, depth=3, mechanics=True)
        opt = torch.optim.AdamW(net.parameters(), lr=1e-5)
        for target, games in ((cls.past, 32), (cls.parent, 48)):
            opt.zero_grad()
            sum(p.square().sum() for p in net.parameters()).backward()
            opt.step()
            save(target, net, opt, games * 10, games=games, teacher_free=True, belief_mode='shared')

    def setUp(self):
        self.enterContext(patch.dict(os.environ))
        self.enterContext(patch.object(train, 'schema', return_value=SPEC))
        self.log = self.enterContext(patch.object(train, 'report'))
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled())
        self.addCleanup(torch.set_float32_matmul_precision, torch.get_float32_matmul_precision())

    def options(self, mode='connected', start=48, source=None, extra=()):
        args = ['ppo', '--device', 'cpu', '--checkpoint', str(source or self.parent),
                '--output', str(self.root / f'{mode}-{start}.pt'), '--past', str(self.past),
                '--opponent', 'league', '--teacher-free', '--matched', '--deterministic',
                '--pool', 'varied', '--selective', '--beliefs', '--start', str(start),
                '--games', '16', '--gae', '.8', '--value-lambda', '.95']
        if mode:
            args += ['--memory-credit', mode, '--length', '32']
        return train.arguments([*args, *extra])

    def test_all_arms_load_identical_weights_moments_and_rng_and_keep_marker_on_resume(self):
        draws = []

        def update(networks, opt, step, args, rng, metadata, *_):
            net = networks['net']
            source = torch.load(args.checkpoint, map_location='cpu', weights_only=True)
            torch.testing.assert_close((net.state_dict(), opt.state_dict()),
                                       (source['model'], source['optimizer']), rtol=0, atol=0)
            self.assertEqual(step, source['step'])
            self.assertEqual(metadata['games'], args.start)
            self.log.assert_called_with(**metadata)
            if args.start == 48:
                draws.append((torch.get_rng_state(), train.rollout_jobs(args, 0, rng)))
            opt.zero_grad()
            net.queries.sum().backward()
            opt.step()
            save(args.output, net, opt, step + 1, **dict(metadata, games=args.start + args.games))

        with patch.object(train, 'improve', update):
            for mode in (None, 'detached', 'connected'):
                first = self.options(mode)
                train.main(first)
                _, state = load(first.output, SPEC, 'cpu')
                if mode is None:
                    self.assertNotIn('memory_credit', vars(first))
                    self.assertNotIn('memory_credit', state['metadata'])
                    self.assertEqual(first.length, 16)
                    continue
                self.assertEqual(state['metadata']['memory_credit'], mode)
                second = self.options(mode, 64, first.output)
                for invalid in (None, 'detached' if mode == 'connected' else 'connected'):
                    with self.assertRaisesRegex(ValueError, 'original --memory-credit'):
                        train.main(self.options(invalid, 64, first.output))
                train.main(second)
                _, child = load(second.output, SPEC, 'cpu')
                self.assertEqual(child['metadata'], dict(state['metadata'], games=80))
        for state, jobs in draws[1:]:
            self.assertTrue(torch.equal(state, draws[0][0]))
            self.assertEqual(jobs, draws[0][1])

    def test_only_ordinary_matched_scratch_at_an_intact_boundary(self):
        net, state = load(self.parent, SPEC, 'cpu')
        for changes in (dict(matched=False), dict(teacher_free=False), dict(deterministic=False),
                        dict(reset_optimizer=True), dict(start=32), dict(length=16), dict(opponent='self'),
                        dict(route_features=True), dict(separate_value_context=True), dict(main_credit=.1),
                        dict(critic_share=.25), dict(gae=.9), dict(ready_ms=0.), dict(terminal_mix=0.)):
            args = self.options()
            vars(args).update(changes)
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                train.check_memory_credit(args, net, state)
        for flag in ('--depth-fork', '--latent-fork'):
            with self.assertRaises(SystemExit), redirect_stderr(StringIO()):
                self.options(extra=[flag, '{}'])
        for changes in (dict(teacher_free=False), dict(inference_only=True), dict(used_pump_gae=True),
                        dict(length=32), dict(memory_credit='unknown')):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                train.check_memory_credit(self.options(), net, dict(state, metadata=dict(state['metadata'], **changes)))
        state['optimizer']['state'].pop(0)
        with self.assertRaisesRegex(ValueError, 'AdamW'):
            train.check_memory_credit(self.options(), net, state)

    def test_suffix_counts_each_learner_separately_without_forced_choices_or_padding(self):
        def seat(index, steps):
            return train.Sequence([[0, 1 if n % 2 else 3, 0, 0, index] for n in range(steps)], 1)

        sequences = [seat(0, 16), seat(1, 32), seat(0, 17), seat(1, 51)]
        self.assertEqual(train.memory_suffix(sequences),
                         dict(corp=dict(steps=1, choices=1), runner=dict(steps=35, choices=18)))
        self.assertEqual(train.memory_suffix(sequences[:1])['runner'], dict(steps=0, choices=0))


if __name__ == '__main__':
    unittest.main()
