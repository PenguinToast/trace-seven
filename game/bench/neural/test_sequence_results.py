"""E1276. Synthetic dual-grid evidence for detached vs shared order prediction."""
from functools import partial
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates
from dual_report import digest
import sequence_parents
import sequence_results as reader
from sequence_results import plan, worker
from sequence_rule import Course
from span_window import _bind
from test_forecast_results import panel
import test_tempo_results as fixtures


def marker(job, lane, i, record):
    row = fixtures.receipt(job, lane, i, record)
    row['identity']['worker'] = worker.OVERLAY['native.py']
    log = row['log']
    log[-4].update(rollout_sha256=digest(f'{job}/{i}'.encode()), behavior_sha256=digest(f'{job}/b{i}'.encode()))
    stats = dict(events=116, roots=67, multiple=13, matched=6, classes=48, varying=2, nonzero=4,
                 sha256='6'*64)
    log[-1]['future_labels'] = dict(games=432, lessons=2, rows=1030, menus_sha256='7'*64, stats=stats,
                                    corp=dict(voluntary=300, eligible=0), runner=dict(voluntary=310, eligible=67))
    for epoch, steps in zip(log[-3:-1], (2, 4), strict=True):
        epoch['ppo']['forecast'] = dict(mode=record['forecast'], eligible=67, squared_error=2.,
                                        zero_error=3., steps=4*i+steps)
    return row


