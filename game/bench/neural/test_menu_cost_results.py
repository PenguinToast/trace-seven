"""E803. Retain matched opening signatures across the clock and credit treatments."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates
import menu_cost_results as results
from readback_crossover import schedule
from test_span_results import panels


def sample(slot):
    files = {'study.json': json.dumps(dict(resumed=True))}
    name = tuple(results.plan.SEEDS)[slot]
    for j, lane in enumerate(results.base.LANES):
        files[lane+'-workload.json'] = b'paired'
        expected = results.menu_cost_rule.assignment(results.plan.SEEDS[name][j], lane, results.digest(b'paired'))
        enabled = j != slot
        seat = dict(rows=432, choices=432, changed=0, returns_changed=int(enabled), base2=1.,
                    change2=0., ratio=0., cost=4., net=0.)
        cost = dict(enabled=enabled, strength=.0003, games=432, net_p95=0., corp=seat, runner=seat)
        for i, pin in enumerate(schedule(slot, j)):
            timer = dict(warm_rate=expected, effective_lr=3e-6, effective_entropy=.003,
                         ppo_no_prefill=True, ordered_ppo=dict(passes=[dict(backward=2)]*2),
                         shared=dict(enabled=True), readback_behavior='a'*64, primary_pinned=pin,
                         readback_job=name, readback_lane=lane)
            update = dict(iteration=i, games=432, decisions=864, cost=cost, teacher_free=True,
                          rollout_sha256='c'*64, baseline_behavior_sha256='a'*64,
                          behavior_sha256='b'*64 if enabled else 'a'*64)
            stats = dict(ppo=dict(choices=864, entropy=.1, behavior_kl=.01, clip_fraction=.05, change_loss=.03))
            files[f'{lane}/{i:04d}.ready.json'] = json.dumps(dict(log=[update, stats, stats, timer]))
    return files


class CostResults(unittest.TestCase):
    def test_changed_returns_require_distinct_digest_and_correct_treatment_lane(self):
        study = results.protocol()
        self.assertEqual(results.base.study_for(results.plan.TARGET), study)
        self.assertIn(study.root, results.group_clock.EARLY_ROOTS)
        for slot, job in enumerate(results.plan.SEEDS):
            lane = f'lane{1-slot}'
            log = json.loads(sample(slot)[lane+'/0000.ready.json'])['log']
            raw = bounded_replicates.raw_behavior
            self.assertEqual(raw(study, log[0], lane, [], job=job), 'a'*64)
            for mutation in (dict(behavior_sha256='a'*64), dict(balance={}),
                             dict(baseline_behavior_sha256='malformed')):
                with self.assertRaises(ValueError):
                    raw(study, dict(log[0], **mutation), lane, [], job=job)
            with self.assertRaises(ValueError):
                raw(study, log[0], f'lane{slot}', [], job=job)

    def test_validate_every_readback_mode_even_when_restored_clock_is_unusable(self):
        scores, _ = panels()
        grid = {k.replace('120', '16').replace('240', '40'): v for k, v in scores.items()}
        rows = []
        for i in (0, 1):
            files = sample(i)
            detail = results.detail(files, grid, slot=i)
            self.assertIsNone(detail['readback'])
            self.assertEqual(detail['training']['regularized']['lane'], f'lane{1-i}')
            rows.append(detail['rows'])
            key = 'lane0/0021.ready.json'
            broken = json.loads(files[key])
            timer = broken['log'][-1]
            timer['primary_pinned'] = not timer['primary_pinned']
            files[key] = json.dumps(broken)
            with self.assertRaisesRegex(ValueError, 'readback'):
                results.detail(files, grid, slot=i)
        for x, y in zip(*rows, strict=True):
            self.assertEqual((x['control'], x['regularized']), (y['regularized'], y['control']))

    def test_pool_complete_equal_exposure_over_seconds(self):
        blocks = [dict(games=3456, pinned=p, seconds=t) for p in (True, False)
                  for t in ((2., 6.) if p else (4., 8.))]
        rates = results.rates(blocks)
        self.assertEqual(rates['pinned']['games_s'], 864)
        self.assertEqual(rates['rate_ratio'], 1.5)
        with self.assertRaises(ValueError):
            results.rates(blocks[1:])


if __name__ == '__main__':
    unittest.main()
