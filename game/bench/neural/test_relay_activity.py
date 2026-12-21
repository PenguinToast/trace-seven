"""Tests for reading partial completed-game comparisons without timing resumed work."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import relay_activity as activity
from relay_results import compare as final_contrast, worker


def sample(count):
    devices = {}
    for slot, name in enumerate(activity.SEEDS):
        wall, rows = 0., []
        for j in range(count):
            enabled = activity.completed_gate.overlap(slot, j//2)
            wall += 999 if j < 32 else (2 if enabled else 3) + j%3
            rows.append(dict(segment=1+slot, wall=wall, choices=100+j, overlap=enabled,
                             ready=410 if enabled else 0, repaired=j == 34, staging=1., rollout=8.))
        devices[name] = rows
    return devices


class PartialActivity(unittest.TestCase):
    def test_only_common_complete_pairs_count(self):
        early = sample(63)
        self.assertIsNone(activity.packing(early)['contrast'])
        self.assertIsNone(activity.packing({'relay-a': early['relay-a']})['contrast'])
        different = sample(100)
        del different['relay-a'][95:]
        result = activity.packing(different)
        self.assertEqual((result['through'], result['pairs']), (32, 1))
        self.assertEqual(result, activity.packing(sample(64)))
        report = result['contrast']
        self.assertEqual(report['overlap']['games'], 32*432)
        self.assertEqual(report['carry']['interior_games'], 24*432)
        self.assertEqual(report['overlap']['games_ready_at_rollout_end'], 32*410)
        for mode in ('carry', 'overlap'):
            self.assertEqual(report[mode]['repaired_updates'], 1)
        self.assertAlmostEqual(report['overlap']['seconds'], sum(2+j%3 for j in range(32, 64)))
        self.assertAlmostEqual(report['carry']['interior_s'],
                               sum(3+j%3 for j in range(32, 64) if 2 <= j%16 < 14))

    def test_any_restart_suppresses_clocks_even_outside_scored_prefix(self):
        devices = sample(67)
        devices['relay-b'][-1]['segment'] = 20
        self.assertIsNone(activity.packing(devices)['contrast'])

    def test_reject_crossed_commits_and_wrong_assignment(self):
        devices = sample(64)
        devices['relay-a'][49]['wall'] = devices['relay-a'][48]['wall']
        with self.assertRaisesRegex(ValueError, 'Unordered'):
            activity.packing(devices)
        devices = sample(64)
        devices['relay-a'][32]['overlap'] = True
        with self.assertRaisesRegex(ValueError, 'assignment'):
            activity.packing(devices)

    def test_verifier_prefix_uses_measured_path_and_ignores_unmatched_tail(self):
        import stride_results as stride
        from stride_gate import direct

        devices, terminal = {}, []
        for slot, (name, source) in enumerate(zip(stride.SEEDS, sample(480).values(), strict=True)):
            files, evidence = {}, {}
            clock = dict(start=0., unix_start=0., runs=[
                dict(start_iteration=0, end_iteration=240, events=[]) for _ in range(2)])
            for j, row in enumerate(source):
                clock['runs'][j%2]['events'].append(dict(index=j, event='saved', clock=row['wall']))
                enabled = direct(slot, j//2)
                evidence[j] = dict(referee=dict(direct=enabled), fallback=row['repaired'])
                n = row['choices']
                audit = dict(verified=432, streamed=True, native_s=5., audit_s=.25 if enabled else 2.,
                             recovery_s=.1 if row['repaired'] else 0.)
                marker = dict(segment=row['segment'], wall_s=row['wall'], completed=None,
                              referee=evidence[j]['referee'], stage=dict(fallback=row['repaired']),
                              log=[audit, dict(decisions=n), dict(ppo=dict(choices=n)),
                                   dict(ppo=dict(choices=n)), dict(rollout_s=8., staging_s=1.)])
                files[f'lane{j%2}/{j//2:04d}.ready.json'] = json.dumps(marker)
            devices[name] = activity.commits(files, 480, stride=True)
            terminal.append(stride.worker.CROSSOVER.score_blocks(name, files, clock, evidence))
            marker['log'][0]['audit_s'] = -1
            files['lane1/0239.ready.json'] = json.dumps(marker)
            with self.assertRaisesRegex(ValueError, 'verifier receipt'):
                activity.commits(files, 480, stride=True)

        actual = activity.packing(devices, stride=True)['contrast']
        expected = stride.compare(terminal)
        for mode, tail in (('ordinary', 2.), ('direct', .25)):
            for key, value in expected[mode].items():
                self.assertEqual(actual[mode][key], value)
            self.assertEqual(actual[mode]['audit_s_per_update'], tail)
            self.assertNotIn('games_ready_at_rollout_end', actual[mode])
        self.assertEqual(actual['direct_faster_pairs'], expected['direct_faster_pairs'])
        self.assertEqual(actual['games_h_ratio'], expected['games_h_ratio'])
        del devices['stride-b'][65:]
        self.assertEqual(activity.packing(devices, stride=True)['pairs'], 1)
        devices['stride-a'][39]['direct'] = not devices['stride-a'][39]['direct']
        with self.assertRaisesRegex(ValueError, 'assignment'):
            activity.packing(devices, stride=True)

    def test_full_prefix_agrees_with_terminal_formula_for_identical_timestamps(self):
        devices = sample(480)
        groups = []
        for name, rows in devices.items():
            clock = dict(start=0., unix_start=0., runs=[
                dict(start_iteration=0, end_iteration=240, events=[]) for _ in range(2)])
            files, evidence = {}, {}
            for j, row in enumerate(rows):
                clock['runs'][j%2]['events'].append(dict(index=j, event='saved', clock=row['wall']))
                evidence[j] = dict(completed=dict(ready=row['ready']) if row['overlap'] else None,
                                   fallback=row['repaired'])
                n = row['choices']
                files[f'lane{j%2}/{j//2:04d}.ready.json'] = json.dumps(dict(log=[
                    dict(decisions=n), dict(ppo=dict(choices=n)), dict(ppo=dict(choices=n)), {}]))
            groups.append(worker.CROSSOVER.score_blocks(name, files, clock, evidence))
        expected = final_contrast(groups)
        actual = activity.packing(devices)['contrast']
        for key in ('games_h_ratio', 'interior_games_h_ratio', 'voluntary_s_ratio',
                    'interior_voluntary_s_ratio', 'overlap_faster_pairs'):
            self.assertEqual(actual[key], expected[key])
        for mode in ('overlap', 'carry'):
            for key, value in expected[mode].items():
                self.assertEqual(actual[mode][key], value)
        for a, b in zip(actual['adjacent_pairs'], expected['adjacent_pairs'], strict=True):
            self.assertEqual(a['start'], b['start'])
            self.assertEqual(a['games_h_ratio'], b['games_h_ratio'])


if __name__ == '__main__':
    unittest.main()
