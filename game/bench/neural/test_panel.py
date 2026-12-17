"""Exercise the panel lock and exported logs without loading or playing a model."""
from contextlib import nullcontext, redirect_stdout
import io
import json
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import panel
from test_scorecard import fixtures


class PanelTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.directory = Path(temp.name)
        self.net, self.past = self.directory / 'candidate', self.directory / 'rival'
        self.net.write_bytes(b'challenger')
        self.past.write_bytes(b'frozen')
        self.profiles = {self.net: 'manual-compact-3-pass', self.past: None}
        self.versions = {self.net: 2, self.past: 2}
        self.invocations = []
        self.omit = False
        modules = patch.dict(sys.modules, {
            'model': SimpleNamespace(checkpoint_profile=self.profiles.__getitem__,
                                     checkpoint_version=self.versions.__getitem__,
                                     COMPACT_PROFILES={'manual-compact-3-pass', 'manual-compact-2'}),
            'train': SimpleNamespace(arguments=lambda cmd: cmd, main=self.simulate),
            'workers': SimpleNamespace(WorkerPool=lambda: nullcontext('shared')),
        })
        modules.start()
        self.addCleanup(modules.stop)

    def args(self, *flags):
        return panel.arguments([str(self.directory / 'panel'), '--checkpoint', str(self.net),
                                '--past', str(self.past), *flags])

    def simulate(self, cmd, eval_pool):
        self.assertEqual(eval_pool, 'shared')
        self.invocations.append(cmd)
        value = lambda flag: cmd[cmd.index(flag) + 1]
        rival = value('--opponent')
        self.assertEqual((cmd[0], value('--pool'), value('--baseline')), ('eval', 'dev', 'hard'))
        self.assertEqual('--past' in cmd, rival == 'past')
        if rival == 'past':
            self.assertEqual(value('--past'), str(self.past))
        with Path(value('--results')).open('x') as output:
            for row in fixtures(int(value('--games')), (rival,), cached=True):
                row.update(checkpoint=panel.digest(self.net), deals=value('--deals'),
                           past=panel.digest(self.past) if rival == 'past' else None,
                           manual='--manual' in cmd, binary='--binary' in cmd)
                if '--compact' in cmd and not self.omit:
                    row['profiles'] = {'net': self.profiles[self.net]}
                print(json.dumps(row), file=output)

    def test_one_registered_compact_challenger_and_unmodified_frozen_controls(self):
        args = self.args('--compact', '--manual', '--binary', '--games', '2', '--deals', 'fixed')
        with redirect_stdout(io.StringIO()):
            self.assertEqual(panel.run(args), 0)
        self.assertEqual(len(self.invocations), 4)
        for cmd in self.invocations:
            self.assertTrue({'--manual', '--compact', '--binary', '--control-cache'} <= set(cmd))
        plan = json.loads((args.directory / 'plan.json').read_text())
        report = json.loads((args.directory / 'report.json').read_text())
        self.assertEqual(plan['profiles'], {'net': 'manual-compact-3-pass'})
        self.assertEqual(plan['profiles'], report['settings']['profiles'])
        self.assertEqual(report['settings']['past'], panel.digest(self.past))
        self.assertEqual(report['verdict'], 'diagnostic')

    def test_compact_plan_cannot_accept_full_logs(self):
        args = self.args('--compact', '--manual', '--games', '2')
        self.omit = True
        with redirect_stdout(io.StringIO()), self.assertRaisesRegex(ValueError, 'pilot changed'):
            panel.run(args)
        self.assertFalse((args.directory / 'report.json').exists())

    def test_incompatible_settings_fail_before_confirmation_or_first_batch(self):
        for flags in (('--manual',), ('--compact',), ('--compact', '--manual', '--confirm'),
                      ('--compact', '--manual', '--search', '2'), ('--compact', '--manual', '--selective'),
                      ('--compact', '--manual', '--refine-worlds', '2')):
            args = self.args(*flags)
            with self.subTest(flags=flags), self.assertRaises(ValueError):
                panel.run(args)
            self.assertFalse(args.directory.exists())
        args = self.args('--compact', '--manual')
        self.versions[self.past] = 1
        with self.assertRaisesRegex(ValueError, 'full v2'):
            panel.run(args)
        self.versions[self.past] = 2
        self.profiles[self.past] = 'manual-compact-2'
        with self.assertRaisesRegex(ValueError, 'full checkpoint'):
            panel.run(args)
        self.profiles[self.net] = self.profiles[self.past] = None
        with self.assertRaisesRegex(ValueError, 'compact challenger'):
            panel.run(args)
        self.assertFalse(args.directory.exists())
        self.assertFalse(self.invocations)

    def test_pair_excludes_reserved_rival_and_confirmation_before_play(self):
        self.profiles[self.net] = None
        for flags, error in [((), 'separate from Past'), (('--confirm',), 'development')]:
            args = self.args('--sample', '--ensemble', 'logits', str(self.past), *flags)
            with self.assertRaisesRegex(ValueError, error):
                panel.run(args)
            self.assertFalse(args.directory.exists())
            self.assertFalse(self.invocations)

    def test_run_diagnostics_stay_out_of_confirmation_and_require_ledger_in_all_games(self):
        self.profiles[self.net] = None
        with self.assertRaisesRegex(ValueError, 'development'):
            panel.run(self.args('--confirm', '--run-audit'))
        self.assertFalse(self.invocations)
        with redirect_stdout(io.StringIO()), self.assertRaisesRegex(ValueError, 'pilot changed'):
            panel.run(self.args('--run-audit', '--games', '2'))
        self.assertTrue(all('--run-audit' in cmd for cmd in self.invocations))

    def test_unprofiled_legacy_panel_keeps_its_original_metadata(self):
        self.profiles[self.net] = None
        args = self.args('--games', '2', '--selective')
        with redirect_stdout(io.StringIO()):
            self.assertEqual(panel.run(args), 0)
        plan = json.loads((args.directory / 'plan.json').read_text())
        report = json.loads((args.directory / 'report.json').read_text())
        self.assertNotIn('profiles', plan)
        self.assertNotIn('profiles', report['settings'])
        self.assertNotIn('--compact', plan['common'])


if __name__ == '__main__':
    unittest.main()
