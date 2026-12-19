"""E398. Check fresh and restored schedules without a device or production weights."""
from contextlib import chdir
import json
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_curve as curve


class CurveTest(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(tempfile.TemporaryDirectory())))
        self.root = Path('.neural/curve-a')
        self.root.parent.mkdir()
        self.exe = Path('.neural/progress-e395')
        self.scratch, self.past = (Path('.neural')/p for p in ('scratch.pt', 'past.pt'))
        for path in self.exe, self.scratch, self.past:
            path.write_bytes(path.name.encode())

    def setup_curve(self, smoke=False):
        def transfer(source, tmp, base, profile, free):
            self.assertEqual((source, profile, free), (self.scratch, 'manual-compact-9-pass', True))
            tmp.write_bytes(b'compact')

        def specs(raw, cfg, cards):
            self.assertEqual(cfg.slots, 2 if smoke else 384)
            self.assertEqual(cfg.iterations, 2 if smoke else 40)
            return raw, [dict(games=2 if smoke else 432)]*cfg.iterations

        trial = SimpleNamespace(transfer=None, ARMS={'v9-pass': 'manual-compact-9-pass'},
                                SCRIPT=Path('sim.ts'), sim_command=lambda _: ['runtime', 'sim'],
                                registration_rounds=specs)
        inputs = dict(horizon_inputs=SimpleNamespace(transfer=transfer), numpy=SimpleNamespace(__version__='n'),
                      torch=SimpleNamespace(__version__='t', cuda=SimpleNamespace(get_device_name=lambda: '4090')))
        args = SimpleNamespace(directory=self.root, scratch=self.scratch, past=self.past,
                               exe=self.exe, smoke=smoke, serial=False)
        options = [str(self.root), '--curve-rounds', '40', '--scratch', str(self.scratch),
                   '--past', str(self.past), '--exe', str(self.exe)] + (['--smoke'] if smoke else [])
        with patch.dict(sys.modules, inputs), patch.object(curve.driver.subprocess, 'check_output',
                side_effect=lambda cmd: cmd[cmd.index('--seed')+1].encode()):
            commands, _, exp = curve.prepare(trial, args, options, {'cardIds': []})
        self.assertIsNone(trial.transfer)
        self.assertEqual(exp['seeds'], [541, 547])
        self.assertEqual(list(exp['workloads']), ['curve-a-0', 'curve-a-1'])
        self.assertEqual(len(set(exp['workloads'].values())), 2)
        return commands

    def test_recovery_requires_exact_commands_and_alternating_prefix(self):
        commands = self.setup_curve()
        self.assertEqual(curve._plan(commands, False), ([0, 0], 40))
        for i, cmd in enumerate(commands):
            self.assertEqual(cmd[cmd.index('--iterations')+1], '40')
            self.assertEqual(cmd[cmd.index('--seed')+1], str((541, 547)[i]))
            self.assertIn('--overlap-credit', cmd)
            self.assertEqual(cmd[-1], '--ppo-no-prefill')
            folder = Path(cmd[1])
            folder.mkdir()
            for n in range(40-i):
                (folder/f'{n:04d}.ready.json').touch()
        self.assertEqual(curve._plan(self.setup_curve(), False), ([40, 39], 40))
        for invalid in (commands[::-1], [commands[0]]*2, [commands[0], commands[1][:-1]]):
            with self.assertRaises(ValueError):
                curve._plan(invalid, False)
        (self.root/'lane1/0038.ready.json').unlink()
        with self.assertRaisesRegex(ValueError, 'recovery order'):
            curve._plan(commands, False)
        (self.root/'lane1/0039.ready.json').touch()
        with self.assertRaisesRegex(ValueError, 'prefix'):
            curve._plan(commands, False)

    def test_smoke_cannot_resume_with_different_past_or_live_mode(self):
        commands = self.setup_curve(True)
        self.assertEqual(curve._plan(commands, True), ([0, 0], 2))
        with self.assertRaises(ValueError):
            curve._plan(commands, False)
        self.past.write_bytes(b'other opponent')
        with self.assertRaisesRegex(ValueError, 'opponent'):
            self.setup_curve(True)

    def test_panel_ownership_and_same_lane_contrasts(self):
        commands = self.setup_curve()
        seen = []
        for cmd in commands:
            folder = Path(cmd[1])
            folder.mkdir()
            for n in (16, 40):
                (folder/f'{n-1:04d}.ready.json').write_text(json.dumps({'files': {'.pt': f'{folder.name}-{n}'}}))

        def panel(args, name, path, expected, *, warm):
            seen.append(name)
            self.assertEqual(expected, name)
            self.assertEqual(warm, name != 'direct')
            if warm:
                lane, count = name.split('-')
                self.assertEqual(path, self.root/lane/f'{int(count)-1:04d}.pt')
            else:
                self.assertEqual(path, self.root/'scratch.pt')
            return name

        args = SimpleNamespace(directory=self.root, smoke=False, iterations=40)
        with patch.object(curve, 'panel', panel):
            times, changes = curve.evaluate(SimpleNamespace(contrast=lambda a, b: [a, b]), args, 'direct')
        self.assertEqual(seen, ['direct', 'lane0-40', 'lane1-40', 'lane0-16', 'lane1-16'])
        self.assertEqual([row['name'] for row in times], seen)
        for lane in ('lane0', 'lane1'):
            self.assertEqual(changes['16_to_40'][lane], [lane+'-16', lane+'-40'])
            self.assertEqual(changes['40'][lane], ['direct', lane+'-40'])


if __name__ == '__main__':
    unittest.main()
