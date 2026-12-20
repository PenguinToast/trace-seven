"""E815. Verify treatment direction, preserved handoff evidence and pooled clocks."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates
import group_intervals
import interaction_results as results
import test_handoff_crossover as handoff
from test_span_results import panels


PLAN = results.Crossover(results.group_clock.INTERACTION_JOBS)


def archive(slot):
    job = PLAN.jobs[slot]
    with patch.object(handoff, 'PLAN', PLAN):
        clock, files, runs = handoff.archive(job)
    files['queue.json'] = json.dumps(dict(args=['.neural/'+job]))
    grid = []
    for name, start in zip(results.group_clock.NAMES, (1, 8, 9, 15, 16), strict=True):
        stamps = dict(zip(results.group_clock.STAMPS, (0, 1, 4, 5), strict=True))
        grid.append(dict(name=name, **{prefix+k: clock[prefix+'end']+start+dt
                                      for prefix in ('', 'unix_') for k, dt in stamps.items()}))
    return dict(clock=clock, resumed=False, panels=grid), files, runs


def sample(slot):
    study, files, _ = archive(slot)
    files['study.json'] = json.dumps(study)
    job = PLAN.jobs[slot]
    for j, lane in enumerate(results.base.LANES):
        files[lane+'-workload.json'] = b'paired'
        expected = results.plan.adapter.assignment(results.plan.SEEDS[job][j], lane, results.digest(b'paired'))
        enabled = j != slot
        for i in range(40):
            key = f'{lane}/{i:04d}.ready.json'
            row = json.loads(files[key])
            audit, update, timer = row['log']
            timer.update(warm_rate=expected, effective_lr=3e-6, effective_entropy=.003,
                         ppo_no_prefill=True, ordered_ppo=dict(passes=[dict(backward=2)]*2, fallback='shared'),
                         shared=dict(enabled=True))
            update.update(decisions=864, interaction=dict(enabled=enabled, gain=float(enabled)),
                          rollout_sha256='a'*64, behavior_sha256='b'*64)
            stats = dict(ppo=dict(choices=864, entropy=.1, behavior_kl=.01, clip_fraction=.05, change_loss=.03))
            row['log'] = [audit, update, stats, stats, timer]
            files[key] = json.dumps(row)
    return files


class Results(unittest.TestCase):
    def test_only_the_interaction_queue_accepts_a_verified_96_game_tail(self):
        study, files, runs = archive(1)
        totals = results.base.timing(study, files, runs, grouped=True, early=True)
        self.assertEqual(totals['handoff']['early'], 80)
        files['queue.json'] = json.dumps(dict(args=['.neural/cost-b']))
        with self.assertRaisesRegex(ValueError, 'tail release'):
            results.base.timing(study, files, runs, grouped=True, early=True)

    def test_two_devices_pool_equal_exposure_by_seconds_and_check_carryover(self):
        blocks = []
        for slot, job in enumerate(PLAN.jobs):
            study, files, _ = archive(slot)
            for row in PLAN.blocks(job, files, study['clock']):
                if row['threshold'] == 96 and slot:
                    row.update(seconds=40., interior_s=30.)
                blocks.append(row)
        rates = results.rates(blocks)
        self.assertEqual(rates['at32']['games'], 64*432)
        self.assertEqual(rates['at96']['interior_games'], 48*432)
        self.assertAlmostEqual(rates['rate_ratio'], 4/3)
        self.assertAlmostEqual(rates['interior_rate_ratio'], 4/3)
        for bad in (blocks[:-1], blocks[:8]*2, [dict(blocks[0], interior_s=81.), *blocks[1:]]):
            with self.assertRaises(ValueError):
                results.rates(bad)

    def test_both_seats_switch_lanes_and_restores_still_check_every_update(self):
        spec = results.base.study_for(results.plan.TARGET)
        self.assertEqual(spec, results.protocol())
        scores, _ = panels()
        grid = {k.replace('120', '16').replace('240', '40'): v for k, v in scores.items()}
        devices = []
        for slot, job in enumerate(PLAN.jobs):
            files = sample(slot)
            for j, lane in enumerate(results.base.LANES):
                log = json.loads(files[lane+'/0000.ready.json'])['log']
                bounded_replicates.check_boost_timer(log[-1], lane, 0, spec,
                                                      seed=spec.seeds[job][j], workload=results.digest(b'paired'))
                self.assertEqual(bounded_replicates.raw_behavior(spec, log[-4], lane, [], job=job), 'b'*64)
            detail = results.detail(files, grid, slot=slot)
            self.assertEqual(detail['training']['diagonal']['lane'], f'lane{1-slot}')
            self.assertEqual(detail['handoff']['rate_ratio'], 1.)
            devices.append(dict(initial=slot, archive=slot, detail=detail,
                                controls={k: str(slot)+k for k in group_intervals.FINAL}))
            files['study.json'] = json.dumps(dict(resumed=True))
            self.assertIsNone(results.detail(files, grid, slot=slot)['handoff'])
            key = 'lane0/0021.ready.json'
            for mutation in (lambda r: r['handoff'].update(threshold=1),
                             lambda r: r['log'][-4]['interaction'].update(gain=2.),
                             lambda r: r['log'][-4].update(baseline_behavior_sha256='a'*64)):
                marker = json.loads(files[key])
                mutation(marker)
                with self.assertRaises(ValueError):
                    results.detail(files | {key: json.dumps(marker)}, grid, slot=slot)
        summary = []
        for a, b in zip(*(d['detail']['rows'] for d in devices), strict=True):
            self.assertEqual((a['control'], a['diagonal']), (b['diagonal'], b['control']))
            summary.append(dict(update=a['update'], seat=a['seat'], opponent=a['opponent'],
                                by_grid_pp=[a['pp'], b['pp']], mean_pp=0.))
        result = group_intervals.report(dict(devices=devices, summary=summary))
        self.assertEqual(result['treatment'], 'diagonal')
        self.assertTrue(all(row['pp'] == 0. for row in result['paired']))


if __name__ == '__main__':
    unittest.main()
