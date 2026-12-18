"""CPU recovery across a four-arm trial, including byte-identical AdamW checkpoints."""
from contextlib import redirect_stdout
from io import StringIO
import json
import os
from pathlib import Path
import sys
import tarfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
import native_audit
import native_trial as trial
import queue_catalogue as harness
import queue_native as queue
import queue_pack
from test_belief_loss import SPEC
import test_queue_native


class CatalogueTest(unittest.TestCase):
    # Same real synthetic PPO, AdamW and independent CPU random draws as
    # the legacy recovery test, but drive native_trial's four subprocesses.
    play = test_queue_native.QueueNativeTest.play

    def setUp(self):
        test_queue_native.QueueNativeTest.setUp(self)
        self.addCleanup(os.chdir, Path.cwd())
        os.chdir(self.root)
        self.out = Path('.neural/example')
        self.script = Path(trial.__file__)
        parent = native.Policy(SPEC, width=16, depth=2, mechanics=True)
        native.save(Path('full.pt'), parent, native.native_optimizer(parent, .001), 0, teacher_free=True)
        self.args = [str(self.out), '--catalogue', 'scratch', '--scratch', 'full.pt', '--past', 'scratch.pt',
                     '--exe', 'experiment.json', '--seed', 'trial', '--deals', 'panel', '--workers', '1',
                     '--persistent-audit', '--run-history', '--slots', '2', '--iterations', '2', '--device', 'cpu']
        pair = [dict(identity=c, cards={SPEC['cardIds'][2]: 1}) for c in SPEC['cardIds'][:2]]
        schedule = dict(rounds=[dict(seed=f'trial/{n}/0', games=2, parallel=2, pairs=[pair, pair]) for n in range(2)])
        self.enterContext(patch.object(trial, 'schema', return_value=SPEC))
        self.enterContext(patch.object(trial.subprocess, 'check_output', return_value=json.dumps(schedule).encode()))
        self.enterContext(patch.object(trial.subprocess, 'run', side_effect=self.command))
        audit = self.enterContext(patch.object(native_audit, 'StreamAudit'))
        audit.return_value.__enter__.return_value.finish.return_value = [
            dict(deal=i, winner='corp', steps=10, passes=0, digest='a'*64) for i in range(2)]
        self.panels = self.enterContext(patch.object(trial, 'evaluate_candidate', side_effect=self.evaluate))
        self.enterContext(patch.object(trial, 'contrast', return_value=[]))
        self.enterContext(redirect_stdout(StringIO()))

    @staticmethod
    def command(argv, stdout, **kwargs):
        # Replace only process launch (and simulator above), keeping the
        # actual native worker, saved weights, marker and comparison logic.
        buf = StringIO()
        try:
            with redirect_stdout(buf):
                harness.worker(Path(argv[6]), argv[7:], float(argv[5]))
        finally:
            stdout.write(buf.getvalue().encode())

    @staticmethod
    def evaluate(args, name, path, arm):
        folder = args.directory / name
        folder.mkdir()
        (folder / 'report.json').write_text('{}')

    def test_restarts_mid_mirror_and_rechecks_all_rounds_without_replaying_completed_training(self):
        def trial_run():
            harness.run(self.script, self.args)

        write = queue.receipt

        def stop(file, data):
            write(file, data)
            if file.parent.name == 'embedding-persistent':
                raise InterruptedError()

        with patch.object(queue, 'receipt', side_effect=stop), self.assertRaises(InterruptedError):
            trial_run()
        self.assertEqual(len(self.seen), 5)
        self.assertEqual(self.panels.call_count, 1)

        Path('reports').mkdir()
        Path('reports/example.log').write_text('test')
        job = dict(name='example', args=[self.script.as_posix()], outputs=[str(self.out)])
        stamp = queue_pack.snapshot(job, False, 0)
        self.assertEqual(stamp['count'], 5)
        self.out.rename('first-attempt')
        with tarfile.open('snapshot.tar.gz') as saved:
            saved.extractall(filter='data')
        self.assertFalse((self.out / 'control-after').exists())
        trial_run()
        self.assertEqual(len(self.seen), 8)
        self.assertEqual(self.panels.call_args_list[1].args[1], 'control-after')
        report = queue.read(self.out / 'study.json')
        self.assertEqual(report['matched_referee_rounds'], 2)
        for arm in harness.ARMS:
            self.assertEqual(report['performance'][arm]['timing_segments'],
                             2 if arm == 'embedding-persistent' else 1)
        with self.assertRaisesRegex(ValueError, 'Changed queued'):
            harness.run(self.script, [*self.args, '--threads', '2'])
        (self.out / 'control/0000.referee.json').write_text('{}')
        with self.assertRaisesRegex(ValueError, 'Inconsistent'):
            trial_run()
        self.assertEqual(len(self.seen), 8)
