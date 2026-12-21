"""Matched E1047 origins, physical registrations, independent tapes and paired grids."""
from dataclasses import replace
from functools import partial
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates
from cache_parents import WORKER
import context_results as reader
from context_results import base, digest, plan, schedule, worker
from context_rule import Course
from scorecard import FINAL
from test_forecast_results import panel
from test_tempo_results import receipt
from warm_results import paired_curves


class RunnerContext(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.multiple(plan, PLAN='a'*64, LAUNCH='b'*64))
        self.spec = reader.protocol()

    def test_qualified_assignments_and_lane_specific_workload_proof(self):
        self.assertEqual(base.study_for(plan.TARGET), self.spec)
        for name, seeds in plan.SEEDS.items():
            pins = {f'lane{i}-workload.json': schedule.WORKLOADS[f'{name}-{i}'] for i in range(2)}
            parent = digest(name.encode())
            hashes = {**pins, 'scratch.pt': parent, 'experiment.json': digest(b'{}')}
            course = SimpleNamespace(parents={name: dict(checkpoint=parent)})
            data = dict(files={'experiment.json': b'{}'}, hashes=hashes, queue=dict(args=[name], parent=parent),
                        slot=1, rounds=[None]*40, seed=seeds[1], perf=None, protocol=replace(self.spec, course=course),
                        seeds=plan.SEEDS, matched=True)
            # Correctly pinned training must reach the deliberately empty
            # experiment document. Any changed lineage must fail earlier.
            with self.assertRaisesRegex(ValueError, 'Changed duplex experiment'):
                base.verify_lane(**data)
            for change in (dict(matched=False), dict(seed=42, seeds=plan.SEEDS | {name: (42, 42)}),
                           dict(hashes=hashes | {'lane1-workload.json': pins['lane0-workload.json']}),
                           dict(hashes=hashes | {'scratch.pt': 'other'}, queue=dict(args=[name], parent='other'))):
                with self.assertRaisesRegex(ValueError, 'matched pilot'):
                    base.verify_lane(**(data | change))
            with patch.dict(schedule.REGISTRATIONS, {name+'-1': schedule.REGISTRATIONS[name+'-0']}):
                with self.assertRaisesRegex(ValueError, 'E1042'):
                    reader.protocol()

    def test_slot_one_uses_its_own_registrations_and_slot_zero_chance(self):
        key = 'context-a-1'
        # Minimal complete print vocabulary for the independent reader.
        pairs = [[dict(identity='corp', cards={str(i): 1}), dict(identity='runner', cards={})]
                 for i in range(432)]
        pairs[0][0]['cards'].update({str(i): 1 for i in range(432, 611)})
        raw = json.dumps(dict(rounds=[dict(seed='context-a-0/0/0', games=432, parallel=128, pairs=pairs)])).encode()
        pin = digest(json.dumps([pairs], separators=(',', ':')).encode())
        view = SimpleNamespace(WORKLOADS={key: digest(raw)}, REGISTRATIONS={key: pin})
        spec = replace(self.spec, rounds=1)
        rounds = base.schedule(raw, key, view, spec)
        self.assertEqual(rounds[0]['seed'], 'context-a-0/0/0')
        # Exercise the second, strict decoder in duplex_evidence too. A valid
        # slot-one experiment must reach the missing checkpoint evidence.
        name, parent = 'context-a', digest(b'parent')
        seeds = plan.SEEDS[name]
        pins = {'context-a-0': schedule.WORKLOADS['context-a-0'], key: digest(raw)}
        experiment = dict(parent=parent, initial=parent, workloads=pins, seeds=list(seeds),
                          profile='v9-pass', teacher_free=True, simultaneous=True)
        files = {'experiment.json': json.dumps(experiment).encode(), 'lane1-workload.json': raw}
        hashes = {k: digest(v) for k, v in files.items()}
        hashes.update({'scratch.pt': parent, 'lane0-workload.json': pins['context-a-0']})
        course = SimpleNamespace(parents={name: dict(checkpoint=parent)})
        with patch.dict(schedule.WORKLOADS, pins), self.assertRaisesRegex(ValueError, 'incomplete or stale'):
            base.verify_lane(files, hashes, dict(args=[name], parent=parent), 1, rounds, seeds[1], None,
                             protocol=replace(spec, course=course), seeds=plan.SEEDS, matched=True)
        view.REGISTRATIONS[key] = 'other'
        with self.assertRaisesRegex(ValueError, 'registration order'):
            base.schedule(raw, key, view, spec)
        wrong = raw.replace(b'context-a-0', b'context-a-1')
        view.WORKLOADS[key] = digest(wrong)
        with self.assertRaisesRegex(ValueError, 'training seed'):
            base.schedule(wrong, key, view, spec)

    def fixtures(self, slot):
        name = tuple(plan.SEEDS)[slot]
        parent = dict(checkpoint=digest(name.encode()), adam_steps=400000, worker=WORKER, rate=3e-6,
                      job='credit-'+name[-1], lane=slot, update=240)
        course = SimpleNamespace(previous=set(), parents={name: parent})
        course.assignment = partial(Course.assignment, course)
        files = {'study.json': b'{"resumed":true}'}
        panels = {'direct': panel(29)}
        for j, lane in enumerate(base.LANES):
            raw = (name+lane).encode()
            files[lane+'-workload.json'] = raw
            self.enterContext(patch.dict(schedule.WORKLOADS, {f'{name}-{j}': digest(raw)}))
            record = course.assignment(plan.SEEDS[name][j], lane, digest(raw))
            for i in range(40):
                stem = f'{lane}/{i:04d}'
                row = receipt(name, lane, i, record)
                row['shuffle']['state'] += j
                files[stem+'.ready.json'] = json.dumps(row).encode()
                files[stem+'.choices.json'] = json.dumps([[j]]*432).encode()
            for n in (16, 40):
                panels[f'{lane}-{n}'] = panel(n+(30-10*slot)*(j != slot))
        return name, files, panels, course

    def pair(self, *, resumed=False):
        devices, parents = [], {}
        for slot in (0, 1):
            name, files, panels, course = self.fixtures(slot)
            parents[name] = course.parents[name]['checkpoint']
            detail = reader.detail(files, panels, slot=slot, course=course)
            changes = {k: {} for k in ('16', '40', '16_to_40')}
            for lane in base.LANES:
                direct, mid, end = panels['direct'], panels[lane+'-16'], panels[lane+'-40']
                for label, pair in zip(changes, ((direct, mid), (direct, end), (mid, end)), strict=True):
                    changes[label][lane] = list(reader.heads.compare(*pair))
            rows = base.compare(panels, changes, plan.SEEDS[name])
            openings = {lane: {k: name+lane+k for k in ('rollout', 'actions', 'behavior')} for lane in base.LANES}
            stats = dict(games=17280, decisions=610*40, updates=40)
            devices.append(dict(slot=slot, job=name, seeds=plan.SEEDS[name], detail=detail, rows=rows,
                                initial=parents[name], midpoints={lane: name+lane+'16' for lane in base.LANES},
                                endpoints={lane: name+lane+'40' for lane in base.LANES},
                                controls={k: name+k for k in FINAL}, openings=openings,
                                training=dict.fromkeys(base.LANES, stats), resumed=resumed,
                                totals=None if resumed else dict(games=34560, seconds=1800, through_panels_s=2000)))
        return devices, parents

    def test_counterbalanced_effects_and_correlated_transfer_intervals(self):
        devices, parents = self.pair()
        with self.assertRaisesRegex(ValueError, 'unmatched opening'):
            paired_curves(devices, plan.SEEDS, parents)
        result = reader.summarize(devices, parents)
        self.assertEqual(result['games'], 69120)
        self.assertEqual(result['pooled']['mean_gpu_hours_per_learner'], .25)
        for slot, device in enumerate(devices):
            arm = device['detail']['training']['context']
            self.assertEqual(arm['lane'], base.LANES[1-slot])
            self.assertEqual(arm['adam_steps'], {'0': 400000, '16': 400064, '40': 400160})
            self.assertEqual(arm['registrations'], reader.qualified.FIELDS['context'][1])
        rows = {(r['update'], r['seat'], r['opponent']): r for r in result['summary']}
        hard = rows[40, 'corp', 'hard']
        self.assertEqual(hard['wins'], dict(parent=58, hard_control=0, control=80, context=130))
        self.assertEqual(hard['context_minus_control']['net_by_grid'], [30, 20])
        self.assertAlmostEqual(hard['vs_parent']['context']['pp_per_mean_gpu_hour'], 100)
        transfer = rows[40, 'corp', 'transfer']
        self.assertEqual(transfer['games'], 864)
        self.assertAlmostEqual(transfer['context_minus_control']['pp'], hard['context_minus_control']['pp'])
        for t, h in zip(transfer['context_minus_control']['paired95_pp'],
                        hard['context_minus_control']['paired95_pp'], strict=True):
            self.assertAlmostEqual(t, h)
        self.assertAlmostEqual(rows[40, 'runner', 'hard']['mean_pp'], -50*100/288)
        self.assertNotIn('_scores', json.dumps(result, allow_nan=False))

    def test_restarts_reused_tapes_grids_or_weights(self):
        devices, parents = self.pair(resumed=True)
        first, second = devices
        for field, key, value in (('openings', 'lane1', first['openings']['lane0']),
                                  ('controls', 'past', second['controls']['past']),
                                  ('midpoints', 'lane1', second['endpoints']['lane0'])):
            with patch.dict(first[field], {key: value}), self.assertRaises(ValueError):
                reader.summarize(devices, parents)
        result = reader.summarize(devices, parents)
        self.assertIsNone(result['pooled'])
        self.assertNotIn('pp_per_mean_gpu_hour', json.dumps(result['summary']))

    def test_worker_command_both_passes_and_parent_or_chance_drift(self):
        name, files, panels, course = self.fixtures(1)
        verify = partial(reader.detail, panels=panels, slot=1, course=course)
        runs = dict.fromkeys(base.LANES, dict(decisions=610*40))
        self.assertEqual(reader._coverage(files, runs)['lane0']['backward'], 160)
        for j, lane in enumerate(base.LANES):
            queue = dict(args=['.neural/'+name], worker='native', torch='test')
            filename = lane+'-workload.json'
            pin = schedule.WORKLOADS[f'{name}-{j}']
            hashes = {filename: pin, 'experiment.json': 'test', 'scratch.pt': name}
            seed = plan.SEEDS[name][j]
            identity, settings = bounded_replicates.worker(queue, hashes, lane, seed, protocol=self.spec,
                                                           workload=filename)
            command = worker.command(Path('.neural')/name, j, seed, self.spec.exe, False)
            self.assertEqual(identity['args'], [v.replace('\\', '/') for v in command])
            self.assertEqual(settings['lr'], 3e-6)
            key = f'{lane}/0021.ready.json'
            row = json.loads(files[key])
            timer = row['log'][-1]
            check = partial(bounded_replicates.check_boost_timer, timer, lane, 21, replace(self.spec, course=course),
                            seed=seed, workload=pin)
            check()
            with patch.dict(timer, effective_lr=6e-6), self.assertRaises(ValueError):
                check()
            for obj, field, change in ((row['referee'], 'seed', name+'-1/21/0'),
                                       (timer['warm_rate']['parent'], 'adam_steps', 1),
                                       (row['log'][-2]['ppo'], 'forecast', {})):
                with patch.dict(obj, {field: change}), self.assertRaises(ValueError):
                    verify(files | {key: json.dumps(row)})
            timer['ordered_ppo']['passes'][1]['backward'] = 1
            with self.assertRaises(ValueError):
                reader._coverage(files | {key: json.dumps(row)}, runs)


if __name__ == '__main__':
    unittest.main()
