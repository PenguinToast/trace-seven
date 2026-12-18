"""The overlap is scheduling only. Keep every population and cache command."""
from contextlib import redirect_stdout
import io
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import panel
import test_panel


class PanelOverlapTest(unittest.TestCase):
    def setUp(self):
        # Use the same paired synthetic results as the ordinary panel lock.
        self.fixture = test_panel.PanelTest()
        self.fixture.setUp()
        self.addCleanup(self.fixture.doCleanups)
        self.enterContext(redirect_stdout(io.StringIO()))

    def args(self, *flags):
        return self.fixture.args('--manual', '--compact', '--binary', '--sample', '--games', '2',
                                 '--workers', '2', '--parallel', '3', '--deals', 'shared-dev', *flags)

    def test_identical_commands_and_rows_across_isolated_schedules(self):
        serial = self.args('--deterministic')
        self.assertEqual(panel.run(serial), 0)
        commands = self.fixture.invocations.copy()
        self.fixture.invocations.clear()
        parallel = self.args('--deterministic', '--overlap-past')
        parallel.directory = serial.directory.parent / 'overlap'

        def launch(worker, cmd, log):
            self.assertEqual(self.fixture.invocations, [])
            self.assertIs(worker, panel._past_worker)
            self.assertEqual(log, parallel.directory / 'past.log')
            self.assertEqual(cmd[cmd.index('--opponent') + 1], 'past')
            return pending

        def finish():
            self.assertEqual([cmd[cmd.index('--opponent') + 1] for cmd in self.fixture.invocations],
                             ['guarded', 'medium'])
            worker, cmd, log = executor.submit.call_args.args
            worker(cmd, log)

        with patch('concurrent.futures.ProcessPoolExecutor') as factory:
            executor = factory.return_value.__enter__.return_value
            pending = executor.submit.return_value
            executor.submit.side_effect = launch
            pending.result.side_effect = finish
            self.assertEqual(panel.run(parallel), 0)
            self.assertEqual(factory.call_args.kwargs['mp_context'].get_start_method(), 'spawn')
            executor.submit.assert_called_once()
            pending.result.assert_called_once_with()

        def signature(cmd):
            i = cmd.index('--results')
            return tuple(cmd[:i] + cmd[i+2:])

        self.assertCountEqual(list(map(signature, self.fixture.invocations)), list(map(signature, commands)))
        last = self.fixture.invocations[-1]
        self.assertEqual(last[last.index('--opponent') + 1], 'hard')
        for name in ('plan.json', 'report.json', *(o + '.jsonl' for o in panel.FINAL)):
            self.assertEqual((serial.directory / name).read_bytes(), (parallel.directory / name).read_bytes())

    def test_past_failure_stops_before_hard_and_publication(self):
        args = self.args('--deterministic', '--overlap-past')
        with patch('concurrent.futures.ProcessPoolExecutor') as factory:
            future = factory.return_value.__enter__.return_value.submit.return_value
            future.result.side_effect = ValueError('Past failed')
            with self.assertRaisesRegex(ValueError, 'Past failed'):
                panel.run(args)
        self.assertFalse((args.directory / 'hard.log').exists())
        self.assertFalse((args.directory / 'report.json').exists())

    def test_requires_deterministic_development_without_search_or_ensembles(self):
        for flags in ((), ('--deterministic', '--confirm'), ('--deterministic', '--search', '2'),
                      ('--deterministic', '--refine-worlds', '1'), ('--deterministic', '--ensemble', 'logits', 'x')):
            args = self.args('--overlap-past', *flags)
            with self.subTest(flags=flags), self.assertRaisesRegex(ValueError, 'overlap-past'):
                panel.run(args)
            self.assertFalse(args.directory.exists())
        self.assertFalse(self.fixture.invocations)


if __name__ == '__main__':
    unittest.main()
