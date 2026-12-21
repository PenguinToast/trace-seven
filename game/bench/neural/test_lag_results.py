"""E1165. Test both lag assignments, streamed evidence and the joint strength decision."""
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates
from dual_report import digest
import lag_gate
import lag_parents
import lag_results as reader
from lag_results import plan, worker
from lag_rule import Course
from span_window import _bind
import test_age_results as age_fixtures
import test_tempo_results as fixtures_module


def marker(job, slot, lane, i, record):
    row = fixtures_module.receipt(job, lane, i, record)
    update = row['log'][-4]
    update.update(rollout_sha256=digest(f'{job}/{i}'.encode()), behavior_sha256=digest(f'{job}/b{i}'.encode()))
    index = plan.LANES.index(lane)
    enabled = lag_gate.assignment(slot, index)
    counts = [2]*120+[1]*312
    after = ('b' if enabled else 'a')*64
    row['lag'] = dict(device=slot, slot=index, iteration=i, enabled=enabled, counts=counts,
                      corp=update['decisions']-sum(counts), changed=118 if enabled else 0,
                      flips=2 if enabled else 0, before='a'*64, after=after, passes=[after]*2,
                      rollout_sha256=update['rollout_sha256'], behavior_sha256=update['behavior_sha256'],
                      **lag_gate.summary(counts, enabled))
    return row


