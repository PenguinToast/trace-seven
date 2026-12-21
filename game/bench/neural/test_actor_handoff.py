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
