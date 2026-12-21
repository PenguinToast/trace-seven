"""Matched rate evidence on synthetic 12 by 12 grids and streamed PPO markers."""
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
from scorecard import FINAL
import stream_epoch
import tempo_results as reader
from tempo_results import base, plan, worker
from tempo_rule import Course
from test_forecast_results import panel
from test_shared_epoch import marker


def receipt(name, lane, i, record):
    log = marker()
    log[0] = dict(verified=432, replayed=[], streamed=True)
    log[1].update(iteration=i, teacher_free=True, games=432)
    log[-2]['ppo'].update(entropy=.2, behavior_kl=.005, clip_fraction=.04)
    timer = log[-1]
    timer['shared']['library'] = stream_epoch.LIBRARIES['cuda']
    timer.update(warm_rate=record, effective_lr=record['rate'], rollout_s=.5, staging_s=.2,
                 credit_s=.01, save_s=.01, epochs_s=[.1, .1])
    stats = dict(frames=2, rows=432, cold=0, dynamic=0, indexed=432, indexed_bytes=432, upload_bytes=432)
    arena = dict(games=432, batches=2, neural_steps=432, upload_bytes=432)
    return dict(identity=dict(initial=record['parent']['checkpoint'], workload=record['workload'],
                              worker=record['parent']['worker']), log=log, shuffle={'state': i},
                stage=dict(carry=True, fallback=False, frames=2, rows=432), completed=None,
                referee=dict(seed=f'{name}-0/{i}/0', workers=12, direct=True),
                upload=dict(job=name, lane=lane, iteration=i, indexed=True, primary=stats, arena=arena))


