"""CPU recovery of a Scratch rate arm using the real AdamW/receipt path."""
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
import queue_native
import test_queue_catalogue
from test_belief_loss import SPEC


class RateTest(unittest.TestCase):
    play = test_queue_catalogue.CatalogueTest.play
    evaluate = staticmethod(test_queue_catalogue.CatalogueTest.evaluate)

    def setUp(self):
        self.enterContext(patch.object(sys, 'path', sys.path.copy()))
        test_queue_catalogue.CatalogueTest.setUp(self)
        # Exercise the current CPU fixtures even after future native revisions.
        self.enterContext(patch.multiple(queue_rate, TRIAL=queue_native.digest(self.script),
                                         WORKER=queue_native.digest(self.script.with_name('native.py'))))
        self.args[self.args.index('--catalogue')] = '--rate'
        past = native.Policy(SPEC, width=16, depth=2, mechanics=True)
        native.save(Path('scratch.pt'), past, native.native_optimizer(past, .001), 0, teacher_free=True)

    def command(self, argv, stdout, **kwargs):
        self.assertEqual(Path(argv[3]).name, 'queue_rate.py')
        buf = StringIO()
        try:
            with redirect_stdout(buf):
                queue_rate.main(argv[4:])
        finally:
            stdout.write(buf.getvalue().encode())

    def test_interrupted_higher_arm_resumes_exactly_with_rate_diagnostics(self):
        def run():
            queue_rate.main([str(self.script), *self.args])

        write = queue_native.receipt

        def stop(file, data):
            write(file, data)
            if file.parent.name == 'higher' and file.name == '0000.ready.json':
                raise InterruptedError()

        with patch.object(queue_native, 'receipt', side_effect=stop), self.assertRaises(InterruptedError):
            run()
        self.assertEqual(len(self.seen), 3)
        Path('reports').mkdir()
        Path('reports/example.log').write_text('interrupted')
        job = dict(name='example', args=[self.script.as_posix(), *self.args], outputs=[str(self.out)])
        self.assertEqual(cloud_queue.harness_for(job), 'queue_rate.py')
        self.assertEqual(queue_pack.snapshot(job, False, 0)['count'], 3)
        self.out.rename('old')
        with tarfile.open('snapshot.tar.gz') as tar:
            tar.extractall(filter='data')
        self.assertFalse((self.out / 'full').exists())
        self.panels.reset_mock()
        run()
        self.assertEqual(len(self.seen), 4)
        self.assertEqual([p.args[1] for p in self.panels.call_args_list],
                         ['full', 'direct', 'control-after', 'higher-after'])
        study = queue_native.read(self.out / 'study.json')
        self.assertEqual(study['treatments'], {'control': {'lr': 3e-6}, 'higher': {'lr': 1e-5}})
        self.assertEqual(len(study['comparisons']), 6)
        for name, segments in [('control', 1), ('higher', 2)]:
            result = study['performance'][name]
            self.assertEqual(result['timing_segments'], segments)
            self.assertEqual([r['iteration'] for r in result['epoch2']], [0, 1])
            self.assertTrue(queue_native.read(self.out / name / 'args.json')['persistent_audit'])
        self.assertNotIn('catalogue', queue_native.read(self.out / 'experiment.json')['arguments'])
        self.out.rename('resumed')
        run()
        plain = queue_native.read(self.out / 'study.json')
        self.assertEqual(plain['checkpoints'], study['checkpoints'])
        self.assertEqual(plain['performance']['higher']['epoch2'], study['performance']['higher']['epoch2'])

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
