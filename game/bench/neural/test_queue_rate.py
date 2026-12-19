"""CPU recovery of paired Scratch forks using the real AdamW/receipt path."""
from contextlib import redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_queue
import native
import queue_pack
import queue_rate
import queue_heads
import queue_focus
import queue_links
import queue_robust
import queue_native
import test_queue_catalogue
import test_uncertainty
from test_belief_loss import SPEC


class RateTest(unittest.TestCase):
    play = test_queue_catalogue.CatalogueTest.play
    evaluate = staticmethod(test_queue_catalogue.CatalogueTest.evaluate)

    def setUp(self):
        self.enterContext(patch.object(sys, 'path', sys.path.copy()))
        test_queue_catalogue.CatalogueTest.setUp(self)
        # Exercise the current CPU fixtures even after future native revisions.
        self.shim = queue_rate
        self.args[self.args.index('--catalogue')] = '--rate'
        past = native.Policy(SPEC, width=16, depth=2, mechanics=True)
        native.save(Path('scratch.pt'), past, native.native_optimizer(past, .001), 0, teacher_free=True)

    def command(self, argv, stdout, **kwargs):
        self.assertEqual(Path(argv[3]).name, Path(self.shim.__file__).name)
        buf = StringIO()
        try:
            with redirect_stdout(buf):
                self.shim.main(argv[4:])
        finally:
            stdout.write(buf.getvalue().encode())

    def test_interrupted_higher_arm_resumes_exactly_with_rate_diagnostics(self):
        self.recover('higher', {'control': {'lr': 3e-6}, 'higher': {'lr': 1e-5}}, 17)

    def test_padded_overlapping_replication_resumes_exactly(self):
        self.args.extend(['--training-seed', '211', '--overlap-credit', '--catalogue-padding'])
        self.recover('higher', {'control': {'lr': 3e-6}, 'higher': {'lr': 1e-5}}, 211)
        for name in ('control', 'higher'):
            saved = queue_native.read(self.out / name / 'args.json')
            self.assertTrue(saved['overlap_credit'] and saved['catalogue_padding'])

    def test_attention_arm_restores_both_optimizer_groups_and_paired_seed(self):
        self.shim = queue_heads
        self.args[self.args.index('--rate')] = '--heads'
        self.args.extend(['--training-seed', '71'])
        self.recover('attention', {'control': {}, 'attention': {'action_attention_lr': 3e-4}}, 71)

    def test_bounded_actor_pair_survives_recovery_and_order_reversal(self):
        self.shim = queue_robust
        self.args.remove('--run-history')
        i = self.args.index('--rate')
        self.args[i:i+2] = ['--bounded-order', 'control-first']
        self.args.extend(['--training-seed', '283', '--current-links', '--overlap-credit', '--catalogue-padding'])
        self.recover('bounded', {'control': {}, 'bounded': {'robust_actor': True}}, 283)
        report = queue_native.read(self.out / 'study.json')
        self.assertEqual(report['comparisons'][-1]['before'], 'control')
        self.assertTrue(queue_native.read(self.out / 'bounded' / 'args.json')['robust_actor'])
        self.out.rename('plain')
        self.args[i+1] = 'bounded-first'
        self.shim.main([str(self.script), *self.args])
        other = queue_native.read(self.out / 'study.json')
        self.assertEqual(list(other['treatments']), ['bounded', 'control'])
        self.assertEqual(other['checkpoints'], report['checkpoints'])
        self.assertEqual(other['comparisons'][-1], report['comparisons'][-1])

    def recover_focus(self, first, second):
        self.shim = queue_focus
        self.args.remove('--run-history')
        i = self.args.index('--rate')
        self.args[i:i+2] = ['--decision-critic-order', first + '-first']
        self.args.extend(['--training-seed', '353', '--current-links', '--overlap-credit', '--catalogue-padding'])
        # The focused worker requests the full pre-action menu for both seats.
        with patch('arena.play', side_effect=test_uncertainty.TrialTests.play.__get__(self)):
            self.recover(second, {'control': {}, 'focused': {'decision_critic': True}}, 353, first=first)
        study = queue_native.read(self.out / 'study.json')
        self.assertEqual(list(study['treatments']), [first, second])
        self.assertEqual(study['comparisons'][-1], dict(before='control', treatment='focused', rows=[]))
        self.assertNotEqual(study['checkpoints']['control'], study['checkpoints']['focused'])
        self.assertTrue(queue_native.read(self.out / 'focused' / 'args.json')['decision_critic'])
        self.assertNotIn('decision_critic', queue_native.read(self.out / 'control' / 'args.json'))

    def test_interrupted_focused_critic_retains_audited_weights(self):
        self.recover_focus('control', 'focused')

    def test_interrupted_control_after_focused_critic_preserves_order(self):
        self.recover_focus('focused', 'control')

    def test_link_pair_survives_partial_recovery_and_reversed_order(self):
        self.shim = queue_links
        self.args.remove('--run-history')
        i = self.args.index('--rate')
        self.args[i:i+2] = ['--link-order', 'current-first']
        self.args.extend(['--training-seed', '277', '--overlap-credit', '--catalogue-padding'])
        self.enterContext(patch.multiple(self.shim, TRIAL=queue_native.digest(self.script),
                                         WORKER=queue_native.digest(self.script.with_name('native.py'))))

        def run():
            self.shim.main([str(self.script), *self.args])

        write = queue_native.receipt

        def stop(file, data):
            write(file, data)
            if file.parent.name == 'access' and file.name == '0000.ready.json':
                raise InterruptedError()

        with patch.object(queue_native, 'receipt', side_effect=stop), self.assertRaises(InterruptedError):
            run()
        self.assertEqual(len(self.seen), 3)
        Path('reports').mkdir()
        Path('reports/example.log').write_text('interrupted')
        job = dict(name='example', args=[self.script.as_posix(), *self.args], outputs=[str(self.out)])
        self.assertEqual(cloud_queue.harness_for(job), 'queue_links.py')
        self.assertEqual(queue_pack.snapshot(job, False, 0)['count'], 3)
        self.out.rename('interrupted')
        with tarfile.open('snapshot.tar.gz') as tar:
            tar.extractall(filter='data')
        self.panels.reset_mock()
        run()
        self.assertEqual(len(self.seen), 4)
        self.assertEqual([(p.args[1], p.args[3]) for p in self.panels.call_args_list],
                         [('full', 'full'), ('current-before', 'v9-pass'), ('access-before', 'v8-pass'),
                          ('current-after', 'v9-pass'), ('access-after', 'v8-pass')])
        report = queue_native.read(self.out / 'study.json')
        self.assertEqual(len(report['comparisons']), 8)
        for arm in ('access', 'current'):
            saved = queue_native.read(self.out / arm / 'args.json')
            self.assertTrue(saved['access_links'])
            self.assertEqual(saved.get('current_links', False), arm == 'current')
            self.assertEqual(report['performance'][arm]['timing_segments'], 1 if arm == 'current' else 2)
        self.out.rename('resumed')
        self.args[i+1] = 'access-first'
        run()
        plain = queue_native.read(self.out / 'study.json')
        self.assertEqual(plain['order'], ['access', 'current'])
        self.assertEqual(report['checkpoints'], plain['checkpoints'])

    def recover(self, arm, treatments, seed, *, first='control'):
        self.enterContext(patch.multiple(self.shim, TRIAL=queue_native.digest(self.script),
                                         WORKER=queue_native.digest(self.script.with_name('native.py'))))

        def run():
            self.shim.main([str(self.script), *self.args])

        write = queue_native.receipt

        def stop(file, data):
            write(file, data)
            if file.parent.name == arm and file.name == '0000.ready.json':
                raise InterruptedError()

        with patch.object(queue_native, 'receipt', side_effect=stop), self.assertRaises(InterruptedError):
            run()
        self.assertEqual(len(self.seen), 3)
        Path('reports').mkdir()
        Path('reports/example.log').write_text('interrupted')
        job = dict(name='example', args=[self.script.as_posix(), *self.args], outputs=[str(self.out)])
        self.assertEqual(cloud_queue.harness_for(job), Path(self.shim.__file__).name)
        self.assertEqual(queue_pack.snapshot(job, False, 0)['count'], 3)
        self.out.rename('old')
        with tarfile.open('snapshot.tar.gz') as tar:
            tar.extractall(filter='data')
        self.assertFalse((self.out / 'full').exists())
        self.panels.reset_mock()
        run()
        self.assertEqual(len(self.seen), 4)
        self.assertEqual([p.args[1] for p in self.panels.call_args_list],
                         ['full', 'direct', first + '-after', arm + '-after'])
        study = queue_native.read(self.out / 'study.json')
        self.assertEqual(study['treatments'], treatments)
        self.assertEqual(len(study['comparisons']), 6)
        for name, segments in [(first, 1), (arm, 2)]:
            result = study['performance'][name]
            self.assertEqual(result['timing_segments'], segments)
            self.assertEqual([r['iteration'] for r in result['epoch2']], [0, 1])
            self.assertTrue(queue_native.read(self.out / name / 'args.json')['persistent_audit'])
            self.assertEqual(queue_native.read(self.out / name / 'args.json')['seed'], seed)
        self.assertNotIn('catalogue', queue_native.read(self.out / 'experiment.json')['arguments'])
        self.out.rename('resumed')
        run()
        plain = queue_native.read(self.out / 'study.json')
        self.assertEqual(plain['checkpoints'], study['checkpoints'])
        self.assertEqual(plain['performance'][arm]['epoch2'], study['performance'][arm]['epoch2'])

    def test_rejects_other_snapshots_before_import(self):
        Path('native_trial.py').write_bytes(self.script.read_bytes())
        Path('native.py').write_bytes(b'different')
        with self.assertRaisesRegex(ValueError, 'Unknown'):
            queue_rate.main(['native_trial.py', *self.args])
        Path('native.py').write_bytes(self.script.with_name('native.py').read_bytes())
        Path('native_trial.py').write_bytes(b'different')
        with self.assertRaisesRegex(ValueError, 'Unknown'):
            queue_rate.main(['--arm', '0', 'native.py'])


