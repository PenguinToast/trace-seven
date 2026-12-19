"""Offline checks of paired E521 schedules, PPO commitments and transfer."""
from functools import cache
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import order_results as results
from test_tail_results import pair


@cache
def marker(i, enabled, shift=0):
    # Both passes have 13 full batches and one half-batch. Sort by seat to
    # make the treatment observable. Vary the original membership every pass.
    seqs = [SimpleNamespace(rows=[[1, 2, 0, 0, j%2]]) for j in range(864)]
    coverage = dict(observations=864, peaks=[1, 1], maxima=[1, 2], fallback='none', passes=[])
    log = [dict(verified=432), dict(games=432, teacher_free=True, iteration=i, decisions=864,
                                   rollout_sha256='a'*64, behavior_sha256='b'*64)]
    for epoch in (0, 1):
        turn = 2*(i*2 + epoch + shift)
        blocks = sorted(((s, 0) for s in seqs[turn:]+seqs[:turn]), key=lambda b: b[0].rows[0][4])
        groups = [blocks[k:k+64] for k in range(0, len(blocks), 64)]
        order = results.order_overlay.Pass(seqs, groups, enabled, epoch)
        for group in order.groups:
            order.observe(group)
        padding = {k: dict(live=864*n, allocated=13824*n)
                   for k, n in [('steps', 1), ('board', 1), ('actions', 2)]}
        metrics = dict(choices=864, steps=864, padding=padding)
        metrics['seat_order'] = order.finish(metrics)
        log.append(dict(ppo=metrics))
        coverage['passes'].append(dict(forward=14, backward=14, board=13824, actions=27648))
    log.append(dict(ordered_ppo=coverage, ppo_no_prefill=True, total_s=3.))
    return json.dumps(dict(log=log, shuffle={'state': 71}))


def data(slot):
    files, panels = pair(slot)
    for j, lane in enumerate(results.base.LANES):
        files[lane+'/0000.choices.json'] = b'[[0],[1]]'
        files[lane+'/0000.audit.json'] = b'{"checked":["a","b"]}'
        for i in range(40):
            files[f'{lane}/{i:04d}.ready.json'] = marker(i, j != slot)
    return files, panels


class OrderResults(unittest.TestCase):
    def test_assignment_and_simulator_pins(self):
        plan = results.plan
        self.assertEqual(results.base.study_for(plan.TARGET), results.protocol())
        with patch.object(plan, 'SIM', '2'*64), self.assertRaises(ValueError):
            results.protocol()
        with patch.dict(plan.TREATMENT, {'order-a': 0}), self.assertRaises(ValueError):
            results.protocol()
        with patch.dict(plan.WORKLOADS, {'order-b-0': plan.WORKLOADS['order-a-0']}), self.assertRaises(ValueError):
            results.protocol()

    def test_both_orders_and_paired_transfer(self):
        devices = []
        for slot, (job, seeds) in enumerate(results.protocol().seeds.items()):
            detail = results.detail(*data(slot), slot=slot)
            control, treatment = (detail['training'][k] for k in ('control', 'order'))
            self.assertEqual(control['lane'], f'lane{slot}')
            self.assertEqual(treatment['lane'], f'lane{1-slot}')
            self.assertEqual((control['passes'], control['batches'], control['eligible']), (80, 1120, 1040))
            self.assertGreater(treatment['moved_fraction'], 0)
            self.assertEqual(control['moved'], treatment['applied_moved'])
            self.assertEqual(control['applied_moved'], 0)
            self.assertEqual(control['used_sha256'], control['baseline_sha256'])
            self.assertEqual(treatment['used_sha256'], treatment['interleaved_sha256'])
            self.assertNotEqual(control['opening_used_sha256'], treatment['opening_used_sha256'])
            device = dict(slot=slot, job=job, seeds=seeds, initial='common', resumed=False, detail=detail,
                          controls={k: job+k for k in results.base.FINAL},
                          openings={k: dict.fromkeys(('rollout', 'actions', 'behavior'), job)
                                    for k in results.base.LANES},
                          training={k: dict(decisions=100) for k in results.base.LANES},
                          totals=dict(games=34560, seconds=1800))
            for t in ('midpoints', 'endpoints'):
                device[t] = {k: job+k+t for k in results.base.LANES}
            devices.append(device)
        report = results.summarize(devices)
        self.assertEqual(report['pooled']['games_per_gpu_hour'], 69120)
        rows = {(r['update'], r['seat'], r['opponent']): r for r in report['summary']}
        self.assertEqual(len(rows), 24)
        field = rows[40, 'runner', 'medium+guarded']
        self.assertEqual((field['games'], field['gains'], field['losses']), (48, 30, 0))
        self.assertEqual((field['order'], field['order_caps'], field['mean_pp']), (30, 2, 62.5))
        self.assertEqual(len(field['by_grid_paired95_pp']), 2)
        self.assertEqual(rows[40, 'runner', 'hard']['by_grid_pp'], [0, 0])
        devices[1]['resumed'] = True
        self.assertIsNone(results.summarize(devices)['pooled'])

    def test_fail_on_changed_opening_reused_pass_or_late_control(self):
        files, _ = data(1)
        start = 'lane0/0000.ready.json'
        late = 'lane0/0039.ready.json'
        changed = json.loads(files[start])
        changed['shuffle']['state'] += 1
        for key, value in [(start, json.dumps(changed)), (start, marker(0, True, 3)),
                           ('lane0/0000.choices.json', b'[[1],[0]]'),
                           ('lane1/0000.audit.json', b'{"checked":["b","a"]}'),
                           (late, files['lane1/0039.ready.json'])]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                results.training(files | {key: value}, 1, 40)
        reused = json.loads(files[late])
        reused['log'][-2] = json.loads(files[start])['log'][-2]
        with self.assertRaisesRegex(ValueError, 'Repeated shuffled'):
            results.training(files | {late: json.dumps(reused)}, 1, 40)


if __name__ == '__main__':
    unittest.main()
