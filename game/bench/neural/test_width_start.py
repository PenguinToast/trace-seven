"""CPU-only checks for a first-rollout-neutral Scratch width comparison."""
import io
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scale
from test_belief_loss import SPEC
from train import make_optimizer
from width_start import WidthStart


class WidthTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.output = self.root / 'study'
        self.args = [str(self.output), '--imitation', str(self.root / 'ref'), '--rival', str(self.root / 'past'),
                     '--lane', 'scratch', '--deals', 'width-a', '--training-seed', '173',
                     '--ordinary-beliefs', '--deterministic', '--scratch-width', '256']

    def test_uniform_for_both_sides_despite_distinct_histories_and_widths(self):
        for width in (192, 256):
            rng = torch.random.get_rng_state()
            arm = WidthStart(SPEC, width, 173)
            self.assertTrue(torch.equal(rng, torch.random.get_rng_state()))
            self.assertEqual(arm.initial, WidthStart(SPEC, width, 173).initial)
            other = WidthStart(SPEC, width, 179)
            self.assertFalse(torch.equal(arm.net.queries, other.net.queries))
            state = torch.zeros(2, 48, dtype=torch.long)
            state[1, 0] = 1
            board = torch.ones(2, 3, 32, dtype=torch.long)
            actions = torch.ones(2, 3, 36, dtype=torch.long)
            actions[:, 1, 1] = 4
            actions[1, 2, 1] = 0
            logits, value, *_ = arm.net(state, board, actions, torch.randn(2, width))
            self.assertTrue(torch.equal(logits.softmax(1), torch.tensor([[1/3]*3, [.5, .5, 0]])))
            self.assertFalse(value.any())
            self.assertTrue(arm.net.effects[-1].weight.any())
            self.assertTrue(arm.net.belief[-1].weight.any())

    def test_partial_snapshot_rebuild_is_exact_and_refuses_existing_drift(self):
        initial = self.output / 'scratch-000000.pt'
        (self.root / 'ref').write_bytes(b'fingerprint only')
        (self.root / 'past').write_bytes(b'evaluation only')
        calls = []

        class ReachedTraining(Exception):
            pass

        def intercept(cmd, **kwargs):
            if Path(cmd[3]).name == 'panel.py':
                folder = Path(cmd[4])
                folder.mkdir()
                (folder / 'report.json').write_text('{"seats":{}}')
                return
            calls.append(cmd)
            raise ReachedTraining

        with patch('scale.load') as load, patch('scale.schema', return_value=SPEC), \
                patch('scale.runtime_identity', return_value={}), patch('scale.subprocess.run', intercept), \
                patch('scale.sources', return_value='fixed'), patch('scale.print'):
            self.assertRaises(ReachedTraining, scale.run, scale.arguments(self.args))
            load.assert_called_once_with((self.root / 'past').resolve(), SPEC, 'cpu')
            manifest = self.output / 'experiment.json'
            plan = json.loads(manifest.read_bytes())
            fixed = plan['fixed']
            self.assertEqual(fixed['config'], dict(width=256, depth=3, mechanics=True))
            self.assertEqual(fixed['width_start'], dict(recipe='neutral-v1', seed=173, sha256=scale.digest(initial)))
            self.assertEqual(plan['steps'], list(scale.schedule(65536, 2048, lane='scratch')))
            command, = calls
            for key, value in [('width', '256'), ('depth', '3'), ('seed', '173'), ('checkpoint', str(initial))]:
                self.assertEqual(command[command.index('--' + key) + 1], value)
            for flag in ('--teacher-free', '--matched', '--reset-optimizer'):
                self.assertIn(flag, command)
            self.assertNotIn('--past', command)
            self.assertFalse(initial.with_suffix('.json').exists())
            original = initial.read_bytes()
            initial.unlink()
            self.assertRaises(ReachedTraining, scale.run, scale.arguments(self.args))
            self.assertEqual(initial.read_bytes(), original)
            self.assertEqual(calls[1][calls[1].index('--checkpoint') + 1], str(initial))
            initial.write_bytes(b'bad')
            self.assertRaisesRegex(ValueError, 'checkpoint', scale.run, scale.arguments(self.args))
            self.assertEqual(initial.read_bytes(), b'bad')
            initial.unlink()
            fixed['width_start']['sha256'] = '0' * 64
            manifest.write_text(json.dumps(plan))
            self.assertRaisesRegex(RuntimeError, 'configuration changed', scale.run, scale.arguments(self.args))
            self.assertFalse(initial.exists())

    def test_rejects_mixed_starts_before_output(self):
        self.assertIsNone(scale.arguments(self.args[:-2]).scratch_width)
        for extra in [['--from-run', 'base', '--at', '4096'], ['--lane', 'imitation'],
                      ['--progress', '.3'], ['--critic-share', '.25'], ['--ready-ms', '0'],
                      ['--scratch-gae', '.9'], ['--training-seed', '0']]:
            with self.subTest(extra=extra), patch('scale.schema', return_value=SPEC), self.assertRaises(ValueError):
                scale.run(scale.arguments(self.args + extra))
        self.assertFalse(self.output.exists())

    def test_lr_override_and_optimizer_clock_survive_two_blocks_without_belief_labels(self):
        arm = WidthStart(SPEC, 192, 173)
        fixed = dict(batch=1024, fade=8192)
        arm.install(self.root / 'scratch-000000.pt', arm.pin)
        state = torch.load(io.BytesIO(arm.initial), weights_only=True)
        self.assertEqual(state['optimizer']['state'], {})
        self.assertEqual((state['step'], state['metadata']['games']), (0, 0))
        for step in scale.schedule(4096, 2048, lane='scratch'):
            path = self.root / f"scratch-{step['end']:06d}.pt"
            args = SimpleNamespace(reset_optimizer=not step['start'], lr=step['lr'], belief_mode=None,
                                   route_features=False)
            optimizer = make_optimizer(arm.net, state, args)
            self.assertEqual(optimizer.param_groups[0]['lr'], step['lr'])
            for name, p in arm.net.named_parameters():
                if not name.startswith('belief.'):
                    p.grad = torch.ones_like(p)
            optimizer.step()
            state.update(step=state['step'] + 10, model=arm.net.state_dict(), optimizer=optimizer.state_dict(),
                         metadata=dict(teacher_free=True, games=step['end'], used_past_style=False,
                                       used_past_ice_style=False, belief_mode='shared', used_progress=False,
                                       used_handicap=False, progress_schedule=dict(initial=0., start=0, fade=8192)))
            torch.save(state, path)
            log = path.with_suffix('.log')
            log.write_text('{"device":"cpu"}\n{"ppo":{"padding":{"steps":{"allocated":128}}}}\n')
            path.with_suffix('.json').write_text(json.dumps(dict(
                sha256=scale.digest(path), log=log.name, **arm.inputs(self.root, step))))
            moment = state['optimizer']['state'][0]
            with patch.dict(moment, step=torch.tensor(0.)):
                self.assertRaisesRegex(ValueError, 'AdamW history', arm.verify, path, state, fixed, step)
            with patch.dict(state['optimizer']['param_groups'][0], lr=.1):
                self.assertRaisesRegex(ValueError, 'AdamW group', arm.verify, path, state, fixed, step)
            with patch.dict(state['metadata'], teacher_free=False):
                self.assertRaisesRegex(ValueError, 'provenance', arm.verify, path, state, fixed, step)
            original = log.read_text()
            log.write_text(original.replace('"padding"', '"belief_brier":0.1,"padding"'))
            self.assertRaisesRegex(ValueError, 'AdamW history', arm.verify, path, state, fixed, step)
            log.write_text(original)
            arm.verify(path, state, fixed, step)
        self.assertEqual((arm.updates, arm.choices), (2, 20))


if __name__ == '__main__':
    unittest.main()
