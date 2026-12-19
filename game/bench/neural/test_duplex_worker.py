"""CPU checks for one-collector, one-learner ordering and independent restore."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import redirect_stdout
import io
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import time
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import duplex_worker as duplex
import native
import native_audit
import queue_catalogue as harness
import queue_native as queue
import test_queue_native


def commands(root):
    return [[str(root/f'work-{i}.json'), str(root/f'lane{i}'), '--checkpoint', str(root/'scratch.pt'),
             '--device', 'cpu', '--epochs', '2', '--audit-workers', '1', '--iterations', '2',
             '--stream-audit', '--repair-mismatches', '--length', '3', '--batch', '6', '--resident',
             '--run-history', '--forced-passes', '--ppo-no-prefill', '--catalogue-padding',
             '--seed', str(433 + i)] for i in range(2)]


class DuplexTest(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory()))
        (self.root/'experiment.json').write_text('{}')
        self.commands = commands(self.root)

    def test_only_the_leading_child_can_be_one_ahead(self):
        def mark(slot, i):
            folder = self.root/f'lane{slot}'
            folder.mkdir(exist_ok=True)
            (folder/f'{i:04d}.ready.json').touch()

        for flag in ('--seed', '--checkpoint', '--device'):
            a, b = commands(self.root)
            b[b.index(flag)+1] = a[-1] if flag == '--seed' else 'different'
            with self.assertRaises(ValueError):
                duplex._plan([a, b], True)
        mark(1, 0)
        with self.assertRaisesRegex(ValueError, 'order'):
            duplex._plan(self.commands, True)
        mark(0, 0)
        mark(0, 1)
        self.assertEqual(duplex._plan(self.commands, True), ([2, 1], 2))
        mark(1, 2)
        with self.assertRaisesRegex(ValueError, 'Noncontiguous'):
            duplex._plan(self.commands, True)

    def test_recovery_skips_committed_phases_and_preserves_exclusion(self):
        start = time.monotonic()
        info = dict(starts=[1, 0], rounds=2, serial=False, start=start, unix_start=time.time())

        def train(slot):
            gate = duplex._Gate(self.root, slot, info['starts'], False, start+3, None)
            for _ in range(info['starts'][slot], 2):
                for phase in duplex.PHASES:
                    gate.event(phase)
            return dict(spawn=start, finished=time.monotonic(),
                        events=[json.loads(x) for x in gate.trace.read_bytes().splitlines()])

        with ThreadPoolExecutor(2) as pool:
            runs = list(pool.map(train, [0, 1]))
        a, b = runs[0]['events'], runs[1]['events']
        self.assertEqual([e['index'] for e in a], [2]*4)
        self.assertLessEqual(b[1]['clock'], a[0]['clock'])
        self.assertLessEqual(b[3]['clock'], a[2]['clock'])
        self.assertLessEqual(a[1]['clock'], b[4]['clock'])
        self.assertLessEqual(a[3]['clock'], b[6]['clock'])
        result = duplex._timing(info, runs, time.monotonic(), time.time())
        self.assertGreaterEqual(result['outside_s'], 0)
        self.assertAlmostEqual(result['seconds'], result['outside_s'] + result['rollout_s']
                               + result['learning_s'] - result['overlap_s'])

    def test_no_handoff_on_bad_phase_or_residual_learner_memory(self):
        cuda = Mock()
        cuda.get_device_properties.return_value.total_memory = 100
        cuda.memory_reserved.return_value = 26
        gate = duplex._Gate(self.root, 0, [0, 0], False, time.monotonic()+3, cuda)
        with self.assertRaisesRegex(ValueError, 'phase'):
            gate.event('learning')
        for phase in duplex.PHASES[:-1]:
            gate.event(phase)
        cuda.set_per_process_memory_fraction.assert_called_with(.66)
        cuda.memory_reserved.return_value = 27
        with self.assertRaisesRegex(ValueError, 'headroom'):
            gate.event('saved')
        cuda.set_per_process_memory_fraction.assert_called_with(.26)
        self.assertFalse((self.root/'saved-0').exists())

    def test_child_error_cancels_sibling_and_cleans_only_private_gates(self):
        child = self.root/'failure.py'
        child.write_text("import sys, time\nprint(sys.argv[1], flush=True)\n"
                         "if sys.argv[2]=='1': time.sleep(30)\nraise SystemExit(7)\n")
        with patch.object(duplex, '__file__', str(child)), self.assertRaisesRegex(RuntimeError, 'status 7'):
            duplex.run('native.py', self.commands, smoke=True, timeout=10)
        self.assertFalse(Path((self.root/'lane0.log').read_text().strip()).exists())
        self.assertTrue(child.is_file())

    def test_actual_adam_and_rollout_match_after_interrupted_receipt(self):
        fixture = test_queue_native.QueueNativeTest()
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        self.enterContext(patch.object(sys, 'path', sys.path.copy()))
        self.enterContext(redirect_stdout(io.StringIO()))
        audit = self.enterContext(patch.object(native_audit, 'StreamAudit'))
        audit.return_value.__enter__.return_value.finish.return_value = [
            dict(deal=i, winner='corp', steps=10, passes=0, digest='a'*64) for i in range(2)]
        argv = commands(fixture.root)
        data = queue.read(fixture.root/'workload.json')
        Path(argv[0][0]).write_text(json.dumps(dict(rounds=data['rounds'][:2])))
        plain = Path(argv[0][1])
        script = Path(native.__file__)
        harness.worker(script, argv[0], time.monotonic())
        plain.rename(fixture.root/'baseline')

        def launch(folder, starts):
            folder.mkdir()
            info = dict(commands=argv, smoke=True, script=str(script), starts=starts, rounds=2,
                        start=time.monotonic(), deadline=time.monotonic()+10, serial=False)
            (folder/'run.json').write_text(json.dumps(info))
            (folder/'checked-1').touch()
            if starts[0]:
                for tag in ('collected-1', 'saved-1'):
                    (folder/tag).touch()
            duplex._child(folder, 0)

        receipt = queue.receipt

        def stop(path, row):
            receipt(path, row)
            raise InterruptedError()

        with patch.object(queue, 'receipt', side_effect=stop), self.assertRaises(InterruptedError):
            launch(self.root/'failed', [0, 0])
        self.assertFalse((self.root/'failed/saved-0').exists())
        launch(self.root/'new', [1, 0])
        self.assertTrue((self.root/'new/saved-2').is_file())
        self.assertEqual(fixture.seen[:2], fixture.seen[2:])
        for i in range(2):
            expected = queue.read(fixture.root/f'baseline/{i:04d}.ready.json')
            actual = queue.read(plain/f'{i:04d}.ready.json')
            self.assertEqual(expected['files']['.pt'], actual['files']['.pt'])
            self.assertEqual(expected['shuffle'], actual['shuffle'])
            self.assertEqual([r['ppo'] for r in expected['log'] if 'ppo' in r],
                             [r['ppo'] for r in actual['log'] if 'ppo' in r])
        (plain/'0000.audit.json').write_text('{}')
        with self.assertRaisesRegex(ValueError, 'Inconsistent'):
            launch(self.root/'invalid', [2, 1])
        self.assertFalse((self.root/'invalid/checked-0').exists())
