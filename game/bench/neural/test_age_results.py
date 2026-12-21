"""E1115. Check a matched four-learner result with known opening-level effects."""
from functools import partial
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import age_gate
import age_parents
import age_results as reader
from age_results import plan, worker
from age_rule import Course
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
    enabled = age_gate.assignment(slot, index)
    counts = [1]*432
    after = ('b' if enabled else 'a')*64
    row['age'] = dict(device=slot, slot=index, iteration=i, enabled=enabled, counts=counts,
                      corp=update['decisions']-sum(counts), changed=sum(counts) if enabled else 0,
                      before='a'*64, after=after, passes=[after]*2, rollout_sha256=update['rollout_sha256'],
                      behavior_sha256=update['behavior_sha256'], **age_gate.summary(counts, enabled))
    return row


class MatchedAge(unittest.TestCase):
    # Reuse the historical pairing fixture to build the ordinary, independently
    # scored parental panels and controls around the actual E1115 detail reader.
    pair = _bind(fixtures.MatchedRates.pair, plan=plan,
                 reader=SimpleNamespace(detail=reader.detail, heads=reader.paired.heads))

    def fixtures(self, slot):
        job = tuple(plan.SEEDS)[slot]
        raw = job.encode()
        pin = digest(raw)
        self.enterContext(patch.dict(plan.WORKLOADS, {f'{job}-{j}': pin for j in (0, 1)}))
        parent = dict(checkpoint=digest(raw+b'parent'), adam_steps=400000, worker=age_parents.WORKER, rate=3e-6)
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
            arm = device['detail']['training']['age']
            self.assertEqual(arm['lane'], plan.LANES[1-i])
            self.assertEqual(arm['rate'], device['detail']['training']['base']['rate'])
            self.assertEqual(arm['adam_steps'], {'0': 400000, '16': 400064, '40': 400160})
            self.assertEqual(arm['clock']['changed'], 40*432)
            self.assertEqual(device['detail']['training']['base']['clock']['changed'], 0)
            self.assertAlmostEqual(arm['clock']['mean_weight'], age_gate.SCALE)
        rows = {(r['update'], r['seat'], r['opponent']): r for r in report['summary']}
        hard = rows[40, 'runner', 'hard']
        self.assertEqual(hard['wins'], dict(parent=230, hard_control=288, base=158, age=208))
        self.assertEqual(hard['age_minus_base']['net_by_grid'], [30, 20])
        transfer = rows[40, 'runner', 'transfer']
        self.assertEqual(transfer['games'], 864)
        self.assertEqual(transfer['age_minus_base']['net_by_grid'], [90, 60])
        for x, y in zip(transfer['age_minus_base']['paired95_pp'], hard['age_minus_base']['paired95_pp'],
                        strict=True):
            self.assertAlmostEqual(x, y)
        self.assertIn('pp_per_mean_gpu_hour', transfer['age_minus_base'])
        self.assertNotIn('pp_per_mean_gpu_hour', rows[16, 'runner', 'hard']['age_minus_base'])
        self.assertTrue(report['replication']['passes'])
        self.assertTrue(report['replication']['corp_transfer_loss'])
        self.assertEqual(report['replication']['transfer_reversals'], ['corp', 'runner'])

    def test_hard_and_one_good_rival_cannot_carry_the_primary_screen(self):
        rows = reader.summarize(*self.pair())['summary']
        runner = {r['opponent']: r['age_minus_base'] for r in rows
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
        for i, field in ((0, 'before'), (0, 'behavior_sha256'), (0, 'counts'), (0, 'shuffle'),
                         (27, 'rate'), (19, 'placement'), (36, 'passes')):
            key = f'lane1/{i:04d}.ready.json'
            row = json.loads(files[key])
            if field == 'before':
                row['age']['before'] = 'c'*64
            elif field == 'behavior_sha256':
                row['age'][field] = row['log'][-4][field] = 'd'*64
            elif field == 'counts':
                row['age']['counts'][:2] = [0, 2]
                row['age'].update(age_gate.summary(row['age']['counts'], True))
            elif field == 'shuffle':
                row['shuffle']['state'] += 1
            elif field == 'rate':
                row['log'][-1]['effective_lr'] = 6e-6
            elif field == 'placement':
                row[field] = {}
            else:
                row['age']['passes'][1] = 'a'*64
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
