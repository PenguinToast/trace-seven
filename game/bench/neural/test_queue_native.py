"""CPU-only recovery test with real policy weights, shuffles and AdamW."""
from contextlib import redirect_stdout
import io
import json
from pathlib import Path
import runpy
import sys
from tempfile import TemporaryDirectory
import time
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
import queue_native as queue
from test_belief_loss import SPEC, seat


class QueueNativeTest(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory()))
        self.enterContext(torch.random.fork_rng(devices=[]))
        self.enterContext(patch('model.schema', return_value=SPEC))
        self.enterContext(patch('arena.play', side_effect=self.play))
        self.enterContext(patch('native_audit.audit_games', return_value=[
            dict(deal=i, winner='corp', steps=10, passes=0, digest='a'*64) for i in range(2)]))
        self.seen = []
        data = dict(rounds=[dict(seed=f'round-{n}', games=2, parallel=2, pairs=[[{}, {}], [{}, {}]])
                            for n in range(3)])
        (self.root/'workload.json').write_text(json.dumps(data))
        (self.root/'experiment.json').write_text('{}')
        net = native.Policy(dict(SPEC, profile=native.HISTORY_PROFILE+'-pass'), width=16, depth=2, mechanics=True)
        native.save(self.root/'scratch.pt', net, native.native_optimizer(net, .001), 0, teacher_free=True)

    def play(self, settings, jobs, networks, *, simulator, **kwargs):
        self.seen.append((settings['seed'], torch.rand(2).tolist()))
        paths = []
        for j in range(len(jobs)):
            for side in (0, 1):
                seq = seat(side, labels=False)
                seq.rows[0][9] += 2*j
                seq.rows[-1][3] = seq.result
                paths.append([(row, *history) for row, history in zip(seq.rows, seq.behavior, strict=True)])
        simulator.trace = [[0]*10 for _ in jobs]
        simulator.digests = ['a'*64]*len(jobs)
        return [dict(i=j, winner='corp', steps=10) for j in range(len(jobs))], paths

    def launch(self, name, *, baseline=False):
        argv = [str(self.root/'workload.json'), str(self.root/name), '--checkpoint', str(self.root/'scratch.pt'),
                '--iterations', '3', '--epochs', '2', '--audit-workers', '1', '--device', 'cpu', '--length', '3',
                '--batch', '6', '--resident', '--run-history', '--forced-passes']
        log = io.StringIO()
        with redirect_stdout(log):
            if baseline:
                with patch.object(sys, 'argv', [native.__file__, *argv]):
                    runpy.run_path(native.__file__, run_name='__main__')
            else:
                queue.worker(Path(native.__file__), argv, time.monotonic())
        return [json.loads(line) for line in log.getvalue().splitlines()]

    def test_interrupted_recovery_restores_rng_optimizer_and_reconstructs_the_log(self):
        baseline = self.launch('plain', baseline=True)
        saved = queue.receipt
        def interrupt(path, data):
            saved(path, data)
            raise InterruptedError()
        with patch.object(queue, 'receipt', side_effect=interrupt), self.assertRaises(InterruptedError):
            self.launch('resume')
        folder = self.root/'resume'
        (folder/'0001.disputed.json').write_text('interrupted write')
        resumed = self.launch('resume')
        self.assertEqual(self.seen[:3], self.seen[3:])
        self.assertFalse((folder/'0001.disputed.json').exists())
        for key in ('iteration', 'ppo'):
            self.assertEqual([r[key] for r in resumed if key in r], [r[key] for r in baseline if key in r])
        for n in range(3):
            states = [torch.load(self.root/name/f'{n:04d}.pt', map_location='cpu', weights_only=True)
                      for name in ('plain', 'resume')]
            torch.testing.assert_close(states[0]['model'], states[1]['model'], rtol=0, atol=0)
            torch.testing.assert_close(states[0]['optimizer']['state'], states[1]['optimizer']['state'],
                                       rtol=0, atol=0)
        self.assertEqual(self.launch('resume'), resumed)
        self.assertEqual(len(self.seen), 6)
        (folder/'0000.audit.json').write_text('{}')
        with self.assertRaisesRegex(ValueError, 'Inconsistent'):
            self.launch('resume')