class MatchedLag(unittest.TestCase):
    # Keep the same synthetic grids and opening assignments as E1115. Use
    # the real E1165 course, markers and result reader throughout.
    fixtures = _bind(age_fixtures.MatchedAge.fixtures, plan=plan, age_parents=lag_parents, Course=Course, marker=marker)
    pair = _bind(fixtures_module.MatchedRates.pair, plan=plan,
                 reader=SimpleNamespace(detail=reader.detail, heads=reader.paired.heads))

    def test_matched_reversed_slots_and_real_ppo_evidence(self):
        result = reader.summarize(*self.pair())
        self.assertEqual(result['games'], 69120)
        self.assertNotIn('fast', json.dumps(result, allow_nan=False))
        for i, device in enumerate(result['devices']):
            arms = device['detail']['training']
            self.assertEqual(arms['lag']['lane'], plan.LANES[1-i])
            self.assertEqual(arms['base']['lane'], plan.LANES[i])
            for name, arm in arms.items():
                self.assertEqual(arm['rate'], 3e-6)
                self.assertEqual(arm['adam_steps'], {'0': 400000, '16': 400064, '40': 400160})
                proof = arm['lag']
                self.assertIs(proof['enabled'], name == 'lag')
                self.assertEqual(proof['runner'], 552*40)
                self.assertEqual(proof['eligible'], 120*40)
                self.assertEqual(proof['changed'], 118*40 if name == 'lag' else 0)
                self.assertEqual(proof['flips'], 80 if name == 'lag' else 0)
                self.assertAlmostEqual(proof['flip_fraction'], 2/120 if name == 'lag' else 0)
        rows = {(r['update'], r['seat'], r['opponent']): r for r in result['summary']}
        hard = rows[40, 'runner', 'hard']
        transfer = rows[40, 'runner', 'transfer']
        self.assertEqual(hard['wins'], dict(parent=230, hard_control=288, base=158, lag=208))
        self.assertEqual(transfer['lag_minus_base']['net_by_grid'], [90, 60])
        self.assertEqual(transfer['games'], 864)
        for x, y in zip(transfer['lag_minus_base']['paired95_pp'], hard['lag_minus_base']['paired95_pp'],
                        strict=True):
            self.assertAlmostEqual(x, y)
        self.assertIn('pp_per_mean_gpu_hour', transfer['lag_minus_base'])
        self.assertNotIn('pp_per_mean_gpu_hour', rows[16, 'runner', 'hard']['lag_minus_base'])
        self.assertTrue(result['replication']['runner_screen'])
        self.assertFalse(result['replication']['corp_guard'])
        self.assertFalse(result['replication']['passes'])

    def test_corp_floor_is_inclusive_and_does_not_replace_runner_screen(self):
        rows = reader.summarize(*self.pair())['summary']
        by_seat = {(r['seat'], r['opponent']): r['lag_minus_base'] for r in rows if r['update'] == 40}
        corp = by_seat['corp', 'transfer']
        corp['pp'] = -2.
        by_seat['runner', 'hard']['pp'] = -70.
        self.assertTrue(reader.replication(rows)['passes'])
        with patch.dict(corp, pp=-2.001):
            self.assertFalse(reader.replication(rows)['passes'])
        transfer = by_seat['runner', 'transfer']
        for bounds in (None, [0., 8.], [-.01, 8.]):
            with patch.dict(transfer, paired95_pp=bounds):
                self.assertFalse(reader.replication(rows)['passes'])
        for rival in ('medium', 'guarded', 'past'):
            by_seat['runner', rival]['net_by_grid'] = [20, 0]
        transfer['net_by_grid'] = [60, 0]
        self.assertFalse(reader.replication(rows)['passes'])
        by_seat['runner', 'medium']['net_by_grid'] = [20, 10]
        transfer['net_by_grid'] = [20, 10]
        for rival in ('guarded', 'past'):
            by_seat['runner', rival].update(pp=0, net_by_grid=[0, 0])
        self.assertFalse(reader.replication(rows)['passes'])

    def test_all_updates_and_opening_proofs_are_bound(self):
        job, files, panels, course = self.fixtures(0)
        runs = dict.fromkeys(plan.LANES, dict(decisions=610*40))
        self.assertEqual(reader._coverage(files, runs)['lane1']['backward'], 160)
        key = 'lane1/0039.ready.json'
        row = json.loads(files[key])
        row['log'][-1]['ordered_ppo']['passes'][1]['backward'] = 0
        with self.assertRaises(ValueError):
            reader._coverage(files | {key: json.dumps(row)}, runs)
        for i, field in ((0, 'before'), (0, 'counts'), (0, 'behavior_sha256'), (3, 'age'), (15, 'eligible'),
                         (31, 'flips'), (39, 'passes')):
            key = f'lane1/{i:04d}.ready.json'
            row = json.loads(files[key])
            lag = row['lag']
            if field == 'before':
                lag['before'] = 'c'*64
            elif field == 'counts':
                lag['counts'].reverse()
            elif field == 'behavior_sha256':
                lag[field] = row['log'][-4][field] = 'd'*64
            elif field == 'age':
                row['age'] = {}
            elif field == 'eligible':
                lag['eligible'] += 1
            elif field == 'flips':
                lag['flips'] = 119
            else:
                lag['passes'][1] = 'c'*64
            with self.subTest(field=field), self.assertRaises(ValueError):
                reader.detail(files | {key: json.dumps(row)}, panels, slot=0, course=course)

    def test_restart_omits_efficiency_and_checks_control_independence(self):
        devices, parents = self.pair(resumed=True)
        with patch.dict(devices[0]['controls'], past=devices[1]['controls']['past']):
            with self.assertRaisesRegex(ValueError, 'reused grid'):
                reader.summarize(devices, parents)
        result = reader.summarize(devices, parents)
        self.assertIsNone(result['pooled'])
        self.assertNotIn('pp_per_mean_gpu_hour', json.dumps(result['summary']))

    def test_protocol_reconstructs_both_arms_at_the_same_rate(self):
        with patch.object(plan, 'PLAN', 'a'*64), patch.object(plan, 'LAUNCH', 'b'*64):
            spec = reader.protocol()
            with patch.dict(plan.TREATMENT, {'lag-b': 1}), self.assertRaises(ValueError):
                reader.protocol()
        for name, seeds in plan.SEEDS.items():
            queue = dict(args=['.neural/'+name], worker='native', torch='test')
            for i, lane in enumerate(plan.LANES):
                filename = lane+'-workload.json'
                hashes = {filename: plan.WORKLOADS[f'{name}-{i}'], 'experiment.json': 'test', 'scratch.pt': name}
                identity, settings = bounded_replicates.worker(queue, hashes, lane, seeds[i], protocol=spec,
                                                               workload=filename)
                command = worker.command(Path('.neural')/name, i, seeds[i], spec.exe, False)
                self.assertEqual(identity['args'], [v.replace('\\', '/') for v in command])
                self.assertEqual(settings['lr'], 3e-6)


if __name__ == '__main__':
    unittest.main()
