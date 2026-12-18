"""Exercise the worker validator using the controller's real plan and CPU AdamW."""
from contextlib import redirect_stdout
from hashlib import sha256
import io
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_check
import cloud_train
import native
import native_replay
from native_resume import Boundary
from test_belief_loss import SPEC


class WorkerCheck(unittest.TestCase):
    def setUp(self):
        torch.set_num_threads(1)
        self.enterContext(torch.random.fork_rng(devices=[]))
        self.enterContext(patch.object(native, 'schema', return_value=SPEC))
        self.enterContext(patch.object(torch.cuda, 'set_rng_state', side_effect=AssertionError('used CUDA')))
        root = Path(self.enterContext(TemporaryDirectory()))
        (root/'source.tar.gz').write_bytes(b'fixture')
        self.lane = root/'scratch'
        self.lane.mkdir()
        self.workload = self.lane/'workload.json'
        rounds = [dict(seed=f'round-{i}', games=432, parallel=384, pairs=[[{}, {}]]*432) for i in range(2)]
        self.workload.write_text(json.dumps(dict(rounds=rounds)))
        self.initial = self.lane/'initial.pt'
        net = native.Policy(dict(SPEC, profile=native.HISTORY_PROFILE+'-pass'), width=16, depth=1, mechanics=True)
        native.save(self.initial, net, native.native_optimizer(net, .001), 0, teacher_free=True)
        self.plan = self.lane/'plan.json'
        recipe = cloud_train.recipe(root, 'scratch')
        self.plan.write_text(json.dumps(recipe))
        args = native.arguments([str(self.workload), 'unused', *recipe['flags'],
                                 '--audit-workers', '5', '--checkpoint', str(self.initial)])
        args.device = 'cpu'
        torch.default_generator.manual_seed(args.seed)
        opt = native.native_optimizer(net, args.lr)
        boundary = Boundary(args, self.workload.read_bytes())
        audit = dict(checked=[dict(deal=j, winner='runner', steps=9, passes=1, digest='0'*64)
                              for j in range(432)], replayed=[], disputed=[])
        for i, source in enumerate(rounds):
            # Create actual AdamW moments without playing games or training a policy.
            for name, p in net.named_parameters():
                if not name.startswith('belief.'):
                    p.grad = torch.zeros_like(p)
            for _ in range(args.epochs):
                opt.step()
            meta = boundary.snapshot(net, opt, np.random.default_rng(17), i, source, True, audit, 'a'*64, 'b'*64)
            native.save(self.lane/f'{i:04d}.pt', net, opt, (i+1)*args.epochs, teacher_free=True,
                        source=str(self.initial), games=432*(i+1), profile=net.spec['profile'], resume=meta)

    def check(self, step, checkpoint):
        return cloud_check.check(self.plan, self.workload, checkpoint, step)

    def test_initial_middle_and_finished_cursor(self):
        for i, path in enumerate([self.initial, self.lane/'0000.pt', self.lane/'0001.pt']):
            self.assertEqual(self.check(i, path), sha256(path.read_bytes()).hexdigest())
        with self.assertRaisesRegex(ValueError, 'step'):
            self.check(2, self.lane/'0000.pt')
        with self.assertRaisesRegex(ValueError, 'step'):
            self.check(3, self.lane/'0001.pt')
        with self.assertRaisesRegex(ValueError, 'initial'):
            self.check(0, self.lane/'0001.pt')

    def test_final_checkpoint_must_be_restorable_on_cpu(self):
        p = self.lane/'0001.pt'
        state = torch.load(p, weights_only=True, map_location='cpu')
        meta = state['metadata']['resume']
        meta['device'] = 'cuda'
        for group in state['optimizer']['param_groups']:
            group['fused'] = True
        torch.save(state, p)
        with self.assertRaisesRegex(ValueError, 'CUDA'):
            self.check(2, p)
        meta['rng']['cuda'] = torch.zeros(16, dtype=torch.uint8)
        torch.save(state, p)
        self.assertEqual(self.check(2, p), sha256(p.read_bytes()).hexdigest())
        state['optimizer']['state'].popitem()
        torch.save(state, p)
        with self.assertRaisesRegex(ValueError, 'optimizer'):
            self.check(2, p)
        state = torch.load(self.lane/'0000.pt', weights_only=True, map_location='cpu')
        state['metadata']['resume']['audit']['checked'].pop()
        torch.save(state, p)
        with self.assertRaisesRegex(ValueError, 'audit'):
            self.check(1, p)

    def test_reject_foreign_ancestry_recipe_and_schedule(self):
        original = json.loads(self.plan.read_bytes())
        for delta in [dict(initial='f'*64), dict(lane='imitation', teacher_free=False),
                      dict(flags=original['flags'] + ['--lr', '.01'])]:
            self.plan.write_text(json.dumps(dict(original, **delta)))
            with self.assertRaises(ValueError):
                self.check(1, self.lane/'0000.pt')
        self.plan.write_text(json.dumps(original))
        self.workload.write_bytes(self.workload.read_bytes() + b' ')
        with self.assertRaisesRegex(ValueError, 'workload'):
            self.check(1, self.lane/'0000.pt')


class SegmentReplay(unittest.TestCase):
    def test_only_replay_the_segment_in_a_resumed_directory(self):
        lane = Path(self.enterContext(TemporaryDirectory()))
        exe = lane/'unused'
        exe.touch()
        self.enterContext(patch.object(sys, 'argv', ['replay', str(lane), '--exe', str(exe)]))
        for start, expected in [(None, [0, 1, 2]), (1, [1, 2]), (3, []), (-1, []), (True, [])]:
            recipe = dict(iterations=3)
            if start is not None:
                recipe['start_iteration'] = start
            (lane/'args.json').write_text(json.dumps(recipe))
            report = dict(games=1, complete=1, steps=2, rows=1, recovered=0,
                          unsupported=[], mismatched=[], regressions=[], seconds=0.)
            with patch.object(native_replay, 'replay', return_value=report) as replay, redirect_stdout(io.StringIO()):
                if expected:
                    native_replay.main()
                else:
                    with self.assertRaisesRegex(ValueError, 'iteration'):
                        native_replay.main()
                self.assertEqual([call.args[0].name for call in replay.call_args_list],
                                 [f'{i:04d}.json' for i in expected])
