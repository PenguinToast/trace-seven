"""Only complete dual-device replays may count as CUDA parity evidence."""
import io
import json
from pathlib import Path
import shlex
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_handoff as trial


class ActorHandoff(unittest.TestCase):
    def test_busy_or_different_worker_cannot_launch_either_replay(self):
        from types import SimpleNamespace
        from contextlib import redirect_stdout
        args = shlex.split(trial.command(['a', 'b']))
        worker = args[args.index('-c')+1]
        blob = b'fixture'
        for listing in ('a,0,0\nb,0,5', 'a,256,0\nb,0,0', 'c,0,0\nb,0,0', 'a,0,0'):
            capture = io.StringIO()
            with (redirect_stdout(capture), patch('subprocess.check_output', return_value=listing),
                  patch('subprocess.run', side_effect=AssertionError('unexpected replay')),
                  patch.object(sys, 'stdin', SimpleNamespace(buffer=io.BytesIO(blob))),
                  patch.object(sys, 'argv', ['-', trial.sha256(blob).hexdigest(), args[-1]])):
                exec(worker, {})
            self.assertEqual(trial.summary(json.loads(capture.getvalue())), dict(skipped='device still busy'))

    def test_channel_loss_waits_only_when_remote_compute_could_have_started(self):
        from types import SimpleNamespace
        from unittest.mock import MagicMock, Mock
        for launch, elapsed in [('connect', 0), ('send', 110), ('lost', 250), ('done', 0)]:
            with self.subTest(launch=launch):
                clock = [0]

                def advance(seconds):
                    self.assertTrue(0 < seconds <= 5)
                    clock[0] += seconds

                guard, session = Mock(), MagicMock()
                channel = session.__enter__.return_value
                transport = SimpleNamespace(open_session=Mock(return_value=session))
                client = SimpleNamespace(get_transport=lambda: transport)
                channel.makefile.return_value = io.BytesIO(b'{}')
                channel.recv_exit_status.return_value = 0
                if launch != 'done':
                    method = dict(connect='exec_command', send='sendall', lost='recv_exit_status')[launch]
                    getattr(channel, method).side_effect = ConnectionError('channel dropped')
                with (patch.object(trial.time, 'monotonic', side_effect=lambda: clock[0]),
                      patch.object(trial.time, 'sleep', side_effect=advance)):
                    def attempt():
                        return trial.measure(client, 'cmd', b'data', guard,
                                             settle=250 if launch == 'lost' else 110,
                                             timeout=80, limit=65536)
                    if launch == 'done':
                        self.assertEqual(attempt(), b'{}')
                    else:
                        with self.assertRaisesRegex(ConnectionError, 'channel dropped'):
                            attempt()
                self.assertEqual(clock[0], elapsed)
                self.assertEqual(guard.call_count, elapsed//5)
                channel.exec_command.assert_called_once_with('cmd')

    def test_pair_requires_both_full_routes_and_retains_sampling_disagreement(self):
        data = {job: dict(frames=n, proof=dict(sha256=pin, games=432),
                          warm_pairs={'test': dict(warm=12, dense_ms=6, candidate_ms=5)},
                          exact=False, sampling=dict(changed=dict(candidate_vs_dense=2)))
                for job, (n, pin) in trial.SCHEDULE.items()}
        self.assertEqual(trial.summary(data)['sweep-b']['changed']['candidate_vs_dense'], 2)
        with self.assertRaises(ValueError):
            trial.summary({'sweep-a': data['sweep-a']})
        data['sweep-b']['proof'] = data['sweep-a']['proof']
        with self.assertRaises(ValueError):
            trial.summary(data)


if __name__ == '__main__':
    unittest.main()
