"""Exercise E383's real CPU optimizer, compact memory and restart boundary."""
from contextlib import redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
import native_audit
import native_trial
import queue_native as queue
import recent_worker
from test_belief_loss import SPEC
import test_native_resume


class RecentWorkerTest(unittest.TestCase):
    play = test_native_resume.NativeResumeTest.play

    def test_only_treatment_adds_memory_and_both_keep_deterministic_prefill(self):
        root = Path('.neural/test')
        def options(arm):
            return vars(native.arguments(recent_worker.command(root, arm, 709, Path('exe'), False)))
        ordinary = options('control')
        self.assertEqual(options('recent'), dict(ordinary, output=root/'recent', recent_seed=319))
        self.assertNotIn('recent_seed', ordinary)
        self.assertNotIn('ppo_no_prefill', ordinary)
        self.assertEqual((ordinary['iterations'], ordinary['epochs'], ordinary['parallel']), (32, 2, 384))
        for option in ('current_links', 'forced_passes', 'stream_audit', 'resumable', 'resident'):
            self.assertTrue(ordinary[option])

    def test_restart_preserves_history_optimizer_receipts_and_first_shared_inputs(self):
        root = Path(self.enterContext(TemporaryDirectory()))
        self.enterContext(torch.random.fork_rng(devices=[]))
        self.seen = []
        script = Path(native.__file__)
        self.enterContext(patch.dict(recent_worker.SCRIPTS, {'native.py': queue.digest(script)}))
        spec = dict(SPEC, profile='manual-compact-9-pass')
        self.enterContext(patch.object(native, 'manual_schema', return_value=spec))
        self.enterContext(patch.object(native, 'play', side_effect=self.play))
        stream = self.enterContext(patch.object(native_audit, 'StreamAudit'))
        stream.return_value.__enter__.return_value.finish.return_value = [
            dict(deal=i, winner='corp', steps=10, passes=0, digest='a'*64) for i in range(2)]
        (root/'experiment.json').write_text('{}')
        queue.receipt(root/'workload.json', dict(rounds=[
            dict(seed=f'seed/{i}/0', games=2, parallel=2, pairs=[[{}, {}], [{}, {}]]) for i in range(2)]))
        net = native.Policy(spec, width=16, depth=2, mechanics=True)
        native.save(root/'scratch.pt', net, native.native_optimizer(net, .001), 0,
                    teacher_free=True, profile=spec['profile'])

        def launch(arm='recent', seed=709):
            with redirect_stdout(StringIO()) as out:
                recent_worker.worker(script, recent_worker.command(root, arm, seed, Path('exe'), True))
            (root/(arm+'.log')).write_text(out.getvalue())
            return [json.loads(line) for line in out.getvalue().splitlines()]

        launch('control')
        folder = root/'recent'
        launch()
        native_trial.check_prefix(folder, root/'control', 1, identical_updates=False, standard_credit=True)
        original = queue.digest(folder/'0001.pt')
        folder.rename(root/'uninterrupted')
        receipt = queue.receipt

        def stop(path, data):
            receipt(path, data)
            raise InterruptedError()

        with patch.object(queue, 'receipt', side_effect=stop), self.assertRaises(InterruptedError):
            launch()
        (folder/'0001.referee.json').write_text('torn')
        before = [(p, p.read_bytes()) for p in folder.glob('0000.*')]
        before.append((folder/'args.json', (folder/'args.json').read_bytes()))
        with self.assertRaisesRegex(ValueError, 'Inconsistent'):
            launch(seed=719)
        resumed = launch()
        self.assertEqual(self.seen[2:4], self.seen[4:])
        self.assertEqual(original, queue.digest(folder/'0001.pt'))
        self.assertTrue(all(p.read_bytes() == b for p, b in before))
        self.assertFalse((folder/'0001.referee.json').exists())
        self.assertEqual(launch(), resumed)
        self.assertEqual(len(self.seen), 6)
        (folder/'args.json').write_text('{}')
        with self.assertRaisesRegex(ValueError, 'Inconsistent'):
            launch()


if __name__ == '__main__':
    unittest.main()
