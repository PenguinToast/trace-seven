"""E1174. Check the actual routing trial shape, extra inputs and seed pairing."""
from copy import deepcopy
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import route_admission as admission
import routed_trial as trial
from test_routed_trial import evidence
import route_rule
import route_results
import group_clock
import cloud_queue
import input_delta


def receipts():
    lanes = {}
    for k, (seed, deals, parent) in trial.JOBS.items():
        rows = evidence(k)
        for row in rows:
            row.update(resident_bytes=100, peak_bytes=120, incremental_bytes=20)
        lanes[k] = dict(job=k, parent=parent, deals=deals, seed=seed, simulator=trial.ACTOR, router=trial.ROUTER,
                        package=trial.PACKAGE, torch='test', numpy='test', mode='primary-only',
                        device='RTX 4090', rows=rows, **trial.qualify(k, rows))
    started = dict(payload=admission.trial.PIN, source=trial.PACKAGE)
    return dict(started=started, observed=dict(started, results=lanes), summary=admission.trial.summary(lanes))


class Routing(unittest.TestCase):
    def test_deploy_rechecks_evidence_before_touching_either_workspace(self):
        jobs = route_results.plan.jobs()
        for retry in (False, True):
            with (patch.object(admission, 'admission', side_effect=ValueError('unqualified')) as check,
                  patch.object(cloud_queue, 'workspace') as touch):
                with self.assertRaisesRegex(ValueError, 'Incomplete route'):
                    cloud_queue.deploy(None, None, None, None, None, jobs[:1], [], [], {}, retry, {})
                with self.assertRaisesRegex(ValueError, 'unqualified'):
                    cloud_queue.deploy(None, None, None, None, None, jobs, [], [], {}, retry, {})
                check.assert_called_once_with()
                touch.assert_not_called()

    def test_require_both_rates_and_each_trajectory_before_admission(self):
        original = receipts()
        self.assertEqual(admission.qualify(json.loads(json.dumps(original, sort_keys=True))), original['summary'])
        for k in trial.JOBS:
            for change in ('cold', 'slower', 'drift', 'absent', 'forged'):
                r = deepcopy(original)
                lanes = r['observed']['results']
                job = lanes[k]
                if change == 'absent':
                    del lanes[k]
                elif change == 'forged':
                    r['summary'][k]['time_saved'] = .99
                elif change == 'drift':
                    job['rows'][4]['identity']['behavior'] = 'a'*64
                else:
                    if change == 'cold':
                        job['rows'][4]['new_graphs'] += 1
                    else:
                        next(row for row in job['rows'][2:] if row['arm'] == 'routed')['seconds'] = 9
                    job.update(trial.qualify(k, job['rows']))
                    r['summary'] = admission.trial.summary(lanes)
                with self.subTest(job=k, change=change), self.assertRaises(ValueError):
                    admission.qualify(r)

    def test_new_pilot_alone_uses_four_distinct_sampling_seeds_with_two_matched_deal_lists(self):
        spec = route_results.protocol()
        self.assertIs(group_clock.pilot(spec.root), route_rule)
        self.assertEqual(route_results.route_timing.SEEDS, tuple(spec.seeds.values()))
        course = object.__new__(route_rule.Course)
        course.parents = {name: {} for name in spec.seeds}
        course.previous = set()
        for job, seeds in spec.seeds.items():
            for slot, seed in enumerate(seeds):
                name = route_rule.LANES[slot]
                key = route_rule.WORKLOADS[f'{job}-{slot}']
                self.assertEqual(course.assignment(seed, name, key)['seed'], seed)
                with self.assertRaises(ValueError):
                    course.assignment(seeds[1-slot], name, key)
        for j in route_results.plan.jobs():
            self.assertEqual(cloud_queue.window_harness(j), 'queue_route.py')
        input_delta._member('.neural/libactor_route.so', 1024, 'bun')
        with self.assertRaises(ValueError):
            input_delta._member('.neural/libactor_route_next.so', 1024, 'bun')


if __name__ == '__main__':
    unittest.main()
