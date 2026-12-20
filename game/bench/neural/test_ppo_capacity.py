"""Compare the compact PPO count with the independent actor model and ordered receipts."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_capacity
from model import CHANGES
import ppo_capacity as cap
from test_ordered_learner import marker


def pair():
    markers = []
    for wall in (7., 12.):
        log = marker()
        log[-4].update(iteration=0, teacher_free=True, games=432)
        for row in log[-3:-1]:
            row['ppo']['change_loss'] = .03
        log[-1]['epochs_s'] = [1., 1.5]
        markers.append(dict(segment=123., wall_s=wall, log=log))
    return markers


class CapacityTests(unittest.TestCase):
    def test_live_rates_charge_both_passes_and_follow_the_arm_when_lanes_swap(self):
        a, b = pair()
        a['log'][-1]['shared'] = dict(enabled=True)
        b['log'][-1]['shared'] = dict(enabled=False)
        b['log'][-1]['epochs_s'] = [2., 3.]
        first = cap.arm_rates([a, b, a, b])
        reverse = cap.arm_rates([b, a, b, a])
        self.assertEqual(first['ordinary']['ppo_s'], 10.)
        self.assertEqual(first['shared']['choices_per_s'], 2*first['ordinary']['choices_per_s'])
        self.assertEqual(reverse['shared'], dict(first['shared'], lane=1))
        for markers in ([a, a], [a, b, b, a]):
            with self.assertRaisesRegex(ValueError, 'learning arm'):
                cap.arm_rates(markers)

    def test_training_replaces_per_piece_beliefs_with_one_effect_per_step(self):
        w = cap.W
        for n, b, a in [(1, 80, 1), (1024, 157, 52), (16, 192, 8)]:
            actor = actor_capacity.macs((n, b, a))
            expected = actor - n*b*(w + 1)*(w//2) + n*w*len(CHANGES)
            self.assertEqual(expected, n*(cap.MACS['steps'] + b*cap.MACS['board'] + a*cap.MACS['actions']))

    def test_count_games_once_and_both_passes_with_different_padding(self):
        stats = cap.measure(pair())
        self.assertEqual((stats['games'], stats['decisions'], stats['wall_s']), (864, 2020, 12.))
        self.assertEqual(stats['ppo_s_per_update'], 2.5)
        self.assertEqual(stats['allocated']['board'], 2*(134880 + 136000))
        self.assertEqual(stats['live']['actions'], 4*6038)
        self.assertLess(stats['unused_tail'], stats['padding_share']['actions'])

    def test_phase_times_count_visible_wait_only_and_do_not_change_shared_wall(self):
        markers = pair()
        for m, wait in zip(markers, (.2, .4)):
            m['log'] = [dict(verified=432, streamed=True, native_s=2., recovery_s=0., audit_s=wait),
                        dict(rollout_s=2.+wait, credit_s=1., staging_s=.4, epochs_s=[1., 1.5],
                             save_s=.1, total_s=6.+wait)]
        stats = cap.phases(markers)
        self.assertAlmostEqual(stats['audit_wait'], .3)
        self.assertAlmostEqual(stats['ppo'], 2.5)
        self.assertAlmostEqual(stats['other'], 0.)
        markers[1]['log'][0]['verified'] = 431
        with self.assertRaisesRegex(ValueError, 'training clock'):
            cap.phases(markers)

    def test_primary_batch_sizes_ignore_repair_and_final_replacement_lengths(self):
        import json
        files = {}
        markers = pair()
        arena = dict(games=432, workers=1, parallel=384, batches=2, neural_steps=432, max_batch=384,
                     read_s=.3, pack_s=.2, inference_s=1., overlap_work_s=.4, sample_record_s=.1,
                     upload_bytes=456, readback_bytes=64, seconds=1.7)
        for i, marker in enumerate(markers):
            log = marker['log']
            log.insert(0, dict(native_s=2.))
            files[f'lane{i}.log'] = b'\n'.join(json.dumps(row).encode() for row in
                [dict(arena=arena), dict(arena=dict(games=1)), *log])
            files[f'lane{i}/0000.choices.json'] = json.dumps([[1, 2]] + [[1]]*431).encode()
            files[f'lane{i}/0000.provisional.json'] = json.dumps([[1]]*432).encode()
        actor = cap.primary_costs(files, markers)
        self.assertEqual((actor['calls'], actor['primary_rows'], actor['rows_below_64']), (4, 864, 96))
        self.assertEqual(actor['mean_per_update']['inference_s'], 1.)
        self.assertEqual((actor['calls_at_432_slots'], actor['rounds_shortened_at_432']), (2, 2))
        del files['lane1/0000.provisional.json']
        with self.assertRaisesRegex(ValueError, 'dispatch'):
            cap.primary_costs(files, markers)

    def test_disallow_restarts_and_overlapping_learning_timers(self):
        for change in (dict(segment=124.), dict(wall_s=9.)):
            markers = pair()
            markers[1].update(change)
            with self.assertRaisesRegex(ValueError, 'uninterrupted'):
                cap.measure(markers)


if __name__ == '__main__':
    unittest.main()