class MatchedRates(unittest.TestCase):
    def fixtures(self, slot):
        from tempo_parents import WORKER
        name = tuple(plan.SEEDS)[slot]
        raw = name.encode()
        pin = reader.digest(raw)
        self.enterContext(patch.dict(plan.WORKLOADS, {f'{name}-{j}': pin for j in (0, 1)}))
        parent = dict(checkpoint=reader.digest(raw+b'parent'), adam_steps=400000, worker=WORKER, rate=3e-6)
        course = SimpleNamespace(previous=set(), parents={name: parent})
        course.assignment = partial(Course.assignment, course)
        files = {'study.json': b'{"resumed":true}'}
        panels = {'direct': panel(29)}
        for j, lane in enumerate(base.LANES):
            files[lane+'-workload.json'] = raw
            record = course.assignment(plan.SEEDS[name][j], lane, pin)
            for i in range(40):
                stem = f'{lane}/{i:04d}'
                files[stem+'.ready.json'] = json.dumps(receipt(name, lane, i, record)).encode()
                files[stem+'.choices.json'] = json.dumps([[1]]*432).encode()
            for n in (16, 40):
                panels[f'{lane}-{n}'] = panel(n+(30-10*slot)*(j != slot))
        return name, files, panels, course

    def pair(self, *, resumed=False):
        devices, parents = [], {}
        for slot in (0, 1):
            name, files, panels, course = self.fixtures(slot)
            parents[name] = course.parents[name]['checkpoint']
            detail = reader.detail(files, panels, slot=slot, course=course)
            recorded = {key: {} for key in ('16', '40', '16_to_40')}
            for lane in base.LANES:
                direct, mid, end = panels['direct'], panels[lane+'-16'], panels[lane+'-40']
                for label, pair in zip(recorded, ((direct, mid), (direct, end), (mid, end)), strict=True):
                    recorded[label][lane] = list(reader.heads.compare(*pair))
            rows = base.compare(panels, recorded, plan.SEEDS[name])
            def hashes(label):
                return {lane: name+lane+label for lane in base.LANES}
            opening = {k: name+k for k in ('rollout', 'actions', 'behavior')}
            stats = dict(games=17280, decisions=610*40, updates=40)
            devices.append(dict(slot=slot, job=name, seeds=plan.SEEDS[name], detail=detail, rows=rows,
                                initial=parents[name], midpoints=hashes('16'), endpoints=hashes('40'),
                                controls={k: name+k for k in FINAL}, openings=dict.fromkeys(base.LANES, opening),
                                training=dict.fromkeys(base.LANES, stats), resumed=resumed,
                                totals=None if resumed else dict(games=34560, seconds=1800, through_panels_s=2000)))
        return devices, parents

    def test_reversed_lanes_intervals_and_control_reuse(self):
        result = reader.summarize(*self.pair())
        self.assertEqual(result['pooled']['games_per_gpu_hour'], 69120)
        self.assertEqual(result['pooled']['mean_gpu_hours_per_learner'], .25)
        for i, d in enumerate(result['devices']):
            fast = d['detail']['training']['fast']
            self.assertEqual(fast['lane'], base.LANES[1-i])
            self.assertEqual(fast['rate'], 6e-6)
            self.assertEqual(fast['adam_steps'], {'0': 400000, '16': 400064, '40': 400160})
            self.assertEqual(fast['epoch2']['40']['choices'], 24*610)
        by_key = {(r['update'], r['seat'], r['opponent']): r for r in result['summary']}
        hard = by_key[40, 'corp', 'hard']
        self.assertEqual(hard['wins'], dict(parent=58, hard_control=0, base=80, fast=130))
        self.assertEqual(hard['fast_minus_base']['net_by_grid'], [30, 20])
        self.assertAlmostEqual(hard['vs_parent']['fast']['pp_per_mean_gpu_hour'], 100)
        self.assertNotIn('pp_per_mean_gpu_hour', by_key[16, 'corp', 'hard']['fast_minus_base'])
        transfer = by_key[40, 'corp', 'transfer']
        self.assertEqual(transfer['games'], 864)
        self.assertEqual(transfer['fast_minus_base']['net_by_grid'], [90, 60])
        # Three perfectly correlated transfer outcomes do not lower the interval width.
        for t, h in zip(transfer['fast_minus_base']['paired95_pp'], hard['fast_minus_base']['paired95_pp'],
                        strict=True):
            self.assertAlmostEqual(t, h)
        self.assertAlmostEqual(by_key[40, 'runner', 'transfer']['mean_pp'], -50*100/288)
        self.assertNotIn('_scores', json.dumps(result, allow_nan=False))

    def test_restarts_suppress_clocks_and_independent_grids_are_mandatory(self):
        devices, parents = self.pair(resumed=True)
        devices[0]['controls']['past'] = devices[1]['controls']['past']
        with self.assertRaisesRegex(ValueError, 'reused grid'):
            reader.summarize(devices, parents)
        devices[0]['controls']['past'] = 'original'
        result = reader.summarize(devices, parents)
        self.assertIsNone(result['pooled'])
        self.assertNotIn('pp_per_mean_gpu_hour', json.dumps(result['summary']))

    def test_unmatched_opening_shuffle_is_rejected(self):
        _, files, panels, course = self.fixtures(0)
        key = 'lane0/0000.ready.json'
        row = json.loads(files[key])
        row['shuffle']['state'] += 1
        files[key] = json.dumps(row).encode()
        with self.assertRaisesRegex(ValueError, 'opening'):
            reader.detail(files, panels, slot=0, course=course)

    def test_terminal_reader_matches_worker_command_in_both_orders(self):
        with patch.object(plan, 'PLAN', 'a'*64), patch.object(plan, 'LAUNCH', 'b'*64):
            spec = reader.protocol()
        for name, seeds in plan.SEEDS.items():
            queue = dict(args=['.neural/'+name], worker='native', torch='test')
            for i, lane in enumerate(base.LANES):
                filename = lane+'-workload.json'
                hashes = {filename: plan.WORKLOADS[f'{name}-{i}'], 'experiment.json': 'test', 'scratch.pt': name}
                identity, settings = bounded_replicates.worker(queue, hashes, lane, seeds[i], protocol=spec,
                                                               workload=filename)
                command = worker.command(Path('.neural')/name, i, seeds[i], spec.exe, False)
                self.assertEqual(identity['args'], [v.replace('\\', '/') for v in command])
                self.assertEqual(settings['lr'], 6e-6 if plan.TREATMENT[name] == i else 3e-6)

    def test_coverage_inherits_two_pass_checks_and_rates_cannot_drift(self):
        name, files, _, course = self.fixtures(1)
        runs = dict.fromkeys(base.LANES, dict(decisions=610*40))
        self.assertEqual(reader._coverage(files, runs)['lane0']['backward'], 160)
        key = 'lane0/0021.ready.json'
        row = json.loads(files[key])
        timer = row['log'][-1]
        with patch.object(plan, 'PLAN', 'a'*64), patch.object(plan, 'LAUNCH', 'b'*64):
            spec = replace(reader.protocol(), course=course)
        check = partial(bounded_replicates.check_boost_timer, timer, 'lane0', 21, spec,
                        seed=1523, workload=timer['warm_rate']['workload'])
        check()
        timer['effective_lr'] = timer['warm_rate']['rate'] = 3e-6
        with self.assertRaises(ValueError):
            check()
        with self.assertRaisesRegex(ValueError, 'assignment'):
            reader.training(files | {key: json.dumps(row)}, course, name, 'lane0', 6e-6)
        timer['effective_lr'] = timer['warm_rate']['rate'] = 6e-6
        row['log'][-3]['ppo']['forecast'] = {}
        with self.assertRaisesRegex(ValueError, 'supervision'):
            reader.training(files | {key: json.dumps(row)}, course, name, 'lane0', 6e-6)
        timer['ordered_ppo']['passes'][1]['backward'] = 1
        with self.assertRaises(ValueError):
            reader._coverage(files | {key: json.dumps(row)}, runs)


if __name__ == '__main__':
    unittest.main()
