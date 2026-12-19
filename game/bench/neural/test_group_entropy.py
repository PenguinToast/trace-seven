"""E549 CPU checks on synthetic weights with actual PPO and queue restart."""
from contextlib import redirect_stdout
from copy import deepcopy
from hashlib import sha256
import io
import json
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
from time import monotonic
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arena
import group_entropy as group
import learning
import model
import native
import native_audit
import ordered_learner
import queue_catalogue
import queue_window_curve
import test_native_resume as fixtures


PACKAGE = Path(__file__).resolve().parents[2]/'.neural/cloud-span-e542/inputs.tar.gz'


def frozen_source():
    """Read just the worker text. No checkpoint from this archive is loaded."""
    with tarfile.open(PACKAGE, 'r|gz') as tar:
        for member in tar:
            if member.name == '.neural/bounded-ab-source/bench/neural/native.py':
                if not member.isfile() or not 0 < member.size < 1 << 20:
                    raise ValueError('Invalid native source')
                data = tar.extractfile(member).read()
                if sha256(data).hexdigest() != group.ORIGINAL:
                    raise ValueError('Expected E542 worker')
                return data
    raise ValueError('Missing E542 worker')


class GroupEntropy(unittest.TestCase):
    def setUp(self):
        self.addCleanup(torch.set_rng_state, torch.get_rng_state())
        self.addCleanup(torch.set_num_threads, torch.get_num_threads())
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled(),
                        warn_only=torch.is_deterministic_algorithms_warn_only_enabled())
        self.addCleanup(torch.set_float32_matmul_precision, torch.get_float32_matmul_precision())
        torch.set_num_threads(1)
        torch.manual_seed(549)
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.spec = dict(fixtures.SPEC, profile=group.PROFILE)
        self.net = native.Policy(self.spec, width=16, depth=2, mechanics=True)
        self.opt = native.native_optimizer(self.net, group.BASE)
        for name, param in self.net.named_parameters():
            if not name.startswith('belief.'):
                param.grad = torch.randn_like(param)*.01
        self.opt.step()
        self.parent = group.PARENTS['group-a']
        for state in self.opt.state.values():
            state['step'].fill_(self.parent['adam_steps'])
        self.initial = self.root/'parent.pt'
        model.save(self.initial, self.net, self.opt, 80, teacher_free=True, games=17280,
                   source='.neural/warm-a/scratch.pt', profile=group.PROFILE,
                   warm_rate=dict(seed=673, workload=self.parent['workload'], rate=3e-6,
                                  parent=dict(checkpoint=self.parent['initial'])),
                   catalogue_padding=True, ppo_no_prefill=True)
        fake = dict(self.parent, checkpoint=fixtures.digest(self.initial))
        self.enterContext(patch.dict(group.PARENTS, {'group-a': fake}))
        self.raw = json.dumps(dict(rounds=[
            dict(seed=f'group-a-0/{i}/0', games=2, parallel=2, pairs=[[{}, {}], [{}, {}]])
            for i in range(4)])).encode()
        self.workload = sha256(self.raw).hexdigest()

    def workspace(self, label):
        root = self.root/label/'group-a'
        root.mkdir(parents=True)
        staged = root/'scratch.partial'
        group.stage(827, self.initial, staged, self.spec, group.PROFILE, True)
        staged.rename(root/'scratch.pt')
        (root/'experiment.json').write_text('{}')
        commands = [queue_window_curve._smoke_command(root, slot, 827, Path('unused'), True)
                    for slot in (0, 1)]
        for cmd in commands:
            Path(cmd[0]).write_bytes(self.raw)
        return root, commands

    def test_counterbalance_only_changes_ppo_entropy(self):
        for seed, expected in [(827, [.003, .009]), (829, [.009, .003])]:
            records = [group.assignment(seed, f'lane{i}', self.workload) for i in (0, 1)]
            self.assertEqual([r['entropy'] for r in records], expected)
            self.assertEqual(records[0] | dict(entropy=expected[1]), records[1])
            self.assertEqual(records[0]['rate'], 3e-6)
            self.assertEqual(records[0]['parent']['seed'], 673 if seed == 827 else 677)
        root, commands = self.workspace('check')
        for slot, cmd in enumerate(commands):
            args = native.arguments(cmd)
            rounds = json.loads(self.raw)['rounds']
            record = group.admit(args, self.spec, self.raw, rounds)
            before = vars(args).copy()
            local = group.ppo_args(args, record)
            self.assertEqual(before, vars(args))
            self.assertEqual(vars(local), before | dict(entropy=(.003, .009)[slot]))
            with self.assertRaisesRegex(ValueError, 'arm'):
                group.ppo_args(args, group.assignment(827, f'lane{1-slot}', self.workload))
            with self.assertRaisesRegex(ValueError, 'workloads'):
                group.admit(args, self.spec, self.raw+b' ', rounds)
            for change in (dict(lr=1e-5), dict(seed=829), dict(entropy=.009), dict(epochs=1), dict(transfer=True)):
                with patch.multiple(args, **change), self.assertRaises(ValueError):
                    group.admit(args, self.spec, self.raw, rounds)
            rounds[0]['seed'] = 'group-a-1/0/0'
            with self.assertRaises(ValueError):
                group.admit(args, self.spec, self.raw, rounds)
        with self.assertRaisesRegex(ValueError, 'E542'):
            group.inject(b'changed script')

    def test_rejects_changed_parent_age_or_mislabeled_restart(self):
        root, commands = self.workspace('resume')
        args = native.arguments(commands[1])
        record = group.assignment(827, 'lane1', self.workload)
        state = torch.load(self.initial, weights_only=True, map_location='cpu')
        bad = deepcopy(state)
        next(iter(bad['optimizer']['state'].values()))['step'].add_(1)
        with self.assertRaisesRegex(ValueError, 'age'):
            group.restore(self.net, self.opt, bad, args, record)
        state['step'] = 2
        state['metadata'].update(source=str(root/'scratch.pt'), games=2, warm_rate=record)
        fresh = native.native_optimizer(self.net, 3e-6)
        group.restore(self.net, fresh, state, args, record)
        self.assertFalse(fresh.state)  # Local queue restores just before the first PPO batch.
        for change in (dict(entropy=.003), dict(workload='0'*64), dict(seed=829), dict(rate=1e-5)):
            state['metadata']['warm_rate'] = record | change
            with self.assertRaisesRegex(ValueError, 'restart'):
                group.restore(self.net, fresh, state, args, record)

    @unittest.skipUnless(PACKAGE.is_file(), 'Optional sealed E542 worker unavailable')
    def test_actual_ppo_bonus_both_passes_and_exact_resume(self):
        original = frozen_source()
        injected = group.inject(original)
        with self.assertRaises(ValueError):
            group.inject(injected)
        self.addCleanup(sys.path.__setitem__, slice(None), list(sys.path))
        env = fixtures.NativeResumeTest()
        env.seen = []
        update = learning.update

        class Tiny:
            # Keep the optimizer, original PPO loss and resume wrapper.
            # Substitute only the width-192 ordered device kernels.
            def __init__(self, *args):
                pass

            def run(self, epoch, *args, **kwargs):
                return epoch(*args, **kwargs)

            def finish(self):
                return {}

        def run(root, cmd, *, reference=None, start=0):
            lane = Path(cmd[1])
            expected = .003 if lane.name == 'lane0' else .009
            bonuses = []

            def observe(net, opt, blocks, length, rl, amp, bonus, *a, **kw):
                bonuses.append(bonus)
                # Independent reference runs the original worker with the
                # fixed coefficient at the loss itself.
                return update(net, opt, blocks, length, rl, amp, bonus if reference is None else reference, *a, **kw)

            with (patch.object(learning, 'update', observe), lane.with_suffix('.log').open('w') as out,
                  redirect_stdout(out)):
                queue_catalogue.worker(root/'native.py', cmd, monotonic())
            self.assertEqual(bonuses, [expected if reference is None else .003]*((4-start)*2))
            state = torch.load(lane/'0003.pt', map_location='cpu', weights_only=True)
            if reference is None:
                saved = json.loads((lane/'args.json').read_bytes())
                self.assertEqual(saved['entropy'], .003)
                group.check_conversion(lane, saved, state['metadata'], 4, None)
                for i in range(4):
                    log = json.loads((lane/f'{i:04d}.ready.json').read_bytes())['log']
                    self.assertEqual(log[-1]['warm_rate'], state['metadata']['warm_rate'])
                    self.assertEqual((log[-1]['effective_entropy'], log[-1]['effective_lr']), (expected, 3e-6))
                self.assertEqual({s['step'].item() for s in state['optimizer']['state'].values()}, {30632})
            return state

        with (patch.dict(sys.modules, warm_rate=group), patch.object(arena, 'play', side_effect=env.play),
              patch.object(model, 'schema', return_value=fixtures.SPEC),
              patch.object(native_audit, 'AuditWorkers'),
              patch.object(native_audit, 'StreamAudit') as audit,
              patch.object(ordered_learner, 'Ordered', Tiny), redirect_stdout(io.StringIO())):
            audit.return_value.__enter__.return_value.finish.return_value = [{}, {}]
            root, commands = self.workspace('actual')
            ref, controls = self.workspace('reference')
            (root/'native.py').write_bytes(injected)
            (ref/'native.py').write_bytes(original)
            endpoints = [run(root, cmd) for cmd in commands]
            self.assertEqual(env.seen[:4], env.seen[4:])
            self.assertTrue(any(not torch.equal(t, endpoints[1]['model'][k])
                                for k, t in endpoints[0]['model'].items()))
            for slot, final in enumerate(endpoints):
                reference = run(ref, controls[slot], reference=(.003, .009)[slot])
                for key in ('model', 'optimizer'):
                    env.assert_identical(final[key], reference[key])
                lane = root/f'lane{slot}'
                # Simulate a torn attempt only inside the disposable fixture.
                for i in (2, 3):
                    (lane/f'{i:04d}.ready.json').unlink()
                env.assert_identical(final, run(root, commands[slot], start=2))
                self.assertEqual(env.seen[2:4], env.seen[-2:])
            log = root/'lane1.log'
            log.write_text(log.read_text().replace('"effective_entropy": 0.009', '"effective_entropy": 0.003', 1))
            saved = json.loads((root/'lane1/args.json').read_bytes())
            with self.assertRaisesRegex(ValueError, 'prefix'):
                group.check_conversion(root/'lane1', saved, endpoints[1]['metadata'], 4, None)


if __name__ == '__main__':
    unittest.main()
