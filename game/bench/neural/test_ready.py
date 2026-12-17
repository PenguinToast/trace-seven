"""Ready-worker dispatch must not advance pending games or change sampled data on replay."""
from concurrent.futures import Future
from pathlib import Path
from types import SimpleNamespace
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from model import schema
from ready import ReadySchedule
from rollout_bench import fingerprint
from test_arena import Counter
from workers import WorkerPool, _Rollout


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

    def test_replay_private_state_and_sampled_choices(self):
        torch.set_num_threads(1)
        spec = schema()
        pilots = dict(net=Counter(spec), past=Counter(spec))
        config = dict(pool='starter', seed='ready', parallel=5, workers=3, binary=True, maxSteps=3000)
        jobs = [dict(index=i, corp='net', runner='past' if i%2 else 'net') for i in range(7)]
        with self.assertRaisesRegex(ValueError,'training'):
            play(config, jobs, pilots, sample=True, schedule=ReadySchedule(3, 0))
        with WorkerPool() as pool:
            def trial(plan):
                results, sequences = play(config, jobs, pilots, sample=True, record=True, pool=pool, schedule=plan)
                self.assertTrue(all(g.get('winner') for g in results))
                return fingerprint(results, sequences)

            live = ReadySchedule(3, 0)
            first = trial(live)
            self.assertEqual(first, trial(ReadySchedule(3, 0, live.batches)))
            # This tiny uniform CPU policy is shape independent.
            self.assertEqual(first, trial(None))
