"""Recovery of the paired actor-clock study with real CPU PPO and AdamW."""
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
import native_trial
import queue_native
import queue_pack
import queue_uncertainty as harness
import test_queue_catalogue
import test_uncertainty
from test_belief_loss import SPEC


class RecoveryTest(unittest.TestCase):
    play = test_uncertainty.TrialTests.play
    evaluate = staticmethod(test_queue_catalogue.CatalogueTest.evaluate)

    def setUp(self):
        self.enterContext(patch.object(sys, 'path', sys.path.copy()))
        test_queue_catalogue.CatalogueTest.setUp(self)
        # Keep the synthetic fixture usable after future worker revisions.
        self.enterContext(patch.multiple(harness, WORKER=queue_native.digest(self.script.with_name('native.py')),
                                         TRIAL=queue_native.digest(self.script)))
        self.args[0] = self.out.as_posix()
        self.args[self.args.index('--catalogue')] = '--uncertainty-gae'
        past = native.Policy(SPEC, width=16, depth=2, mechanics=True)
        native.save(Path('scratch.pt'), past, native.native_optimizer(past, .001), 0, teacher_free=False)

    def command(self, argv, stdout, **kwargs):
        self.assertEqual(Path(argv[3]).name, 'queue_uncertainty.py')
        buf = StringIO()
        try:
            with redirect_stdout(buf):
                harness.main(argv[4:])
        finally:
            stdout.write(buf.getvalue().encode())

    def recover(self):
        def run():
            harness.main([str(self.script), *self.args])

        write = queue_native.receipt

        def interrupt(path, data):
            write(path, data)
            if path.parent.name == 'uncertainty' and path.name == '0000.ready.json':
                raise InterruptedError()

        with patch.object(queue_native, 'receipt', side_effect=interrupt), self.assertRaises(InterruptedError):
            run()
        self.assertEqual(len(self.seen), 3)
        Path('reports').mkdir()
        Path('reports/clock.log').write_text('interrupted')
        job = dict(name='clock', args=[self.script.as_posix(), *self.args], outputs=[self.out.as_posix()])
        self.assertEqual(cloud_queue.harness_for(job), 'queue_uncertainty.py')
        self.assertEqual(queue_pack.snapshot(job, False, 0)['count'], 3)
        self.out.rename('first')
        with tarfile.open('snapshot.tar.gz') as tar:
            tar.extractall(filter='data')
        self.assertFalse((self.out / 'control-after').exists())
        self.panels.reset_mock()
        run()
        self.assertEqual(len(self.seen), 4)
        self.assertEqual([c.args[1] for c in self.panels.call_args_list], ['control-after', 'uncertainty-after'])
        study = queue_native.read(self.out / 'study.json')
        self.assertEqual(study['treatments'], {'control': {}, 'uncertainty': {'uncertainty_gae': True}})
        self.assertEqual(study['performance']['uncertainty']['timing_segments'], 2)
        self.assertNotIn('catalogue', queue_native.read(self.out / 'experiment.json')['arguments'])
        self.out.rename('resumed')
        run()
        for arm in ('control', 'uncertainty'):
            native_trial.check_prefix(Path('resumed') / arm, self.out / arm, 2, identical_updates=True)
        self.assertEqual(self.seen[:4], self.seen[4:])

    def test_scratch(self):
        self.recover()

    def test_imitation(self):
        self.args[self.args.index('--scratch')] = '--imitation'
        self.args[self.args.index('scratch')] = 'imitation'
        parent = native.Policy(SPEC, width=16, depth=2, mechanics=True)
        native.save(Path('full.pt'), parent, native.native_optimizer(parent, .001), 0, teacher_free=False)
        self.recover()

    def test_checks_both_pins_before_loading(self):
        Path('native_trial.py').write_bytes(self.script.read_bytes())
        Path('native.py').write_bytes(b'drift')
        with self.assertRaisesRegex(ValueError, 'Unknown'):
            harness.main(['native_trial.py', *self.args])
        Path('native.py').write_bytes(self.script.with_name('native.py').read_bytes())
        Path('native_trial.py').write_bytes(b'drift')
        with self.assertRaisesRegex(ValueError, 'Unknown'):
            harness.main(['--arm', '0', 'native.py'])


class PayloadTest(unittest.TestCase):
    def test_payload_is_selective(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            bundle = root / 'inputs.tar.gz'
            bundle.write_bytes(b'fixture')
            job = dict(name='clock', args=['.neural/clock-source/bench/neural/native_trial.py',
                                         '.neural/clock', '--uncertainty-gae', 'imitation'],
                       outputs=['.neural/clock'])
            plan = dict(version=1, jobs=[job], image=cloud_queue.IMAGE, inputs=queue_native.digest(bundle))
            (root / 'jobs.json').write_text(json.dumps(plan))
            self.assertEqual([p.name for p in cloud_queue.plan_inputs(root)[2]],
                             ['inputs.tar.gz', 'jobs.json', 'queue_pack.py', 'queue_native.py',
                              'queue_catalogue.py', 'queue_uncertainty.py'])
            with self.assertRaisesRegex(ValueError, 'training directory'):
                cloud_queue.harness_for(dict(job, outputs=['.neural/other']))
