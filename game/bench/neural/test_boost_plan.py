'''Keep the compact conversion trial paired across a rate switch and verified restarts.'''
from contextlib import redirect_stderr
from io import StringIO
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates as results
import cloud_queue
import native_trial as trial
import queue_boost
import rate_progress


class ConversionTrial(unittest.TestCase):
    def args(self, order, *extra):
        return trial.arguments(['out', '--scratch', 'scratch.pt', '--past', 'past.pt', '--exe', 'sim',
                                '--seed', 'train', '--deals', 'dev', '--training-seed', '389', '--iterations', '32',
                                '--catalogue-padding', '--current-links', '--boost-order', order, *extra])

    def test_switch_is_the_only_treatment_in_either_order(self):
        for order in ('control-first', 'boost-first'):
            args = self.args(order)
            self.assertEqual(trial.trial_lanes(args), ('scratch',))
            arms = trial.learning_arms(args)
            self.assertEqual(arms, results.BOOST.arms)
            self.assertEqual(next(iter(arms)), order.split('-')[0])
            self.assertEqual(cloud_queue.harness_for(dict(args=['a/native_trial.py', 'out', '--boost-order',
                                                                order], outputs=['out'])), 'queue_boost.py')
        for bad in (['--iterations', '31'], ['--imitation', 'other.pt'], ['--rate', 'scratch']):
            with redirect_stderr(StringIO()), self.assertRaises(SystemExit):
                self.args('control-first', *bad)

    def test_timer_must_match_the_global_update_in_both_readers(self):
        self.assertEqual(rate_progress.study(Path(results.BOOST.root) / 'attempt'), results.BOOST)
        for arm in results.BOOST.arms:
            for i in (0, 15, 16, 17, 31):
                lr = 1e-5 if i < 16 and arm == 'boost' else 3e-6
                record = dict(total_s=10, effective_lr=lr, ppo_no_prefill=True)
                results.check_boost_timer(record, arm, i, results.BOOST)
                for bad in (dict(record, effective_lr=3e-6 if lr == 1e-5 else 1e-5),
                            dict(record, ppo_no_prefill=False), {}):
                    with self.assertRaisesRegex(ValueError, 'conversion'):
                        results.check_boost_timer(bad, arm, i, results.BOOST)
                with self.assertRaisesRegex(ValueError, 'Contaminated'):
                    results.raw_behavior(results.BOOST, dict(baseline_behavior_sha256='stale'), arm, [])

    def test_midpoints_need_committed_parent_and_unchanged_bytes(self):
        args = self.args('boost-first')
        with TemporaryDirectory() as tmp:
            args.directory = Path(tmp)
            for arm in results.BOOST.arms:
                folder = args.directory / arm
                folder.mkdir()
                weights = folder / '0015.pt'
                weights.write_bytes(arm.encode())
                (folder / '0015.ready.json').write_text(json.dumps({'files': {'.pt': trial.digest(weights)}}))
            with patch.object(trial, 'evaluate_candidate') as evaluate:
                queue_boost.midpoints(trial, args)
                self.assertEqual([c.args[1] for c in evaluate.call_args_list], ['control-mid', 'boost-mid'])
                self.assertTrue(all(c.args[3] == 'v9-pass' for c in evaluate.call_args_list))
                evaluate.side_effect = lambda _, name, path, arm: path.write_bytes(b'changed')
                with self.assertRaisesRegex(ValueError, 'Changed conversion'):
                    queue_boost.midpoints(trial, args)
                with self.assertRaisesRegex(ValueError, 'Uncommitted'):
                    queue_boost.midpoints(trial, args)


if __name__ == '__main__':
    unittest.main()
