"""No external checkpoints. Exercise AdamW and queue recovery on synthetic seats."""
from contextlib import redirect_stdout
from copy import deepcopy
from hashlib import sha256
import io
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from time import monotonic
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arena
import model
import native
import native_audit
import ordered_learner
import queue_catalogue
import queue_window_curve
import test_native_resume as fixtures
import warm_rate as warm

FROZEN = (Path(__file__).resolve().parents[2] /
          '.neural/pilot-e428-1/.neural/bounded-ab-source/bench/neural/native.py')


class WarmRateTest(unittest.TestCase):
    def setUp(self):
        self.addCleanup(torch.set_rng_state, torch.get_rng_state())
        self.addCleanup(torch.set_num_threads, torch.get_num_threads())
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled(),
                        warn_only=torch.is_deterministic_algorithms_warn_only_enabled())
        self.addCleanup(torch.set_float32_matmul_precision, torch.get_float32_matmul_precision())
        torch.set_num_threads(1)
        torch.manual_seed(311)
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)/'warm-a'
        self.root.mkdir()
        self.initial = self.root/'scratch.pt'
        self.spec = dict(fixtures.SPEC, profile=warm.PROFILE)
        self.net = native.Policy(self.spec, width=16, depth=2, mechanics=True)
        self.opt = native.native_optimizer(self.net, warm.BASE)
        for name, param in self.net.named_parameters():
            if not name.startswith('belief.'):
                param.grad = torch.randn_like(param)*.01
        self.opt.step()
        for slot in self.opt.state.values():
            slot['step'].fill_(15112)
        model.save(self.initial, self.net, self.opt, 80, teacher_free=True, games=17280,
                   source='.neural/ppo-428-a/scratch.pt', profile=warm.PROFILE,
                   catalogue_padding=True, ppo_no_prefill=True)
        self.raw = json.dumps(dict(rounds=[
            dict(seed=f'warm-a-0/{i}/0', games=2, parallel=2, pairs=[[{}, {}], [{}, {}]])
            for i in range(4)])).encode()
        self.workload = sha256(self.raw).hexdigest()
        self.parents = warm.PARENTS.copy()
        self.parents[673] = dict(self.parents[673], checkpoint=fixtures.digest(self.initial))
        self.argv = []
        for i in (0, 1):
            argv = queue_window_curve._smoke_command(self.root, i, 673, Path('unused'), True)
            Path(argv[0]).write_bytes(self.raw)
            self.argv.append(argv)
        (self.root/'experiment.json').write_text('{}')

    def test_pin_recipe_and_counterbalanced_assignment(self):
        for seed, rates in [(673, (warm.BASE, warm.LOWER)), (677, (warm.LOWER, warm.BASE))]:
            pair = [warm.assignment(seed, 'lane'+str(i), self.workload) for i in (0, 1)]
            self.assertEqual([r['rate'] for r in pair], list(rates))
            self.assertEqual(pair[0]['parent'], pair[1]['parent'])
        with self.assertRaises(ValueError):
            warm.inject(b'wrong worker')
        with self.assertRaisesRegex(ValueError, 'terminal archive'):
            warm.verify_archive(self.initial, 673)
        args = native.arguments(self.argv[0])
        rounds = json.loads(self.raw)['rounds']
        with self.assertRaisesRegex(ValueError, 'parent bytes'):
            warm.admit(args, self.spec, self.raw, rounds)
        with patch.object(warm, 'PARENTS', self.parents):
            staged = self.root/'scratch.partial'
            with self.assertRaisesRegex(ValueError, 'policy bytes'):
                warm.stage(677, self.initial, staged, self.spec, warm.PROFILE, True)
            self.assertFalse(staged.exists())
            warm.stage(673, self.initial, staged, self.spec, warm.PROFILE, True)
            self.assertEqual(staged.read_bytes(), self.initial.read_bytes())
            self.assertEqual(warm.admit(args, self.spec, self.raw, rounds),
                             warm.assignment(673, 'lane0', self.workload))
            for changes in (dict(seed=601), dict(seed=677), dict(lr=warm.LOWER),
                            dict(transfer=True), dict(block_sample='priority'), dict(epochs=1)):
                with patch.multiple(args, create=True, **changes), self.assertRaises(ValueError):
                    warm.admit(args, self.spec, self.raw, rounds)
            with self.assertRaisesRegex(ValueError, 'Different lane'):
                warm.admit(args, self.spec, self.raw+b' ', rounds)
            rounds[0]['seed'] = 'ppo-428-a-0/0/0'
            with self.assertRaises(ValueError):
                warm.admit(args, self.spec, json.dumps(rounds).encode(), rounds)

    def test_span_distinguishes_inherited_moments_from_a_lane_restart(self):
        import span_rate

        args = native.arguments(self.argv[0])
        args.iterations = 240
        args.device = 'cuda'
        for name, seeds in span_rate.SEEDS.items():
            record = span_rate.assignment(seeds[0], 'lane0', self.workload)
            parent = record['parent']
            state = torch.load(self.initial, weights_only=True, map_location='cpu')
            meta = state['metadata']
            meta.update(source='.neural/'+parent['job']+'/scratch.pt',
                        warm_rate=dict(seed=parent['seed'], workload=parent['workload'],
                                       parent=dict(checkpoint=parent['initial']), rate=span_rate.BASE))
            for slot in state['optimizer']['state'].values():
                slot['step'].fill_(parent['adam_steps'])
            opt = native.native_optimizer(self.net, span_rate.BASE)
            span_rate.restore(self.net, opt, deepcopy(state), args, record)
            fixtures.NativeResumeTest().assert_identical(opt.state_dict(), state['optimizer'])
            next(iter(state['optimizer']['state'].values()))['step'].add_(1)
            with self.assertRaisesRegex(ValueError, 'age'):
                span_rate.restore(self.net, opt, state, args, record)

            # Step 80 and 17,280 games occur in both histories. A true
            # restart leaves optimizer loading to native_resume.
            meta['source'] = str(args.checkpoint)
            with self.assertRaisesRegex(ValueError, 'restart'):
                span_rate.restore(self.net, opt, state, args, record)
            meta['warm_rate'] = record
            fresh = native.native_optimizer(self.net, span_rate.BASE)
            span_rate.restore(self.net, fresh, state, args, record)
            self.assertFalse(fresh.state)
            other = span_rate.assignment(seeds[1], 'lane1', self.workload)
            with self.assertRaisesRegex(ValueError, 'restart'):
                span_rate.restore(self.net, fresh, state, args, other)

    def test_moments_preserved_missing_and_remapped_slots_rejected(self):
        args = native.arguments(self.argv[1])
        state = torch.load(self.initial, weights_only=True, map_location='cpu')
        with patch.object(warm, 'PARENTS', self.parents):
            record = warm.assignment(673, 'lane1', self.workload)
        opt = native.native_optimizer(self.net, warm.BASE)
        before = torch.get_rng_state()
        warm.restore(self.net, opt, deepcopy(state), args, record)
        self.assertTrue(torch.equal(torch.get_rng_state(), before))
        fixtures.NativeResumeTest().assert_identical(opt.state_dict(), self.opt.state_dict())
        for case in ('missing', 'age', 'nonfinite', 'lr', 'order', 'branch'):
            bad = deepcopy(state)
            slots = bad['optimizer']['state']
            if case == 'missing':
                slots.pop(0)
            elif case == 'age':
                slots[0]['step'].sub_(1)
            elif case == 'nonfinite':
                slots[0]['exp_avg'].fill_(float('nan'))
            elif case == 'lr':
                bad['optimizer']['param_groups'][0]['lr'] = warm.LOWER
            elif case == 'order':
                bad['model'] = dict(reversed(bad['model'].items()))
            else:
                bad.update(step=4)
                bad['metadata'].update(warm_rate=dict(record, rate=warm.BASE), source=str(args.checkpoint), games=4)
            with self.subTest(case=case), self.assertRaises(ValueError):
                warm.restore(self.net, opt, bad, args, record)

    @unittest.skipUnless(FROZEN.is_file(), 'Local pinned E428 source unavailable')
    def test_injected_worker_resumes_exactly_with_lazy_queue_restore(self):
        # Keep real PPO, queue optimizer/RNG handoff and marker checks. Replace
        # simulator, referee and the width-192 device kernels for this fixture.
        script = self.root/'native.py'
        script.write_bytes(warm.inject(FROZEN.read_bytes()))
        self.addCleanup(sys.path.__setitem__, slice(None), list(sys.path))
        env = fixtures.NativeResumeTest()
        env.seen = []
        class Tiny:
            def __init__(self, *args):
                pass
            def run(self, epoch, *args, **kwargs):
                return epoch(*args, **kwargs)
            def finish(self):
                return {}
        def run(slot):
            with (self.root/f'lane{slot}.log').open('w') as output, redirect_stdout(output):
                queue_catalogue.worker(script, self.argv[slot], monotonic())
        def completed(slot):
            lane = self.root/f'lane{slot}'
            state = torch.load(lane/'0003.pt', map_location='cpu', weights_only=True)
            saved = json.loads((lane/'args.json').read_bytes())
            warm.check_conversion(lane, saved, state['metadata'], 4, None)
            for i in range(4):
                marker = json.loads((lane/f'{i:04d}.ready.json').read_bytes())
                timer = marker['log'][-1]
                self.assertEqual(timer['warm_rate'], state['metadata']['warm_rate'])
                self.assertEqual(timer['effective_lr'], (warm.BASE, warm.LOWER)[slot])
            self.assertEqual(state['optimizer']['param_groups'][0]['lr'], warm.BASE)
            self.assertEqual({s['step'].item() for s in state['optimizer']['state'].values()}, {15120})
            return state
        with (patch.object(warm, 'PARENTS', self.parents),
              patch.object(arena, 'play', side_effect=env.play),
              patch.object(model, 'schema', return_value=fixtures.SPEC),
              patch.object(native_audit, 'AuditWorkers'),
              patch.object(native_audit, 'StreamAudit') as audit,
              patch.object(ordered_learner, 'Ordered', Tiny), redirect_stdout(io.StringIO())):
            audit.return_value.__enter__.return_value.finish.return_value = [{}, {}]
            run(0)
            run(1)
            control, lower = completed(0), completed(1)
            self.assertEqual(env.seen[:4], env.seen[4:])
            self.assertTrue(any(not torch.equal(t, lower['model'][k]) for k, t in control['model'].items()))
            # Rewind only this test's disposable markers, leaving late artifacts
            # as a torn run. The queue must resume from 0001, not the ancestor.
            for slot, final in enumerate((control, lower)):
                for i in (2, 3):
                    (self.root/f'lane{slot}/{i:04d}.ready.json').unlink()
                run(slot)
                env.assert_identical(final, completed(slot))
                self.assertEqual(env.seen[2:4], env.seen[-2:])
            log = self.root/'lane1.log'
            log.write_text(log.read_text().replace('"effective_lr": 1.5e-06', '"effective_lr": 3e-06', 1))
            with self.assertRaisesRegex(ValueError, 'rate or prefix'):
                completed(1)


if __name__ == '__main__':
    unittest.main()
