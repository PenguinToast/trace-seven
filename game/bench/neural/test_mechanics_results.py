"""E770. Match each paired learner, each PPO pass and the early collector clock."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates
import curve_phases
import curve_results
import group_results
import mechanics_results as trial
import retire_rounds
from test_group_clock import fixture
from test_ordered_curve import marker


def learner(lane):
    raw = b'synthetic schedule'
    files = {lane+'-workload.json': raw}
    row = marker('shared')
    log, weight = row['log'], .2 if lane == 'lane0' else 0.
    timer = log[-1]
    for counts in timer['ordered_ppo']['passes']:
        counts.update(board=80, actions=35)
    batch = dict(gathers=1, norm_groups=[1], steps=1, shapes=[[1, 80, 35, 0, 4, 1]])
    shared = dict(enabled=True, device='cuda', library=trial.shared_epoch.LIBRARIES['cuda'], blocks=1,
                  live=[80, 35, 0], passes=[batch, batch], eligible=0, dynamic=2, captures=0,
                  capture_host_s=0, readout=128, projected=230, dense=1408)
    timer.update(shared=shared, warm_rate=trial.mechanics_rule.assignment(1217, lane, trial.digest(raw)),
                 effective_entropy=.003, effective_lr=3e-6, effective_mechanics=weight)
    for p in log[-3:-1]:
        p['ppo'].update(change_loss=.015, value_mse=.05, entropy=.1, behavior_kl=.001, clip_fraction=.03)
        if not weight:
            p['ppo']['mechanics_weight'] = 0.
    for i in range(40):
        log[-4]['iteration'] = i
        files[f'{lane}/{i:04d}.ready.json'] = json.dumps(row)
    return files


class MechanicsResults(unittest.TestCase):
    def test_opposite_slots_per_parent_with_shared_ppo_in_both(self):
        spec = trial.protocol()
        self.assertEqual(curve_results.study_for(trial.plan.TARGET), spec)
        self.assertIs(retire_rounds.window_reader(spec.root), trial)
        for slot, (name, seeds) in enumerate(spec.seeds.items()):
            for i, seed in enumerate(seeds):
                lane, workload = f'lane{i}', trial.plan.WORKLOADS[f'{name}-{i}']
                expected = trial.mechanics_rule.assignment(seed, lane, workload)
                weight = .2 if i == slot else 0.
                self.assertIs(expected['shared'], True)
                self.assertEqual(expected['mechanics'], weight)
                timer = dict(warm_rate=expected, effective_lr=3e-6, effective_entropy=.003,
                             effective_mechanics=weight, ppo_no_prefill=True)
                check = bounded_replicates.check_boost_timer
                check(timer, lane, 39, spec, seed=seed, workload=workload)
                with self.assertRaises(ValueError):
                    check(timer, f'lane{1-i}', 39, spec, seed=seed, workload=workload)
                for wrong in (.2-weight, None, False):
                    with self.assertRaisesRegex(ValueError, 'mechanics'):
                        check(dict(timer, effective_mechanics=wrong), lane, 0, spec, seed=seed, workload=workload)

    def test_shared_coverage_both_lanes_and_restored_prefix_uses_assigned_loss_in_both_passes(self):
        files = learner('lane0') | learner('lane1')
        runs = {k: dict(decisions=480) for k in curve_results.LANES}
        studies = []

        def device(*args, coverage, **kwargs):
            studies.append(coverage(files, runs))
            return dict(resumed=True)

        jobs = [dict(name=k) for k in trial.plan.SEEDS]
        with patch.object(group_results.heads, 'plan', return_value=(jobs, {})), \
                patch.object(group_results.heads, 'receipts', return_value=dict.fromkeys(trial.plan.SEEDS)), \
                patch.object(group_results.base, 'device', side_effect=device), \
                patch.object(group_results, 'paired_curves', return_value=(None, [])):
            self.assertIsNone(trial.report(Path('attempt'))['pooled'])
        self.assertEqual([s[k]['fallback']['shared'] for s in studies for k in runs], [40]*4)
        for lane, weight in [('lane0', .2), ('lane1', 0.)]:
            arm = trial.training(files, 1217, lane, weight)
            self.assertEqual(arm['adam_steps']['40'] - arm['adam_steps']['0'], 80)
            self.assertEqual(arm['epoch2']['16']['choices'], 16*12)
            path = lane+'/0000.ready.json'
            for epoch in (-3, -2):
                row = json.loads(files[path])
                row['log'][epoch]['ppo']['mechanics_weight'] = .2-weight
                with self.assertRaisesRegex(ValueError, 'PPO pass'):
                    trial.training(files | {path: json.dumps(row)}, 1217, lane, weight)

    def test_early_collectors_use_verified_staging_boundary_and_reject_legacy_clocks(self):
        study, files, runs = fixture()
        with self.assertRaisesRegex(ValueError, 'handoff mode'):
            curve_results.timing(study, files, runs, grouped=True, early=True)
        clock = study['clock']
        for child in clock['runs']:
            for i, event in enumerate(child['events'][1::4]):
                end = event['clock']
                event.update(clock=end-2, early=dict(released_at=4, tail_frames=2, tail_rows=7,
                                                    primary_end=end, verified=end+.5))
                path = f"lane{child['slot']}/{i:04d}.ready.json"
                row = json.loads(files[path])
                row['log'][:0] = [dict(verified=432, streamed=True, native_s=8., audit_s=0., recovery_s=0.),
                                  dict(iteration=i, games=432, decisions=750),
                                  dict(ppo=dict(choices=750)), dict(ppo=dict(choices=750))]
                files[path] = json.dumps(row)
        clock.update(rollout_s=80*6, overlap_s=79*6)
        clock['outside_s'] = clock['seconds']+clock['overlap_s']-clock['learning_s']-clock['rollout_s']
        with self.assertRaisesRegex(ValueError, 'handoff mode'):
            curve_results.timing(study, files, runs, grouped=True)
        result = curve_results.timing(study, files, runs, grouped=True, early=True)
        self.assertEqual((result['handoff']['early'], result['handoff']['tail_s']), (80, 160))
        rows = list(curve_phases.measurements(clock, files))
        self.assertEqual((len(rows), rows[0]['collector_gate'], rows[0]['staging_raw']), (80, 6, 1.5))


if __name__ == '__main__':
    unittest.main()
