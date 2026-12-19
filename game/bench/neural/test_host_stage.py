"""CPU checks of the E348 resident and a private in-memory worker specialization."""
from contextlib import redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import time
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import duplex_worker
import host_stage
import native
import native_audit
import queue_native
from resident import Resident
from test_belief_loss import SPEC, seat
import test_duplex_worker
import test_queue_native


class HostStage(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory()))
        self.seats = [seat(0, False), seat(1, False)]
        self.gate = duplex_worker._Gate(self.root, 0, [0, 0], False, time.monotonic()+10, None)
        self.gate.event('rollout')
        self.gate.event('collected')

    def test_complete_layout_and_repeated_tails(self):
        ref = Resident(self.seats, SPEC, 3, 'cpu', beliefs=False)
        alt = host_stage.prepare(Resident, self.gate, self.seats, SPEC, 3, 'cpu', beliefs=False)
        self.assertEqual(self.gate.step, 3)
        self.assertIs(alt.sequences, self.seats)
        self.assertEqual(alt.__dict__.keys(), ref.__dict__.keys())
        for key, value in vars(ref).items():
            actual = getattr(alt, key)
            if torch.is_tensor(value):
                torch.testing.assert_close(actual, value, rtol=0, atol=0, check_stride=True)
            else:
                self.assertEqual(actual, value)
        blocks = [(self.seats[1], 3), (self.seats[0], 0), (self.seats[0], 3)]
        torch.testing.assert_close(alt.gather(blocks, 3, False), ref.gather(blocks, 3, False),
                                   rtol=0, atol=0, check_stride=True)

    def test_invalid_credit_and_refused_gate_do_not_upload(self):
        def stage():
            return host_stage.prepare(Resident, self.gate, self.seats, SPEC, 3, 'cpu', beliefs=False)

        with patch.object(self.seats[0], 'returns', None), self.assertRaisesRegex(ValueError, 'credit'):
            stage()
        self.assertEqual(self.gate.step, 2)
        # The original CPU constructor produces its last (validity) tensor
        # before calling the barrier. A timeout must preclude all later copies.
        copies = []
        transfer = torch.Tensor.to

        def observed(tensor, device):
            copies.append((tensor.dtype, device.type))
            return transfer(tensor, device)

        def refused(phase):
            self.assertEqual(phase, 'learning')
            self.assertEqual(copies[-1], (torch.bool, 'cpu'))
            raise TimeoutError()

        with (patch.object(torch.Tensor, 'to', observed), patch.object(self.gate, 'event', refused),
              self.assertRaises(TimeoutError)):
            stage()
        self.assertEqual(len(copies), 8)
        self.assertTrue(all(device == 'cpu' for _, device in copies))
        self.assertFalse((self.root/'saved-0').exists())

    def test_private_worker_orders_audit_credit_and_upload_and_matches_adam(self):
        data = Path(duplex_worker.__file__).read_bytes()
        with self.assertRaises(ValueError):
            host_stage.inject(data + b' ')
        worker = dict(__name__='host_worker', __file__=duplex_worker.__file__)
        exec(compile(host_stage.inject(data), '<private worker>', 'exec'), worker)
        fixture = test_queue_native.QueueNativeTest()
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        self.enterContext(patch.object(sys, 'path', sys.path.copy()))
        self.enterContext(redirect_stdout(StringIO()))
        audit = self.enterContext(patch.object(native_audit, 'StreamAudit'))
        events = []

        def finish(*args, **kwargs):
            events.append('verified')
            return [dict(deal=i, winner='corp', steps=10, passes=0, digest='a'*64) for i in range(2)]

        audit.return_value.__enter__.return_value.finish.side_effect = finish
        commands = test_duplex_worker.commands(fixture.root)
        plain = Path(commands[0][1])
        workload = queue_native.read(fixture.root/'workload.json')
        Path(commands[0][0]).write_text(json.dumps(dict(rounds=workload['rounds'][:2])))

        def run(child, name):
            folder = self.root / name
            folder.mkdir()
            info = dict(commands=commands, script=native.__file__, smoke=True, starts=[0, 0], rounds=2,
                        start=time.monotonic(), serial=False, deadline=time.monotonic()+15)
            (folder/'run.json').write_text(json.dumps(info))
            for signal in ('checked-1', 'collected-1', 'saved-1'):
                (folder/signal).touch()
            child(folder, 0)

        run(duplex_worker._child, 'original')
        baseline = plain.rename(fixture.root/'original')
        events.clear()
        prepare = host_stage.prepare

        def record(stage, gate, seqs, *args, **kwargs):
            self.assertTrue(all(s.returns is not None and s.advantages is not None for s in seqs))
            self.assertEqual(gate.step, 2)
            events.append('credited')
            result = prepare(stage, gate, seqs, *args, **kwargs)
            self.assertEqual(gate.step, 3)
            events.append('staged')
            return result

        with patch.object(host_stage, 'prepare', record):
            run(worker['_child'], 'candidate')
        self.assertEqual(events, ['verified', 'credited', 'staged'] * 2)
        self.assertEqual(fixture.seen[:2], fixture.seen[2:])
        for i in range(2):
            a, b = (queue_native.read(folder/f'{i:04d}.ready.json') for folder in (baseline, plain))
            for key in ('.pt', '.json', '.choices.json', 'args.json'):
                self.assertEqual(a['files'][key], b['files'][key])
            self.assertEqual(a['shuffle'], b['shuffle'])
            self.assertEqual([r['ppo'] for r in a['log'] if 'ppo' in r],
                             [r['ppo'] for r in b['log'] if 'ppo' in r])


if __name__ == '__main__':
    unittest.main()
