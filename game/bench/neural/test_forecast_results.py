"""CPU-only paired forecast evidence with synthetic markers and development grids."""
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
import forecast_results as reader
from forecast_results import plan, worker
from scorecard import Deal, FINAL
from test_queue_forecast import commit


def panel(n):
    deals = []
    for i in range(144):
        d = Deal((f'C{i//12}', f'R{i%12}'), (), ())
        for rival in FINAL:
            d.winners['hard', rival] = 'corp'
            d.winners[rival, 'hard'] = 'runner'
            d.winners['net', rival] = 'corp' if i < n else 'runner'
            d.winners[rival, 'net'] = 'runner' if i >= n else 'corp'
        deals.append(d)
    return {}, deals


class ForecastReport(unittest.TestCase):
    def fixture(self, slot):
        name = tuple(plan.SEEDS)[slot]
        raw = name.encode()
        pin = worker.digest(raw)
        self.enterContext(patch.dict(plan.WORKLOADS, {f'{name}-{i}': pin for i in (0, 1)}))
        course = SimpleNamespace(previous=set(), parents={name: dict(checkpoint=worker.digest(b'weights'),
                                                                    adam_steps=400000)})
        course.assignment = partial(worker.forecast_rule.Course.assignment, course)
        files = {'study.json': b'{"resumed":true}'}
        panels = {'direct': panel(29)}
        for j, lane in enumerate(worker.LANES):
            files[lane+'-workload.json'] = raw
            record = course.assignment(plan.SEEDS[name][0], lane, pin)
            for i in range(plan.ROUNDS):
                row = commit(name, lane, i, record)
                row['log'][-2]['ppo'].update(entropy=.2, behavior_kl=.005, clip_fraction=.04)
                stem = f'{lane}/{i:04d}'
                files[stem+'.ready.json'] = json.dumps(row).encode()
                files[stem+'.choices.json'] = json.dumps([[1]]*432).encode()
            for n in (16, 40):
                panels[f'{lane}-{n}'] = panel(n+30*(j != slot))
        return files, panels, course

    def test_reversed_arms_real_pairs_and_resumed_clocks(self):
        for slot in (0, 1):
            files, panels, course = self.fixture(slot)
            detail = reader.detail(files, panels, slot=slot, course=course)
            shared = detail['training']['shared']
            self.assertEqual(shared['lane'], worker.LANES[1-slot])
            self.assertEqual(shared['adam_steps'], {'0': 400000, '16': 400064, '40': 400160})
            labels = shared['epoch2']['40']['forecast']
            self.assertEqual((labels['steps'], labels['eligible']), (160, 24*594))
            self.assertEqual(labels['by_seat']['runner']['eligible'], 24*302)
            self.assertAlmostEqual(labels['mean_squared_distance'], 2/594)
            self.assertIsNone(detail['gates'])
            recorded = {key: {} for key in ('16', '40', '16_to_40')}
            for lane in worker.LANES:
                direct, mid, end = panels['direct'], panels[lane+'-16'], panels[lane+'-40']
                for label, pair in zip(recorded, ((direct, mid), (direct, end), (mid, end)), strict=True):
                    recorded[label][lane] = list(reader.heads.compare(*pair))
            rows = reader.base.compare(panels, recorded, plan.SEEDS[tuple(plan.SEEDS)[slot]])
            d = dict(rows=rows, resumed=True, detail=detail, totals=None)
            reader.parent_gains(d)
            by_key = {(r['update'], r['seat'], r['opponent']): r for r in detail['rows']}
            self.assertEqual(len(by_key), 24)
            hard = by_key[40, 'corp', 'hard']
            self.assertEqual((hard['parent'], hard['probe'], hard['shared'], hard['gains']), (29, 40, 70, 30))
            self.assertEqual(by_key[16, 'runner', 'transfer']['losses'], 90)
            self.assertAlmostEqual(hard['pp'], 30*100/144)
            self.assertNotIn('pp_per_paired_gpu_hour', hard['vs_parent']['shared'])
            d.update(resumed=False, totals=dict(seconds=1800))
            reader.parent_gains(d)
            self.assertAlmostEqual(hard['vs_parent']['shared']['pp_per_paired_gpu_hour'], 41*200/144)
            self.assertNotIn('pp_per_paired_gpu_hour', by_key[16, 'corp', 'hard']['vs_parent']['shared'])

    def test_parent_and_opening_labels_verified_even_after_restart(self):
        files, panels, course = self.fixture(1)
        key = 'lane1/0000.ready.json'
        row = json.loads(files[key])
        timer = row['log'][-1]
        with patch.object(plan, 'PLAN', 'a'*64), patch.object(plan, 'LAUNCH', 'b'*64):
            spec = replace(reader.protocol(), course=course)
        check = partial(bounded_replicates.check_boost_timer, timer, 'lane1', 0, spec,
                        seed=1483, workload=timer['warm_rate']['workload'])
        check()
        timer['warm_rate']['parent']['adam_steps'] -= 1
        with self.assertRaises(ValueError):
            check()
        with patch.dict(files, {key: json.dumps(row).encode()}), self.assertRaises(ValueError):
            reader.detail(files, panels, slot=1, course=course)
        timer['warm_rate']['parent']['adam_steps'] += 1
        timer['future_labels']['menus_sha256'] = '1'*64
        files[key] = json.dumps(row).encode()
        with self.assertRaisesRegex(ValueError, 'opening forecast labels'):
            reader.detail(files, panels, slot=1, course=course)


if __name__ == '__main__':
    unittest.main()
