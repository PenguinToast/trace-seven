"""CPU-only timing and work evidence checks for E573. No GPU process or agent is invoked."""
from copy import deepcopy
import json
import math
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stream_results as results


def tape(folder, tag):
    index = list(results.fixture.PINS).index(tag)
    n = 140000+index
    graphs = dict(replays=1000+index, dynamic=8, graphs=17)
    rollout = dict(rollout_sha256='roll-'+tag, behavior_sha256='behavior-'+tag, games=432, decisions=n-300)
    padding = dict(board=dict(live=n*80), actions=dict(live=n*5))
    coverage = dict(observations=n, maxima=[150, 81], passes=[dict(forward=142), dict(forward=144)])
    ppo = [dict(ppo=dict(padding=padding, steps=n, policy_loss=-i*.2)) for i in range(2)]
    marker = dict(log=[{}, graphs, rollout, *ppo, dict(ordered_ppo=coverage)], shuffle=dict(state=index),
                  files={'.choices.json': 'actions-'+tag})
    return SimpleNamespace(read_bytes=lambda: b'{"parallel":384}'), 601, marker


def record(folder, slot, mode, reverse):
    actor, learner = ['ab'[slot]+str(i) for i in ((0, 1) if reverse else (1, 0))]
    x = results._expected(folder, actor)[0]
    y, update = results._expected(folder, learner)
    shared = mode == 'shared'

    def action(work, start, wall):
        n = work['rows']
        return dict(deepcopy(work), upload_bytes=2*n*(52+32*100+36*10), readback_bytes=4*n*(193+10),
                    start=start, end=start+wall, wall_s=wall, pack_s=1., inference_s=wall-2.,
                    sample_record_s=.5, guard_s=.25, overlap_work_s=.5, verification_s=.5)

    def learn(start, wall):
        return dict(deepcopy(update), start=start, end=start+wall, wall_s=wall, epochs_s=[wall/2]*2)

    args = dict(device=results.RUNTIME[0], torch=results.RUNTIME[1], cuda=results.RUNTIME[2], peak_bytes=2**30)
    a = dict(**args, pid=1, stream=12, tag=actor, warmup=action(x, 40., 10.), trials=[])
    b = dict(**args, pid=1 if shared else 2, stream=15, tag=learner, input=action(y, 1., 10.),
             warmup=learn(20., 12.), trials=[])
    order = results.trial.REVERSE if reverse else results.trial.ORDER
    for i, kind in enumerate(order):
        start = 100.+i*40.
        overlap = kind == 'overlap'
        a['trials'].append(action(x, start, 8.))
        b['trials'].append(learn(start+(1 if overlap else 9), (11. if shared else 14.) if overlap else 10.))
    return dict(actor=a, learner=b, pair='ab'[slot], mode=mode, reverse=reverse,
                summary=results.trial.summarize(a['trials'], b['trials'], order))


def devices(folder):
    return {s: [record(folder, s, mode, i >= 2) for i, mode in enumerate(seq)]
            for s, seq in enumerate((('split', 'shared', 'shared', 'split'),
                                     ('shared', 'split', 'split', 'shared')))}


class StreamResults(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.object(results.fixture, 'tape', tape))
        self.sample = devices(None)

    def test_speedup_pools_matched_medians_preserving_skew_and_raw_data(self):
        # Slow the final shared learner by two seconds in its first overlapped
        # round. The second round is unchanged. The median shifts by one second.
        record = self.sample[1][-1]
        row = record['learner']['trials'][0]
        row.update(end=row['end']+2, wall_s=13., epochs_s=[6., 7.])
        record['summary'] = results.trial.summarize(record['actor']['trials'], record['learner']['trials'],
                                                    results.trial.REVERSE)
        before = deepcopy(self.sample)
        report = results.report(None, self.sample)
        self.assertEqual(self.sample, before)
        self.assertEqual(report['combined']['serial']['split']['window_s'], 4*19)
        ratios = report['combined']['overlap']['split_over_shared']
        self.assertAlmostEqual(ratios['window_s'], 60/49)
        self.assertAlmostEqual(ratios['learner_s'], 56/45)
        self.assertEqual(report['combined']['normalized_speedup'], ratios['window_s'])
        self.assertAlmostEqual(report['devices'][1]['by_direction'][1]['normalized_speedup'], 15/13)
        first = report['devices'][1]['trials'][-1]['trials'][0]
        self.assertEqual((first['pass2_s'], first['start_skew_s'], first['overlap_s']), (7., 1., 7.))
        self.assertEqual(record['learner']['warmup']['checks'][0]['norm_groups'], [128, 14])
        json.dumps(report, allow_nan=False)

    def test_actor_and_learner_must_match_archived_tapes_and_submission_checks(self):
        for path in (('learner', 'input', 'choices_sha256'), ('actor', 'warmup', 'behavior_sha256'),
                     ('actor', 'trials', 1, 'rollout_sha256'), ('actor', 'trials', 2, 'frames', 1),
                     ('actor', 'warmup', 'max_batch'), ('learner', 'trials', 0, 'stores_sha256'),
                     ('learner', 'warmup', 'checks', 1, 'norm_groups', 0),
                     ('learner', 'trials', 3, 'shuffle', 'state'), ('learner', 'trials', 1, 'ppo', 1, 'steps'),
                     ('learner', 'trials', 0, 'coverage', 'passes', 1, 'forward')):
            data = deepcopy(self.sample[0][0])
            at = data
            for key in path[:-1]:
                at = at[key]
            at[path[-1]] = False
            with self.subTest(path=path), self.assertRaisesRegex(ValueError, 'archived'):
                results.verify(None, 0, data)

    def test_reject_invalid_clock_context_and_payload(self):
        for k, value in [('guard_s', 1.1), ('overlap_work_s', 6.1), ('inference_s', 8.),
                         ('upload_bytes', 64), ('readback_bytes', 4), ('wall_s', math.inf),
                         ('verification_s', 40.)]:
            data = deepcopy(self.sample[0][0])
            data['actor']['trials'][1][k] = value
            with self.subTest(key=k), self.assertRaises(ValueError):
                results.verify(None, 0, data)
        data = self.sample[0][1]
        data['learner']['warmup']['epochs_s'] = [6., 5.]
        with self.assertRaisesRegex(ValueError, 'PPO pass'):
            results.verify(None, 0, data)
        data = self.sample[0][2]
        data['actor']['stream'] = data['learner']['stream']
        with self.assertRaisesRegex(ValueError, 'process layout'):
            results.verify(None, 0, data)
        data = self.sample[0][3]
        data['summary']['speedup'] *= 2
        with self.assertRaisesRegex(ValueError, 'joint clock'):
            results.verify(None, 0, data)

    def test_counterbalance_and_matching_across_normal_and_reversed_work(self):
        with self.assertRaisesRegex(ValueError, 'two GPU'):
            results.report(None, {0: self.sample[0]})
        records = self.sample[1]
        records[0], records[1] = records[1], records[0]
        with self.assertRaisesRegex(ValueError, 'counterbalance'):
            results.report(None, self.sample)
        records[0], records[1] = records[1], records[0]
        # One extra padded board row fits all bounds yet changes the workload.
        records[-1]['learner']['input']['upload_bytes'] += 64
        with self.assertRaisesRegex(ValueError, 'Different transfers'):
            results.report(None, self.sample)


if __name__ == '__main__':
    unittest.main()
