"""Ready-worker dispatch must not advance pending games or change sampled data on replay."""
from concurrent.futures import Future
from pathlib import Path
from types import SimpleNamespace
from tempfile import TemporaryDirectory
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ready import DispatchLog, ReadySchedule, training_identity
from workers import _Rollout


class DispatchTest(unittest.TestCase):
    def test_any_ready_and_no_duplicates(self):
        futures = {i: Future() for i in range(4)}
        fake = SimpleNamespace(_readers=True, _pending={}, _inflight=futures, remaining=[3]*4)
        futures[3].set_result(1)
        futures[1].set_result(1)
        self.assertEqual(_Rollout.ready(fake, 4, 0), (1, 3))
        self.assertEqual(_Rollout.ready(fake, 1, 100), (1, 3))
        for group in [[], [3, 1], [1, 1], [1, 4], [-1], [True]]:
            with self.assertRaises(ValueError):
                ReadySchedule(4, 0, [group]).next(fake)
        fake.remaining[3] = 0
        with self.assertRaises(ValueError):
            ReadySchedule(4, 0, [[3]]).next(fake)
        with self.assertRaises(ValueError):
            ReadySchedule(4, 0, []).next(fake)
        with self.assertRaises(ValueError):
            ReadySchedule(4, 0, [[1]]).finish()

    def test_dispatch_log_validates_workload_and_recurrent_state_before_learning(self):
        jobs = [dict(index=i, corp='net', runner='net') for i in range(2)]
        results = [dict(winner='runner'), dict(winner='corp')]
        config = dict(seed='dev', workers=2)
        trajectories = [[(bytes([0, 2]), -.4, .3, b'memory')]]
        with TemporaryDirectory() as folder:
            path = Path(folder) / 'dispatch.jsonl'
            fixture = path.with_suffix('.pt')
            fixture.write_bytes(b'original')
            args = SimpleNamespace(checkpoint=fixture, output=path, lr=.01)
            training = training_identity(args)
            log = DispatchLog(path, 1, 2, 0., training)
            plan = log.plan(0, config, jobs)
            plan.batches.append((1,))
            log.verify(0, plan, results, trajectories)
            log.before_publish(fixture)
            args.lr = 0.
            with self.assertRaisesRegex(ValueError, 'PPO settings'):
                DispatchLog(path.with_suffix('.changed'), 1, 2, 0., training_identity(args), path)
            args.lr = .01
            args.output = path.with_suffix('.repeat')
            self.assertEqual(training_identity(args), training)
            with self.assertRaisesRegex(ValueError, 'updates'):
                DispatchLog(path.with_suffix('.long'), 2, 2, 0., training, path)
            replay = DispatchLog(args.output, 1, 2, 0., training, path)
            with self.assertRaisesRegex(ValueError, 'jobs'):
                replay.plan(0, config, jobs[::-1])
            plan = replay.plan(0, config, jobs)
            self.assertEqual(plan.next(SimpleNamespace(remaining=[1, 1])), (1,))
            plan.finish()
            with self.assertRaisesRegex(ValueError, 'before PPO'):
                replay.verify(0, plan, results, [[(bytes([0, 2]), -.4, .3, b'changed')]])
            self.assertEqual(replay.path.stat().st_size, 0)
            replay.verify(0, plan, results, trajectories)
            fixture.write_bytes(b'changed')
            with self.assertRaisesRegex(ValueError, 'after PPO'):
                replay.before_publish(fixture)
            self.assertEqual(replay.path.stat().st_size, 0)
            fixture.write_bytes(b'original')
            replay.before_publish(fixture)
            self.assertEqual(path.read_bytes(), replay.path.read_bytes())
