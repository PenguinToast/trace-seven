"""Run the challenger and control paths with synthetic outcomes and no model inference."""
from contextlib import redirect_stdout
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
import train
from curve import compare_panels
from scorecard import evaluate
from test_scorecard import fixtures


class RunnerDestinationsTest(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.net, self.past = self.root / 'challenger', self.root / 'past'
        self.net.write_bytes(b'challenger')
        self.past.write_bytes(b'past')
        self.profile = 'manual-compact-8-pass'
        self.calls = []
        self.enterContext(patch('model.checkpoint_profile', lambda f: self.profile if f == self.net else None))
        self.enterContext(patch('model.checkpoint_version', return_value=2))
        self.enterContext(patch('train.checkpoint_profile', lambda f: self.profile))
        self.enterContext(patch('train.reference_hash', return_value='a' * 64))
        self.enterContext(patch('controls.runtime_identity', return_value='test'))
        self.enterContext(patch('train.main', self.run_eval))
        self.enterContext(patch('train.play', self.play))
        self.enterContext(redirect_stdout(io.StringIO()))

    def run_eval(self, args, eval_pool):
        args.version = 2
        spec = train.evaluation_schema(args, dict(version=2))
        networks = dict(net=SimpleNamespace(spec=spec))
        if args.past:
            networks['past'] = SimpleNamespace(device=SimpleNamespace(type='cpu'),
                                               parameters=lambda: iter([SimpleNamespace(dtype='fp32')]))
        train.compare(networks, args, train.fingerprints(args), pool=eval_pool)

    def play(self, config, group, networks, sample, pool):
        live = {'net' in (j['corp'], j['runner']) for j in group}
        self.assertEqual(len(live), 1)
        self.calls.append((live.pop(), {k: config[k] for k in ('runnerDestinations', 'currentLinks') if k in config}))
        return [dict(i=i, winner='runner', reason='points', steps=9, corp='corp', runner='runner',
                     lists=[f'{job["index"]:016x}', 'a'*16],
                     schedule=[f'dev-corp-{job["index"]+1}-a', 'dev-runner-1-b'])
                for i, job in enumerate(group)], None

    def args(self, name, *extra):
        return panel.arguments([str(self.root / name), '--checkpoint', str(self.net), '--past', str(self.past),
                                '--manual', '--compact', '--games', '2', '--deals', 'same', '--sample', *extra])

    def test_challenger_only_and_cached_controls_identical_in_both_profiles(self):
        for suffix in ('', '-pass'):
            self.profile = 'manual-compact-8' + suffix
            treatment = self.args('on' + suffix, '--runner-destinations', '--control-cache', str(self.root / self.profile))
            baseline = self.args('off' + suffix, '--control-cache', str(self.root / self.profile))
            self.calls.clear()
            self.assertEqual(panel.run(treatment), 0)
            self.assertEqual(self.calls, [(False, {}), (True, {'runnerDestinations': True})] * 4)
            self.calls.clear()
            self.assertEqual(panel.run(baseline), 0)
            self.assertEqual(self.calls, [(True, {})] * 4)
            paired = compare_panels(treatment.directory, baseline.directory)
            self.assertEqual(paired['treatment'], 'runner_destinations')
            self.assertIs(paired['before'], False)
            self.assertIs(paired['after'], True)
            self.calls.clear()
            links = self.args('links' + suffix, '--current-links', '--control-cache', str(self.root / self.profile))
            self.assertEqual(panel.run(links), 0)
            self.assertEqual(self.calls, [(True, {'currentLinks': True})] * 4)
            paired = compare_panels(links.directory, baseline.directory)
            self.assertEqual(paired['treatment'], 'current_links')
            self.assertIs(paired['before'], False)
            self.assertIs(paired['after'], True)
            with self.assertRaisesRegex(ValueError, 'Vary only'):
                compare_panels(links.directory, treatment.directory)
            with self.assertRaisesRegex(ValueError, 'Vary only'):
                compare_panels(links.directory, links.directory)
            for path in treatment.directory.glob('*.jsonl'):
                rows = [dict(json.loads(line), checkpoint='9'*64) for line in path.read_text().splitlines()]
                path.write_text(''.join(json.dumps(row)+'\n' for row in rows))
            with self.assertRaisesRegex(ValueError, 'Vary only'):
                compare_panels(treatment.directory, baseline.directory)

    def test_refuses_incompatible_panel_and_standalone_eval_before_play(self):
        for treatment in ('--runner-destinations', '--current-links'):
            self.reject_combinations(treatment)

    def reject_combinations(self, treatment):
        for extra in (('--pass-facts',), ('--run-audit',), ('--confirm',), ('--search', '2'), ('--selective',)):
            args = self.args('invalid', treatment, *extra)
            with self.subTest(extra=extra), self.assertRaises(ValueError):
                panel.run(args)
            self.assertFalse(args.directory.exists())
        self.assertFalse(self.calls)
        common = ['eval', treatment, '--checkpoint', str(self.net), '--manual', '--pool', 'dev']
        for flags in (['--compact'], ['--control-cache', 'cache'],
                      ['--compact', '--control-cache', 'cache', '--pass-facts'],
                      ['--compact', '--control-cache', 'cache', '--run-audit']):
            with self.subTest(flags=flags), self.assertRaises(ValueError):
                train.evaluation_schema(train.arguments(common + flags), dict(version=2))

    def test_current_links_requires_a_single_supported_compact_treatment(self):
        for profile, flags in [('manual-compact-7', []), (self.profile, ['--runner-destinations'])]:
            self.profile = profile
            args = self.args('invalid', '--current-links', *flags)
            with self.assertRaisesRegex(ValueError, 'isolated'):
                panel.run(args)
            self.assertFalse(args.directory.exists())
            with self.assertRaisesRegex(ValueError, 'isolated'):
                train.evaluation_schema(train.arguments(['eval', '--current-links', '--compact', '--manual',
                    '--checkpoint', str(self.net), '--pool', 'dev', '--control-cache', 'cache', *flags]),
                    dict(version=2))

    def test_treatment_metadata_must_be_uniform_and_verified(self):
        for key in ('runner_destinations', 'current_links'):
            rows = [dict(r, manual=True, profiles={'net': self.profile}, **{key: True})
                    for r in fixtures(2, cached=True)]
            for flags in (dict(pass_facts=True), {key: 1}, dict(split_controls=False),
                          dict(runner_destinations=True, current_links=True),
                          dict(profiles={'net': 'manual-compact-7-pass'}), dict(pool='confirm')):
                with self.subTest(flags=flags), self.assertRaises(ValueError):
                    evaluate(dict(row, **flags) for row in rows)
            del rows[-1][key]
            with self.assertRaisesRegex(ValueError, 'Mixed settings'):
                evaluate(rows)


if __name__ == '__main__':
    unittest.main()
