"""E1010. Synthetic matched panels, audited replay chains and worker settings."""
from dataclasses import replace
from functools import partial
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import anchor_results as reader
from anchor_results import base, plan, rule, worker
import bounded_replicates
from scorecard import FINAL
from test_forecast_results import panel
from test_tempo_results import receipt


def seal(value):
    return reader.digest(value.encode())


class MatchedReplay(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.multiple(plan, PLAN='a'*64, LAUNCH='b'*64))

    def test_both_jobs_check_the_replay_course_before_reading_any_tape(self):
        for job, seeds in plan.SEEDS.items():
            parent = seal(job+'parent')
            course = SimpleNamespace(parents={job: dict(checkpoint=parent)})
            spec = replace(reader.protocol(), course=course)
            workload = {f'lane{i}-workload.json': plan.WORKLOADS[f'{job}-{i}'] for i in range(2)}
            hashes = {'scratch.pt': parent, **workload, 'experiment.json': seal('{}')}
            data = dict(files={'experiment.json': b'{}'}, hashes=hashes, queue=dict(args=[job], parent=parent),
                        slot=0, rounds=[None]*40, seed=seeds[0], perf=None, protocol=spec,
                        seeds=plan.SEEDS, matched=True)
            # A correctly pinned pilot must reach the (intentionally empty)
            # experiment record. All mismatches must fail earlier.
            with self.subTest(job=job), self.assertRaisesRegex(ValueError, 'Changed duplex experiment'):
                base.verify_lane(**data)
            wrong = dict(plan.SEEDS, **{job: (42, 42)})
            for change in (dict(matched=False), dict(seed=42, seeds=wrong),
                           dict(hashes=hashes | {'lane1-workload.json': seal('other')}),
                           dict(hashes=hashes | {'scratch.pt': seal('other')},
                                queue=dict(args=[job], parent=seal('other')))):
                with self.subTest(job=job, keys=list(change)), self.assertRaisesRegex(ValueError, 'matched pilot'):
                    base.verify_lane(**(data | change))

    def fixtures(self, slot):
        name = tuple(plan.SEEDS)[slot]
        raw = name.encode()
        pin = reader.digest(raw)
        self.enterContext(patch.dict(plan.WORKLOADS, {f'{name}-{j}': pin for j in (0, 1)}))
        parent = dict(checkpoint=seal(name+'parent'), adam_steps=400000, worker=worker.parents.original.WORKER,
                      rate=3e-6)
        course = SimpleNamespace(previous=set(), parents={name: parent})
        course.assignment = partial(rule.Course.assignment, course)
        files = {'study.json': b'{"resumed":true}'}
        panels = {'direct': panel(29)}
        for j, lane in enumerate(base.LANES):
            files[lane+'-workload.json'] = raw
            record = course.assignment(plan.SEEDS[name][j], lane, pin)
            prior = parent['checkpoint']
            beta = rule.coefficient(name, j)
            for i in range(plan.ROUNDS):
                stem = f'{lane}/{i:04d}'
                row = receipt(name, lane, i, record)
                row['identity']['worker'] = worker.parents.WORKER
                # The first update draws no past blocks. The two siblings
                # produce the same opening snapshot before they diverge.
                current = f'{name}/{i}' if i == 0 else f'{name}/{stem}'
                checked = [dict(deal=0, digest=seal(current+'accepted'))]
                audit = worker.parents.canonical(dict(checked=checked, streamed=True, disputed=[], replayed=[]))
                weight = seal(name+stem+'weight')
                row['files'] = {'.pt': weight, '.audit.json': reader.digest(audit)}
                epoch = dict(steps=2, coefficient=beta, scale=min(i, 8)/8, blocks=min(i, 8)*16,
                             costs=[.01, .03] if i else [])
                row['log'][-1]['history'] = dict(cursor=i+1, beta=beta, size=100+i, parent=prior,
                    sha256=seal(current+'history'), verdict=reader.digest(worker.parents.canonical(checked)),
                    passes=[epoch, epoch])
                files[stem+'.ready.json'] = json.dumps(row).encode()
                files[stem+'.audit.json'] = audit
                files[stem+'.choices.json'] = json.dumps([[1]]*432).encode()
                prior = weight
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
            opening = {k: name+k for k in ('rollout', 'actions', 'behavior')}
            stats = dict(games=17280, decisions=610*40, updates=40)
            devices.append(dict(slot=slot, job=name, seeds=plan.SEEDS[name], detail=detail, rows=rows,
                                initial=parents[name], midpoints={lane: name+lane+'16' for lane in base.LANES},
                                endpoints={lane: name+lane+'40' for lane in base.LANES},
                                controls={k: name+k for k in FINAL}, openings=dict.fromkeys(base.LANES, opening),
                                training=dict.fromkeys(base.LANES, stats), resumed=resumed,
                                totals=None if resumed else dict(games=34560, seconds=1800, through_panels_s=2000)))
        return devices, parents

    def test_reversed_slots_history_costs_and_conditional_intervals(self):
        result = reader.summarize(*self.pair())
        self.assertEqual(result['pooled']['games_per_gpu_hour'], 69120)
        self.assertEqual(result['pooled']['mean_gpu_hours_per_learner'], .25)
        self.assertEqual(result['games'], 69120)
        for i, d in enumerate(result['devices']):
            training = d['detail']['training']
            self.assertEqual(training['replay']['lane'], base.LANES[1-i])
            self.assertEqual(training['replay']['beta'], .03)
            self.assertEqual(training['base']['beta'], 0.)
            for run in training.values():
                self.assertEqual(run['rate'], 3e-6)
                self.assertEqual(run['adam_steps'], {'0': 400000, '16': 400064, '40': 400160})
                self.assertEqual(run['epoch2']['40']['choices'], 24*610)
                self.assertEqual(run['history']['16']['refreshes'], 60)
                self.assertEqual(run['history']['40']['last_bytes'], 139)
                self.assertEqual(run['history']['40']['blocks'], 24*2*128)
                self.assertAlmostEqual(run['history']['40']['mean_kl'], .02)
        cells = {(r['update'], r['seat'], r['opponent']): r for r in result['summary']}
        hard = cells[40, 'corp', 'hard']
        self.assertEqual(hard['wins'], dict(parent=58, hard_control=0, base=80, replay=130))
        gap = hard['replay_minus_base']
        self.assertEqual(gap['net_by_grid'], [30, 20])
        self.assertAlmostEqual(gap['pp_per_1000_games'], (50/288*100)*1000/17280)
        self.assertAlmostEqual(hard['vs_parent']['replay']['pp_per_mean_gpu_hour'], 100)
        self.assertNotIn('pp_per_mean_gpu_hour', cells[16, 'corp', 'hard']['replay_minus_base'])
        transfer = cells[40, 'corp', 'transfer']
        self.assertEqual(transfer['games'], 864)
        # Perfectly correlated outcomes for three opponents give one independent contrast.
        for t, h in zip(transfer['replay_minus_base']['paired95_pp'], gap['paired95_pp'], strict=True):
            self.assertAlmostEqual(t, h)
        for rival in (*FINAL, 'transfer'):
            self.assertAlmostEqual(cells[40, 'runner', rival]['mean_pp'], -50*100/288)
        output = json.dumps(result, allow_nan=False).lower()
        for forbidden in ('_scores', 'fast', '6e-06'):
            self.assertNotIn(forbidden, output)

    def test_restarts_omit_timing_and_reject_reused_deals(self):
        devices, parents = self.pair(resumed=True)
        devices[0]['controls']['past'] = devices[1]['controls']['past']
        with self.assertRaisesRegex(ValueError, 'reused grid'):
            reader.summarize(devices, parents)
        devices[0]['controls']['past'] = 'original'
        result = reader.summarize(devices, parents)
        self.assertIsNone(result['pooled'])
        self.assertNotIn('gpu_hour', json.dumps(result['summary']))

    def test_reject_changed_openings_history_and_checkpoint_chain(self):
        _, files, panels, course = self.fixtures(0)
        for kind, i in [('shuffle', 0), ('sha256', 0), ('parent', 21), ('verdict', 21), ('beta', 24),
                        ('steps', 39), ('costs', 9), ('size', 22), ('blocks', 1)]:
            key = f'lane1/{i:04d}.ready.json'
            row = json.loads(files[key])
            history = row['log'][-1]['history']
            if kind == 'shuffle':
                row['shuffle']['state'] += 1
            elif kind in ('sha256', 'parent', 'verdict'):
                history[kind] = seal('foreign')
            elif kind in ('steps', 'blocks', 'costs'):
                history['passes'][1][kind] = [] if kind == 'costs' else 0
            else:
                history[kind] = 0.
            with self.subTest(kind=kind), self.assertRaises(ValueError):
                reader.detail(files | {key: json.dumps(row)}, panels, slot=0, course=course)

    def test_worker_coverage_and_constant_rate_on_both_arms(self):
        name, files, _, course = self.fixtures(1)
        spec = replace(reader.protocol(), course=course)
        runs = dict.fromkeys(base.LANES, dict(decisions=610*40))
        self.assertEqual(reader._coverage(files, runs)['lane0']['backward'], 160)
        for slot, lane in enumerate(base.LANES):
            key = f'{lane}/0021.ready.json'
            row = json.loads(files[key])
            timer = row['log'][-1]
            check = partial(bounded_replicates.check_boost_timer, timer, lane, 21, spec,
                            seed=plan.SEEDS[name][slot], workload=timer['warm_rate']['workload'])
            check()
            timer['effective_lr'] = timer['warm_rate']['rate'] = 6e-6
            with self.assertRaises(ValueError):
                check()
            with self.assertRaises(ValueError):
                reader.training(files | {key: json.dumps(row)}, course, name, lane)

    def test_terminal_settings_match_worker_for_both_pairs(self):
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
                self.assertEqual(settings['lr'], 3e-6)


if __name__ == '__main__':
    unittest.main()
