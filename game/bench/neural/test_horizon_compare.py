"""Offline checks of per-opening uncertainty and dual command clocks."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import call, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import horizon_compare as reader
from scorecard import Deal, FINAL


def panel(wins):
    # Deliberately perfect correlation across transfer opponents on each deal.
    deals = []
    for i in range(144):
        winners = {}
        for rival in FINAL:
            winners['net', rival] = 'corp' if i < wins else 'runner'
            winners[rival, 'net'] = 'corp'
            winners['hard', rival] = winners[rival, 'hard'] = 'corp'
        deals.append(Deal(divmod(i, 12), (), (), winners))
    return deals


def seed_run(name, wins, offset=0):
    initial = panel(72)
    rows = reader.horizon.results(initial, panel(wins), 80.)
    origin = reader.horizon.results(initial, initial, 1.)
    # Two ten-second blocks per contiguous section, with 10s evaluation gaps.
    blocks = [dict(start=start+offset, end=start+offset+10, rollout_s=5, ppo_s=4)
              for j in range(4) for start in (100+j*30, 110+j*30)]
    training = dict(games=16384, wall_s=80, games_per_hour=16384*45, choices=16000, trainer_s=72,
                    inclusive_s=130, inclusive_games_per_hour=16384*3600/130, blocks=blocks,
                    rollout_hashes=[f'{name}-{i}' for i in range(16)])
    return dict(seed=name, training_seed=reader.horizon.TRAINING_SEEDS[name], training=training,
                curve=[dict(rows=origin, inclusive_s=10, capped=0), {}, {}, {}, dict(rows=rows, capped=1)])


def reports():
    b = dict(attempt='first', parent='shared', rival='fixed', complete=False,
             archives={'horizon-b-scratch-base': reader.B_SHA}, trials=[seed_run('horizon-b', 108)])
    cd = dict(attempt='second', parent='shared', rival='fixed', complete=True,
              archives={'horizon-c-scratch-base': 'c', 'horizon-d-scratch-base': 'd'},
              trials=[seed_run('horizon-c', 72), seed_run('horizon-d', 36, 5)])
    return b, cd


class HorizonComparisonTests(unittest.TestCase):
    def test_use_complete_replication_and_cluster_transfer_rivals(self):
        with patch.object(reader.horizon, 'report', side_effect=reports()) as verify:
            result = reader.report('b', 'cd', 'old', 'new')
        self.assertEqual(verify.call_args_list, [call('b', 'old', partial=True), call('cd', 'new')])
        json.dumps(result, allow_nan=False)
        corp = {r['group']: r for r in result['endpoints'][0]['rows'] if r['seat'] == 'corp'}
        self.assertEqual(corp['transfer']['games'], 432)
        self.assertEqual(corp['transfer']['paired95_pp'], corp['hard']['paired95_pp'])
        self.assertEqual(corp['transfer']['pp'], 25.)
        self.assertTrue(all(r['paired95_pp'] is None for r in result['endpoints'][1]['rows']))
        self.assertEqual(len(result['across_seeds']), 4)
        for r in result['across_seeds']:
            self.assertEqual(r['mean_pp'], 0)
            self.assertEqual(r['sd_pp'], 25. if r['seat'] == 'corp' else 0.)
            self.assertEqual(r['cd_mean_pp'], -12.5 if r['seat'] == 'corp' else 0.)

    def test_training_intersections_exclude_panels_and_use_distinct_worker_clocks(self):
        _, cd = reports()
        c, d = cd['trials']
        timing = reader.concurrent(c, d)
        self.assertEqual(timing['both_training_s'], 4*15)
        self.assertEqual(timing['training_union_s'], 4*25)
        self.assertEqual(timing['first_to_last_s'], 115)
        self.assertEqual(timing['inclusive_s'], 135)
        self.assertEqual(timing['union_games_per_hour'], 32768*3600/100)
        d['training']['inclusive_s'] = None
        missing = reader.concurrent(c, d)
        self.assertIsNone(missing['inclusive_games_per_hour'])
        self.assertEqual(missing['first_to_last_games_per_hour'], 32768*3600/115)
        d['training']['blocks'][0]['end'] += 2
        with self.assertRaisesRegex(ValueError, 'training clock'):
            reader.concurrent(c, d)

    def test_reject_changed_baseline_missing_replicate_or_reused_rollouts(self):
        for field, value in [('parent', 'wrong'), ('rival', 'wrong'), ('complete', False)]:
            b, cd = reports()
            cd[field] = value
            with self.assertRaisesRegex(ValueError, 'E188'):
                reader.compare(b, cd)
        b, cd = reports()
        b['archives']['horizon-b-scratch-base'] = '0'*64
        with self.assertRaisesRegex(ValueError, 'E188'):
            reader.compare(b, cd)
        b, cd = reports()
        cd['trials'][1]['training']['rollout_hashes'][1] = b['trials'][0]['training']['rollout_hashes'][2]
        with self.assertRaisesRegex(ValueError, 'rollouts'):
            reader.compare(b, cd)


if __name__ == '__main__':
    unittest.main()
