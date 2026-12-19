"""E367 orchestration with synthetic audited seats and the actual CPU PPO worker."""
from contextlib import redirect_stderr
from io import StringIO
import json
from pathlib import Path
import sys
import tarfile
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_trial as trial
import queue_horizon as harness
import queue_native as queue
import queue_pack
import test_queue_rate as fixture


class HorizonTrial(unittest.TestCase):
    play = fixture.RateTest.play
    evaluate = staticmethod(fixture.RateTest.evaluate)
    command = fixture.RateTest.command

    def setUp(self):
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled(),
                        warn_only=torch.is_deterministic_algorithms_warn_only_enabled())
        fixture.RateTest.setUp(self)
        self.shim = harness
        self.args.remove('--run-history')
        i = self.args.index('--rate')
        self.args[i:i+2] = ['--horizon-order', 'control-first']
        self.args.extend(['--smoke', '--training-seed', '431', '--current-links', '--overlap-credit',
                          '--catalogue-padding', '--packed-rollout', '--defer-hashes', '--control-cache', 'cache'])
        # Use local source bytes, including platform-specific line endings.
        pins = {k: queue.digest(self.script.with_name(k)) for k in harness.SCRIPTS}
        self.enterContext(patch.object(harness, 'SCRIPTS', pins))
        self.transfer = Mock(side_effect=trial.transfer)
        self.enterContext(patch.dict(sys.modules, horizon_inputs=SimpleNamespace(transfer=self.transfer)))
        schedule = json.loads(trial.subprocess.check_output.return_value)
        for spec in schedule['rounds']:
            spec.update(games=432, pairs=spec['pairs'] * 216)
        trial.subprocess.check_output.return_value = json.dumps(schedule).encode()

    def launch(self):
        harness.main([str(self.script), *self.args])
        return queue.read(self.out/'study.json')

    def test_only_queued_teacher_free_recipe(self):
        smoke = trial.arguments(self.args)
        with self.assertRaisesRegex(ValueError, 'queue_horizon'):
            trial.run(smoke)
        args = self.args.copy()
        args.remove('--smoke')
        args[args.index('--iterations')+1] = '16'
        self.assertEqual(trial.trial_lanes(trial.arguments(args)), ('scratch',))
        for extra in (['--imitation', 'other'], ['--iterations', '8'], ['--smoke'], ['--sample-order', 'control-first'],
                      ['--boost-order', 'boost-first'], ['--split-cohorts']):
            with self.subTest(extra=extra), redirect_stderr(StringIO()), self.assertRaises(SystemExit):
                trial.arguments([*args, *extra])
        for flag in ('--current-links', '--overlap-credit', '--catalogue-padding', '--persistent-audit',
                     '--packed-rollout', '--defer-hashes'):
            with self.subTest(flag=flag), redirect_stderr(StringIO()), self.assertRaises(SystemExit):
                trial.arguments([arg for arg in args if arg != flag])
        with patch.dict(harness.SCRIPTS, {'native_trial.py': '0'*64}), self.assertRaisesRegex(ValueError, 'module'):
            self.launch()
        self.assertFalse(self.out.exists())

    def test_resume_second_arm_and_reverse_all_three(self):
        write = queue.receipt

        def stop(path, row):
            write(path, row)
            if path.name == '0000.ready.json' and path.parent.name == 'longer':
                raise InterruptedError()

        with patch.object(queue, 'receipt', side_effect=stop), self.assertRaises(InterruptedError):
            self.launch()
        self.assertFalse(trial._HORIZON_QUEUE)
        self.assertEqual(len(self.seen), 3)
        self.transfer.assert_called_once()
        Path('reports').mkdir()
        Path('reports/example.log').write_text('test')
        job = dict(name='example', args=[self.script.as_posix(), *self.args], outputs=[str(self.out)])
        self.assertEqual(queue_pack.snapshot(job, False, 0)['count'], 3)
        self.out.rename('partial')
        with tarfile.open('snapshot.tar.gz') as archive:
            archive.extractall(filter='data')
        self.panels.reset_mock()
        resumed = self.launch()
        self.assertEqual(len(self.seen), 6)
        self.assertEqual(resumed['performance']['longer']['timing_segments'], 2)
        self.out.rename('resumed')
        self.args[self.args.index('control-first')] = 'scaled-first'
        reverse = self.launch()
        self.assertEqual(self.transfer.call_count, 3)
        self.assertEqual(resumed['checkpoints'], reverse['checkpoints'])
        for study, names, start in [(resumed, list(harness.ARMS), 0), (reverse, list(reversed(harness.ARMS)), 8)]:
            self.assertEqual(list(study['treatments']), names)
            self.assertEqual(study['treatments'], {'control': {'runner_critic': [.95, 1.]},
                                                   'longer': {'runner_critic': [.98, 1.]},
                                                   'scaled': {'runner_critic': [.98, .66]}})
            pairs = [('full', 'direct')] + [(k, arm) for arm in names for k in ('full', 'direct')]
            pairs += [('control', 'longer'), ('control', 'scaled'), ('longer', 'scaled')]
            self.assertEqual([(r['before'], r['treatment']) for r in study['comparisons']], pairs)
            calls = self.panels.call_args_list[start:start+8]
            self.assertEqual([c.args[1] for c in calls], ['full', 'direct'] +
                             [name + suffix for suffix in ('-after', '-mid') for name in names])
            self.assertEqual([c.args[2].name for c in calls[-3:]], ['0000.pt']*3)
        for arm in harness.ARMS:
            saved = queue.read(self.out / arm / 'args.json')
            self.assertTrue(saved['ppo_no_prefill'] and saved['persistent_audit'] and saved['overlap_credit'])
            self.assertEqual((saved['lr'], saved['epochs']), (3e-6, 2))
            self.assertEqual(resumed['performance'][arm]['epoch2'], reverse['performance'][arm]['epoch2'])

    def test_reject_mismatched_actor_credit_and_target_counts(self):
        write = queue.receipt
        self.panels.side_effect = None
        for fault, reason in (('actor', 'PPO input'), ('horizon', 'horizon evidence'), ('count', 'population')):
            def corrupt(path, row):
                if path.name == '0000.ready.json' and path.parent.name == 'longer':
                    update = next(r for r in row['log'] if 'iteration' in r)
                    if fault == 'actor':
                        update['baseline_behavior_sha256'] = '0'*64
                    elif fault == 'horizon':
                        update['runner_critic']['weight'] = .66
                    else:
                        update['runner_critic']['changed'] = 0
                    write(path, row)
                    raise InterruptedError()
                write(path, row)

            # Replay the committed log after interruption, exercising the same
            # validation used for both live and recovered worker output.
            with self.subTest(fault=fault):
                with patch.object(queue, 'receipt', side_effect=corrupt), self.assertRaises(InterruptedError):
                    self.launch()
                with self.assertRaisesRegex(ValueError, reason):
                    self.launch()
                self.assertFalse((self.out/'study.json').exists())
                self.out.rename(fault+'-rejected')


if __name__ == '__main__':
    unittest.main()