class PayloadTest(unittest.TestCase):
    def test_rate_adds_only_its_own_dependencies(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            bundle = root / 'inputs.tar.gz'
            bundle.write_bytes(b'test')

            def payload(mode):
                script = '.neural/example-source/bench/neural/native_trial.py'
                job = dict(name='example', args=[script, '.neural/example', mode, 'scratch'],
                           outputs=['.neural/example'])
                plan = dict(version=1, jobs=[job], image=cloud_queue.IMAGE, inputs=queue_native.digest(bundle))
                (root/'jobs.json').write_text(json.dumps(plan))
                return [p.name for p in cloud_queue.plan_inputs(root)[2]]

            old = ['inputs.tar.gz', 'jobs.json', 'queue_pack.py', 'queue_native.py']
            self.assertEqual(payload('--reuse'), old)
            self.assertEqual(payload('--catalogue'), [*old, 'queue_catalogue.py'])
            self.assertEqual(payload('--rate'), [*old, 'queue_catalogue.py', 'queue_rate.py'])
            self.assertEqual(payload('--bounded-order'), [*old, 'queue_catalogue.py', 'queue_robust.py'])
            self.assertEqual(payload('--decision-critic-order'), [*old, 'queue_catalogue.py', 'queue_focus.py'])
            self.assertEqual(payload('--link-order'), [*old, 'queue_catalogue.py', 'queue_links.py'])
            self.assertEqual(payload('--run-order'), [*old, 'queue_catalogue.py', 'queue_structured.py'])
            self.assertEqual(payload('--heads'), [*old, 'queue_catalogue.py', 'queue_heads.py'])
