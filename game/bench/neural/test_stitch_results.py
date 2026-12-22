"""E1259. Check a matched four-learner result with known opening-level effects."""
from functools import partial
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_stitch_gate import fixture
import stitch_parents
import stitch_results as reader
from stitch_results import plan, worker
from stitch_rule import Course
import bounded_replicates
from dual_report import digest
from span_window import _bind
from test_forecast_results import panel
import test_tempo_results as fixtures
from test_tempo_results import receipt


def marker(job, slot, lane, i, record):
    row = receipt(job, lane, i, record)
    update = row['log'][-4]
    update.update(rollout_sha256=digest(f'{job}/{i}'.encode()), behavior_sha256=digest(f'{job}/b{i}'.encode()))
    index = plan.LANES.index(lane)
    row['stitch'] = fixture(slot, index, i, row['log'])
    return row


class MatchedStitch(unittest.TestCase):
    # Reuse the historical pairing fixture to build the ordinary, independently
    # scored parental panels and controls around the actual E1259 detail reader.
    pair = _bind(fixtures.MatchedRates.pair, plan=plan,
                 reader=SimpleNamespace(detail=reader.detail, heads=reader.paired.heads))

    def fixtures(self, slot):
        job = tuple(plan.SEEDS)[slot]
        raw = job.encode()
        pin = digest(raw)
        self.enterContext(patch.dict(plan.WORKLOADS, {f'{job}-{j}': pin for j in (0, 1)}))
        parent = dict(checkpoint=digest(raw+b'parent'), adam_steps=400000, worker=stitch_parents.WORKER, rate=3e-6)
        course = SimpleNamespace(previous=set(), parents={job: parent})
        course.assignment = partial(Course.assignment, course)
        files = {'study.json': b'{"resumed":true}'}
        panels = {'direct': panel(29)}
        for j, lane in enumerate(plan.LANES):
            files[lane+'-workload.json'] = raw
            record = course.assignment(plan.SEEDS[job][j], lane, pin)
            for i in range(40):
                stem = f'{lane}/{i:04d}'
                files[stem+'.ready.json'] = json.dumps(marker(job, slot, lane, i, record)).encode()
                files[stem+'.choices.json'] = json.dumps([[1]]*432).encode()
            panels[lane+'-16'] = panel(20+10*(j != slot))
            panels[lane+'-40'] = panel(40+(30-10*slot)*(j == slot))
        return job, files, panels, course

    def test_treatment_reverses_across_grids_and_rivals_share_the_opening(self):
        report = reader.summarize(*self.pair())
        self.assertNotIn('fast', json.dumps(report, allow_nan=False))
        self.assertEqual(report['games'], 69120)
        for i, device in enumerate(report['devices']):
            arm = device['detail']['training']['stitch']
            self.assertEqual(arm['lane'], plan.LANES[1-i])
            self.assertEqual(arm['rate'], device['detail']['training']['base']['rate'])
            self.assertEqual(arm['adam_steps'], {'0': 400000, '16': 400064, '40': 400160})
            base = device['detail']['training']['base']['memory']
            self.assertTrue(arm['memory']['enabled'])
            self.assertFalse(base['enabled'])
            self.assertEqual(arm['memory']['passes'], 80)
            self.assertEqual(base['cuts'], base['short'])
            self.assertEqual(arm['memory']['cuts'], arm['memory']['round'])
        rows = {(r['update'], r['seat'], r['opponent']): r for r in report['summary']}
        hard = rows[40, 'runner', 'hard']
        self.assertEqual(hard['wins'], dict(parent=230, hard_control=288, base=158, stitch=208))
        self.assertEqual(hard['stitch_minus_base']['net_by_grid'], [30, 20])
        transfer = rows[40, 'runner', 'transfer']
        self.assertEqual(transfer['games'], 864)
        self.assertEqual(transfer['stitch_minus_base']['net_by_grid'], [90, 60])
        for x, y in zip(transfer['stitch_minus_base']['paired95_pp'], hard['stitch_minus_base']['paired95_pp'],
                        strict=True):
            self.assertAlmostEqual(x, y)
        self.assertIn('pp_per_mean_gpu_hour', transfer['stitch_minus_base'])
        self.assertNotIn('pp_per_mean_gpu_hour', rows[16, 'runner', 'hard']['stitch_minus_base'])
        self.assertTrue(report['replication']['passes'])
        self.assertTrue(report['replication']['corp_transfer_loss'])
        self.assertEqual(report['replication']['transfer_reversals'], ['corp', 'runner'])

    def test_hard_and_one_good_rival_cannot_carry_the_primary_screen(self):
        rows = reader.summarize(*self.pair())['summary']
        runner = {r['opponent']: r['stitch_minus_base'] for r in rows
                  if r['update'] == 40 and r['seat'] == 'runner'}
        runner['hard']['pp'] = -70
        self.assertTrue(reader.replication(rows)['passes'])
        transfer = runner['transfer']
        for bounds in (None, [0., 15.], [-.01, 15.]):
            with patch.dict(transfer, paired95_pp=bounds):
                self.assertFalse(reader.replication(rows)['passes'])
        for k in ('medium', 'guarded', 'past', 'transfer'):
            runner[k]['net_by_grid'] = [45, 0] if k != 'transfer' else [135, 0]
        self.assertFalse(reader.replication(rows)['passes'])
        for k in ('guarded', 'past'):
            runner[k].update(net_by_grid=[0, 0], pp=0)
        runner['medium']['net_by_grid'] = transfer['net_by_grid'] = [45, 20]
        self.assertFalse(reader.replication(rows)['passes'])

    def test_perturbed_opening_or_changed_recipe_fails(self):
        job, files, panels, course = self.fixtures(0)
        self.assertEqual(reader._coverage(files, dict.fromkeys(plan.LANES, dict(decisions=610*40)))
                         ['lane1']['backward'], 160)
        with self.assertRaisesRegex(ValueError, 'opening inputs'):
            reader.detail(files | {'lane1/0000.choices.json': json.dumps([[2]]*432).encode()},
                          panels, slot=0, course=course)
        for i, field in ((0, 'order'), (0, 'behavior_sha256'), (0, 'shuffle'),
                         (27, 'rate'), (19, 'placement'), (21, 'age'), (11, 'parent'), (36, 'passes')):
            key = f'lane1/{i:04d}.ready.json'
            row = json.loads(files[key])
            if field == 'order':
                row['stitch']['passes'][1]['order'] = digest(b'different ordering')
            elif field == 'behavior_sha256':
                row['stitch'][field] = row['log'][-4][field] = 'd'*64
            elif field == 'shuffle':
                row['shuffle']['state'] += 1
            elif field == 'rate':
                row['log'][-1]['effective_lr'] = 6e-6
            elif field == 'parent':
                row['identity']['initial'] = digest(b'different parent')
            elif field in ('age', 'placement'):
                row[field] = {}
            else:
                row['stitch']['passes'].pop()
            with self.subTest(field=field), self.assertRaises(ValueError):
                reader.detail(files | {key: json.dumps(row)}, panels, slot=0, course=course)

    def test_restarts_drop_efficiency_and_do_not_relax_control_checks(self):
        devices, parents = self.pair(resumed=True)
        with patch.dict(devices[0]['controls'], past=devices[1]['controls']['past']):
            with self.assertRaisesRegex(ValueError, 'reused grid'):
                reader.summarize(devices, parents)
        result = reader.summarize(devices, parents)
        self.assertIsNone(result['pooled'])
        self.assertNotIn('pp_per_mean_gpu_hour', json.dumps(result['summary']))

    def test_shared_reader_reconstructs_both_commands_at_fixed_rate(self):
        with patch.object(plan, 'PLAN', 'a'*64), patch.object(plan, 'LAUNCH', 'b'*64):
            spec = reader.protocol()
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
