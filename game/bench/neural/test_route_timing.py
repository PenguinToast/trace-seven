"""Test dual-actor wall attribution against the actual duplex clock builder."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import duplex_worker
import route_timing as timing
from test_route_gate import marker


def trial(device, *, recapture=None, delayed=None):
    start, unix = 1000., 1_800_000_000.
    info = dict(starts=[0, 0], rounds=40, serial=False, start=start, unix_start=unix)
    files = {}
    children = [dict(events=[], spawn=start+.1*slot) for slot in range(2)]
    rollout = start+3
    for j in range(80):
        i, slot = divmod(j, 2)
        events = children[slot]['events']
        proof, record = marker(device, slot, i, cold=i == 0)
        # A later dense graph recording invalidates the all-warm flag
        # even if all routed shapes were populated during warmup.
        if j == recapture:
            proof.update(timed=False, dense_captures=1, unindexed_bytes=20000)
            record['upload']['primary'].update(cold=300, indexed=578, indexed_bytes=120000)
        proof['seed'] = timing.SEEDS[device][slot]
        record['upload']['arena'].update(games=432, neural_steps=878, batches=3, seconds=7.,
                                         pack_s=1., inference_s=3., read_s=2., sample_record_s=.5,
                                         overlap_work_s=.25)
        log = record['log']
        log[-1].update(warm_rate=dict(seed=proof['seed']), total_s=15.5, rollout_s=8., credit_s=.5,
                       staging_s=2., epochs_s=[2., 2.], save_s=1.)
        repairs = [42] if j == 64 else []
        log.insert(0, dict(verified=432, streamed=True, native_s=7.5, recovery_s=.1, audit_s=.2,
                           replayed=repairs, disputed=repairs))
        record.update(route=proof, segment=start, wall_s=rollout+16.75-start)
        for phase, dt in zip(duplex_worker.PHASES, (0, 6, 9, 17), strict=True):
            events.append(dict(event=phase, index=j, clock=rollout+dt, reserved=2 << 30, wait_s=0.))
        events[-3]['early'] = dict(released_at=20, tail_frames=2, tail_rows=24,
                                   primary_end=rollout+7, verified=rollout+8.5)
        files[f'lane{slot}/{i:04d}.ready.json'] = json.dumps(record)
        children[slot]['finished'] = events[-1]['clock']+.7
        if j < 79:
            # Control save deltas are 11 s and routed 10 s, including
            # across each mode boundary. A real stall must stay charged.
            rollout += 10 if timing.gate.enabled(device, (j+1)//2) else 11
            if delayed == j+1:
                rollout += 200
    duration = rollout+19-start
    return files, duplex_worker._timing(info, children, start+duration, unix+duration)


class RouteTiming(unittest.TestCase):
    def test_includes_both_actors_but_charges_wall_once(self):
        a, b = (timing.score(*trial(i), i) for i in range(2))
        data = timing.compare(a, b)
        json.dumps(data, allow_nan=False)
        self.assertTrue(data['eligible'] and data['fully_warm'])
        for item in (a, b):
            self.assertEqual(item['totals']['games'], 80*432)
            self.assertEqual(item['totals']['decisions'], 80*10)
            self.assertEqual(item['totals']['replayed'], 1)
            self.assertEqual(item['totals']['route_checks'], 8)
            self.assertEqual(item['totals']['memory']['min_spare'], int(.26*(24 << 30))-(5 << 30))
            self.assertEqual(item['warmup']['updates'], 16)
            self.assertEqual(item['drain_s'], 2)
            self.assertEqual(item['totals']['seconds'],
                             item['warmup']['seconds']+4*(80+88)+item['drain_s'])
        for speed in (*data['devices'], data['pooled']):
            for key in timing.METRICS:
                effect = speed['effects'][key]
                self.assertAlmostEqual(effect['ratio'], 1.1)
                self.assertEqual(len(effect['period_ratios']), 4)
                self.assertAlmostEqual(effect['paired95'][0], 1.1)
        cells = data['pooled']['cells']
        for mode in cells.values():
            self.assertEqual(mode['games'], 64*432)
            self.assertEqual(mode['learner_s_per_update']['inference_s'], 3)
            self.assertEqual(mode['learner_s_per_update']['epoch2_s'], 2)
            self.assertEqual(mode['replayed'], 1)
        self.assertEqual(cells['routed']['seconds_per_432'], 10.)
        self.assertEqual(cells['dense']['seconds_per_432'], 11.)

    def test_cold_capture_and_slow_block_are_never_discarded(self):
        a = timing.score(*trial(0, recapture=28, delayed=28), 0)
        b = timing.score(*trial(1), 1)
        data = timing.compare(a, b)
        self.assertTrue(data['eligible'])
        self.assertFalse(data['fully_warm'])
        self.assertEqual(data['pooled']['cells']['routed']['timed'], 63)
        self.assertEqual(data['pooled']['cells']['routed']['seconds'], 840.)
        self.assertLess(data['pooled']['effects']['games_h']['ratio'], 1.)

    def test_resume_uses_individual_lane_offsets_and_still_checks_save_order(self):
        # Raw cumulative times decrease from lane1 at 110 to lane0 at 85.
        # Within the new coordinator they are 50 then 75 seconds.
        data = [dict(segment=seg, route=dict(start=start), wall_s=wall)
                for seg, start, wall in [(1, 0, 10), (1, 0, 60), (2, 1, 50), (2, 1, 110),
                                         (2, 1, 85), (2, 1, 145), (3, 3, 95), (3, 3, 166)]]
        self.assertEqual([s['through_s'] for s in timing._segments(data)], [60, 85, 21])
        with patch.dict(data[4], wall_s=55), self.assertRaisesRegex(ValueError, 'Unordered'):
            timing._segments(data)

    def test_restart_keeps_entire_training_and_suppresses_rate(self):
        files, clock = trial(0)
        for j in range(32, 80):
            key = f'lane{j%2}/{j//2:04d}.ready.json'
            row = json.loads(files[key])
            row['segment'] += 400
            row['wall_s'] -= 300
            files[key] = json.dumps(row)
        clock['runs'][0]['start_iteration'] = 16
        a = timing.score(files, clock, 0)
        self.assertEqual([s['updates'] for s in a['segments']], [32, 48])
        self.assertEqual(a['totals']['games'], 80*432)
        self.assertEqual(a['totals']['learner_s']['inference_s'], 240.)
        self.assertIsNone(a['totals']['games_h'])
        data = timing.compare(a, timing.score(*trial(1), 1))
        self.assertFalse(data['eligible'])
        self.assertIsNone(data['pooled'])

    def test_concurrency_uses_both_unix_anchors_even_with_different_starts(self):
        a = timing.score(*trial(0), 0)
        files, clock = trial(1)
        clock['unix_start'] += 37
        clock['unix_end'] += 37.0625
        b = timing.score(files, clock, 1)
        joint = timing.compare(a, b)['concurrency']
        self.assertEqual(joint['start_difference_s'], 37)
        self.assertEqual(joint['anchor_drift_s'], [0., .0625])
        for label, shift in [('start_aligned', 37.), ('end_aligned', 37.0625)]:
            window = joint[label]
            self.assertEqual(window['overlap_s'], 672-shift)
            self.assertEqual(window['outside_peer_steady_s'], [shift, shift])
            self.assertEqual(sum(window['modes_s'].values()), window['overlap_s'])
            self.assertTrue(0 < window['same_block_s'] <= window['modes_s']['mixed'] < window['overlap_s'])
            self.assertGreater(window['modes_s']['routed_routed'], 0.)
            self.assertGreater(window['modes_s']['dense_dense'], 0.)
        with patch.dict(b, unix_start=b['unix_start']+1), self.assertRaisesRegex(ValueError, 'anchors'):
            timing.compare(a, b)

    def test_incomplete_or_inconsistent_evidence_cannot_pass(self):
        files, clock = trial(0)
        key = 'lane1/0038.ready.json'
        with patch.dict(files):
            files.pop(key)
            with self.assertRaisesRegex(ValueError, 'markers'):
                timing.score(files, clock, 0)
        for edit in (lambda m: m['log'][0].update(verified=431),
                     lambda m: m['log'][-2]['ppo'].update(choices=9),
                     lambda m: m['route'].update(timed=False),
                     lambda m: m['upload']['arena'].update(inference_s=-1)):
            bad = json.loads(files[key])
            edit(bad)
            with patch.dict(files, {key: json.dumps(bad)}), self.assertRaises(ValueError):
                timing.score(files, clock, 0)
        a, b = timing.score(files, clock, 0), timing.score(*trial(1), 1)
        with self.assertRaisesRegex(ValueError, 'jobs'):
            timing.compare(b, a)
        for key, value in [('unix_start', 500.), ('enabled', True), ('start', 12)]:
            with patch.dict(a['blocks'][0], {key: value}), self.assertRaises(ValueError):
                timing.compare(a, b)


if __name__ == '__main__':
    unittest.main()
