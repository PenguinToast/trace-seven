"""Scheduling and accounting checks. No CUDA or local archive required."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from tempfile import TemporaryDirectory
import sys
import threading
from itertools import count
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stream_trial as trial


class StreamTrials(unittest.TestCase):
    def test_balanced_timing_excludes_verification_and_refreshes_learner(self):
        for order in (trial.ORDER, trial.REVERSE):
            gate = threading.Barrier(2, timeout=5)
            active = threading.Barrier(2, timeout=5)
            completed = set()
            clock = count()

            class Role:
                count = 0

                def prepare(self):
                    return self.count

                def run(self, prepared=None, before_verify=None):
                    n = self.count
                    self.count += 1
                    if prepared is not None:
                        self_test.assertEqual(prepared, n)
                        if order[n] == 'serial':
                            self_test.assertIn((n, False), completed)
                    start = next(clock)
                    if order[n] == 'overlap':
                        active.wait()
                    end = next(clock)
                    completed.add((n, prepared is not None))
                    before_verify()
                    self_test.assertTrue({(n, False), (n, True)} <= completed)
                    return dict(start=start, end=end, wall_s=end-start)

            self_test = self
            with ThreadPoolExecutor(2) as pool:
                a, b = [pool.submit(trial.rounds, Role(), gate, learning=k, order=order)
                        for k in (False, True)]
                result = trial.summarize(a.result(), b.result(), order)
            self.assertEqual([row['overlap_s'] > 0 for row in result['trials']],
                             [s == 'overlap' for s in order])

    def test_invalid_frozen_modules_never_reach_the_worker_tree(self):
        with TemporaryDirectory() as tmp:
            base = Path(tmp)
            folder = base/'compact'
            src = folder/'bench/neural'
            src.mkdir(parents=True)
            (src/'native.py').write_text('raise RuntimeError()')
            with self.assertRaisesRegex(ValueError, 'Changed compact'):
                trial.fixture.stage(folder, base/'staged')
            self.assertFalse((base/'staged').exists())
            (src/'native.pyc').write_bytes(b'')
            with self.assertRaisesRegex(ValueError, 'Extra input'):
                trial.fixture.stage(folder, base/'staged')

    def test_peer_abort_does_not_mask_numerical_failure(self):
        from concurrent.futures import Future
        actor, learner = Future(), Future()
        actor.set_exception(threading.BrokenBarrierError())
        learner.set_exception(ValueError('Changed E428 PPO update'))
        with self.assertRaisesRegex(ValueError, 'PPO update'):
            trial.paired_results(actor, learner)

    def test_compare_joint_clock_and_reject_mislabeled_overlap(self):
        def sample(start, end):
            return dict(start=start, end=end, wall_s=end-start)
        actors = [sample(1, 5)]*4
        learners = [sample(5, 8), sample(2, 6), sample(1, 4), sample(5, 8)]
        result = trial.summarize(actors, learners, trial.ORDER)
        self.assertEqual(result['speedup'], 7/4.5)
        self.assertEqual(result['trials'][1]['overlap_s'], 3)
        with self.assertRaisesRegex(ValueError, 'No overlap'):
            trial.summarize(actors, learners, trial.REVERSE)
        with self.assertRaisesRegex(ValueError, 'Unexpected overlap'):
            trial.summarize(actors, [sample(2, 6)]*4, trial.ORDER)
        with self.assertRaisesRegex(ValueError, 'balanced'):
            trial.summarize(actors, learners, ['serial']*4)


if __name__ == '__main__':
    unittest.main()