class Sequence(unittest.TestCase):
    pair = _bind(fixtures.MatchedRates.pair, plan=plan,
                 reader=SimpleNamespace(detail=reader.detail, heads=reader.paired.heads))

    def fixtures(self, slot):
        name = tuple(plan.SEEDS)[slot]
        raw = name.encode()
        pin = digest(raw)
        self.enterContext(patch.dict(plan.WORKLOADS, {f'{name}-{j}': pin for j in (0, 1)}))
        parent = dict(checkpoint=digest(raw+b'parent'), adam_steps=400000, worker=sequence_parents.WORKER,
                      rate=3e-6)
        course = SimpleNamespace(previous=set(), parents={name: parent})
        course.assignment = partial(Course.assignment, course)
        files = {'study.json': b'{"resumed":true}'}
        panels = {'direct': panel(29)}
        for j, lane in enumerate(plan.LANES):
            files[lane+'-workload.json'] = raw
            record = course.assignment(plan.SEEDS[name][j], lane, pin)
            for i in range(40):
                stem = f'{lane}/{i:04d}'
                files[stem+'.ready.json'] = json.dumps(marker(name, lane, i, record)).encode()
                files[stem+'.choices.json'] = json.dumps([[1]]*432).encode()
            panels[lane+'-16'] = panel(20+10*(j != slot))
            panels[lane+'-40'] = panel(40+(30-10*slot)*(j == slot))
        return name, files, panels, course

    def test_shared_and_probe_reverse_with_identical_labels_and_rates(self):
        result = reader.summarize(*self.pair())
        self.assertNotIn('fast', json.dumps(result, allow_nan=False))
        self.assertEqual(result['games'], 69120)
        for i, device in enumerate(result['devices']):
            arms = device['detail']['training']
            for k, slot, mode in (('base', i, 'probe'), ('sequence', 1-i, 'shared')):
                row = arms[k]
                self.assertEqual((row['lane'], row['rate'], row['mode']), (plan.LANES[slot], 3e-6, mode))
                self.assertEqual(row['adam_steps'], {'0': 400000, '16': 400064, '40': 400160})
                labels = row['epoch2']['40']['forecast']
                self.assertEqual(labels['steps'], 160)
                self.assertEqual(labels['order']['nonzero'], 24*4)
                self.assertEqual(labels['order']['roots'], 24*67)
                self.assertEqual(labels['by_seat']['corp']['eligible'], 0)
                self.assertAlmostEqual(labels['mean_squared_distance'], 2/67)
        rows = {(r['update'], r['seat'], r['opponent']): r for r in result['summary']}
        hard = rows[40, 'runner', 'hard']
        self.assertEqual(hard['wins'], dict(parent=230, hard_control=288, base=158, sequence=208))
        self.assertEqual(hard['sequence_minus_base']['net_by_grid'], [30, 20])
        transfer = rows[40, 'runner', 'transfer']
        self.assertEqual(transfer['games'], 864)
        self.assertEqual(transfer['sequence_minus_base']['net_by_grid'], [90, 60])
        # Three perfectly correlated opponents must not narrow the interval.
        for x, y in zip(transfer['sequence_minus_base']['paired95_pp'], hard['sequence_minus_base']['paired95_pp'],
                        strict=True):
            self.assertAlmostEqual(x, y)
        self.assertIn('pp_per_mean_gpu_hour', transfer['sequence_minus_base'])
        self.assertNotIn('pp_per_mean_gpu_hour', rows[16, 'runner', 'hard']['sequence_minus_base'])
        self.assertEqual(result['pooled']['mean_gpu_hours_per_learner'], .25)
        self.assertGreater(result['pooled']['games_per_gpu_hour'], result['pooled']['through_panels_games_h'])
        self.assertTrue(result['replication']['passes'])
        self.assertTrue(result['replication']['corp_transfer_loss'])
        self.assertEqual(result['replication']['transfer_reversals'], ['corp', 'runner'])

    def test_gate_requires_complete_transfer_evidence_not_hard(self):
        rows = reader.summarize(*self.pair())['summary']
        with self.assertRaises(ValueError):
            reader.replication(rows[:-1])
        runner = {r['opponent']: r['sequence_minus_base'] for r in rows
                  if r['update'] == 40 and r['seat'] == 'runner'}
        runner['hard']['pp'] = -70
        self.assertTrue(reader.replication(rows)['passes'])
        for bounds in (None, [0., 15.], [-.01, 15.]):
            with patch.dict(runner['transfer'], paired95_pp=bounds):
                self.assertFalse(reader.replication(rows)['passes'])
        for key in ('medium', 'guarded', 'past', 'transfer'):
            runner[key]['net_by_grid'] = [45, 0] if key != 'transfer' else [135, 0]
        self.assertFalse(reader.replication(rows)['passes'])
        for key in ('guarded', 'past'):
            runner[key].update(net_by_grid=[0, 0], pp=0)
        runner['medium']['net_by_grid'] = runner['transfer']['net_by_grid'] = [45, 20]
        self.assertFalse(reader.replication(rows)['passes'])

    def test_changed_opening_or_auxiliary_certificate_fails(self):
        _, files, panels, course = self.fixtures(0)
        coverage = reader._coverage(files, dict.fromkeys(plan.LANES, dict(decisions=610*40)))
        self.assertEqual(coverage['lane1']['backward'], 160)
        with self.assertRaisesRegex(ValueError, 'opening inputs'):
            reader.detail(files | {'lane1/0000.choices.json': json.dumps([[2]]*432).encode()},
                          panels, slot=0, course=course)
        for i, field in ((0, 'labels'), (0, 'behavior'), (0, 'shuffle'), (7, 'mode'), (8, 'steps'),
                         (32, 'coverage'), (16, 'mixed'), (30, 'rate'), (23, 'parent'), (39, 'eligibility')):
            key = f'lane1/{i:04d}.ready.json'
            row = json.loads(files[key])
            timer = row['log'][-1]
            if field == 'labels':
                timer['future_labels']['stats']['sha256'] = 'b'*64
            elif field == 'behavior':
                row['log'][-4]['behavior_sha256'] = 'b'*64
            elif field == 'shuffle':
                row['shuffle']['state'] += 1
            elif field == 'mode':
                timer['warm_rate']['forecast'] = 'probe'
            elif field == 'steps':
                for entry in row['log'][-3:-1]:
                    entry['ppo']['forecast']['steps'] += 1
            elif field == 'coverage':
                timer['future_labels']['stats']['roots'] += 1
            elif field == 'mixed':
                row['stitch'] = {}
            elif field == 'rate':
                timer['effective_lr'] = 6e-6
            elif field == 'parent':
                row['identity']['initial'] = digest(b'different parent')
            else:
                timer['future_labels']['corp']['eligible'] = 1
            with self.subTest(field=field), self.assertRaises(ValueError):
                reader.detail(files | {key: json.dumps(row)}, panels, slot=0, course=course)

    def test_resumes_omit_clocks_and_still_require_distinct_grids(self):
        devices, parents = self.pair(resumed=True)
        with patch.dict(devices[0]['controls'], past=devices[1]['controls']['past']):
            with self.assertRaisesRegex(ValueError, 'reused grid'):
                reader.summarize(devices, parents)
        result = reader.summarize(devices, parents)
        self.assertIsNone(result['pooled'])
        self.assertNotIn('pp_per_mean_gpu_hour', json.dumps(result['summary']))

    def test_worker_commands_and_sealed_assignment(self):
        with patch.object(plan, 'PLAN', 'a'*64), patch.object(plan, 'LAUNCH', 'b'*64):
            spec = reader.protocol()
            with patch.dict(plan.TREATMENT, {'sequence-b': 1}), self.assertRaises(ValueError):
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
