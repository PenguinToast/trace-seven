"""Timing comparisons require simultaneous, steady work on both GPUs."""
from copy import deepcopy
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import placement_results as results
import placement_gate as gate


def evidence(slot):
    layout = [[[j, j+16] for j in range(start, start+8)] for start in (0, 8)]
    files = {}
    children = []
    for learner in range(2):
        events = []
        for i in range(40):
            start = 10.+(2*i+learner)
            events.extend(dict(clock=start+t) for t in (0., .7, .85, 1.05))
            proof = dict(layout=layout, device=slot, iteration=i, cpus=sorted(gate.target(layout, slot, i)),
                         before=[2]*13, after=[3]*13, actor=6, start=start+.1, ready=start+.2, end=start+1.)
            marker = dict(placement=proof, log=[dict(decisions=4320+i), {}, {}, {}])
            files[f'lane{learner}/{i:04d}.ready.json'] = json.dumps(marker)
        children.append(dict(slot=learner, events=events))
    files['study.json'] = json.dumps(dict(resumed=False, clock=dict(runs=children)))
    return files


class TestPlacementResults(unittest.TestCase):
    def test_unmixed_matched_save_intervals_only(self):
        clocks = [results.timeline(evidence(slot), slot) for slot in range(2)]
        report = results.compare(clocks)
        self.assertEqual([row['offsets'] for row in report['pairs']], [list(range(2, 8))]*4)
        self.assertEqual(report['matched_updates_per_device'], 24)
        for arm in report['estimate'].values():
            self.assertAlmostEqual(arm['pooled_games_h'], 432*3600)
            self.assertAlmostEqual(arm['slow_s'], 24)
            self.assertEqual(arm['devices'][0]['games'], 24*432)
        self.assertAlmostEqual(report['estimate']['free']['pooled_decisions_s'],
                               report['estimate']['split']['pooled_decisions_s'])

    def test_clock_skew_filters_both_sides_of_a_pair(self):
        left, right = [results.timeline(evidence(slot), slot) for slot in range(2)]
        for r in right['rows']:
            for key in ('start', 'ready', 'rollout', 'saved'):
                r[key] += 2
        self.assertEqual(results.compare([left, right])['pairs'][0]['offsets'], [4, 5])
        for r in right['rows']:
            for key in ('start', 'ready', 'rollout', 'saved'):
                r[key] += 3
        report = results.compare([left, right])
        self.assertIsNone(report['estimate'])
        self.assertEqual(report['reason'], 'incomplete paired overlap')
        # A can use only late saves and B only early saves, within the
        # same shared wall interval. No simultaneous estimate is valid.
        separate = report['per_device_sensitivity']
        self.assertEqual([entry['offsets'] for entry in separate], [[[7]]*4, [[2]]*4])
        for entry in separate:
            for arm in entry['estimate'].values():
                self.assertEqual(arm['games'], 432*4)
                self.assertAlmostEqual(arm['seconds'], 4)
        # A larger skew eliminates even the within-device comparison.
        for r in right['rows']:
            for key in ('start', 'ready', 'rollout', 'saved'):
                r[key] += 1
        report = results.compare([left, right])
        self.assertIsNone(report['estimate'])
        self.assertTrue(all(r['estimate'] is None for r in report['per_device_sensitivity']))

    def test_do_not_credit_restarts_or_crossed_placements(self):
        files = evidence(1)
        clean = results.timeline(files, 1)
        study = json.loads(files['study.json'])
        files['study.json'] = json.dumps(dict(study, resumed=True))
        self.assertIsNone(results.compare([clean, results.timeline(files, 1)])['estimate'])
        files['study.json'] = json.dumps(study)
        path = 'lane0/0012.ready.json'
        row = json.loads(files[path])
        for change in (dict(ready=60.), dict(device=0), dict(cpus=list(range(32)))):
            bad = deepcopy(row)
            bad['placement'].update(change)
            with self.assertRaises(ValueError):
                results.timeline({**files, path: json.dumps(bad)}, 1)


if __name__ == '__main__':
    unittest.main()
