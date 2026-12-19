"""Timing invariants for complete panel/training schedule pairs."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from panel_overlap_clock import measure


def pair(order=('serial', 'overlap'), *, smoke=False):
    runs = []
    start = 0.
    for mode in order:
        end = start + (120 if mode == 'serial' else 90)
        training = start + (32 if mode == 'serial' else 2)
        updates = []
        for i in range(2 if smoke else 4):
            begin = training + 3 + i*20
            updates.append(dict(i=i, start=begin, end=begin+18, games=2 if smoke else 432,
                                decisions=100+i, rollout_s=7, credit_s=1, staging_s=1,
                                ppo_s=8, save_s=1))
        runs.append(dict(mode=mode, start=start, end=end, unix_start=1.8e9+start, unix_end=1.8e9+end,
                         panel=[start+2, start+32], train=[training, end-2],
                         updates=updates, panel_seconds=28))
        start = end+3
    return runs, order


class PanelClock(unittest.TestCase):
    def test_same_campaign_cost_in_either_order(self):
        for order in (('serial', 'overlap'), ['overlap', 'serial']):
            result = measure(*pair(order))
            self.assertEqual(result['speedup'], 120/90)
            old, new = (result['modes'][k] for k in ('serial', 'overlap'))
            self.assertEqual(old['union_s'], 116)
            self.assertEqual(old['overlap_s'], 0)
            self.assertEqual(old['update_overlap_s'], 0)
            self.assertEqual(new['union_s'], 86)
            self.assertEqual(new['outside_s'], 4)
            self.assertEqual(new['overlap_s'], 30)
            self.assertEqual(new['update_overlap_s'], 25)
            self.assertEqual(new['panel_overlap_floor_s'], 23)
            self.assertEqual(new['update_s'], 72)
            self.assertEqual(new['ppo_s'], 32)
            for r in (old, new):
                self.assertEqual(r['games'], 1728)
                self.assertEqual(r['decisions'], 406)
                self.assertEqual(r['games_h'], 1728*3600/r['seconds'])
                self.assertEqual(r['voluntary_s'], 406/r['seconds'])
                self.assertEqual(r['training_s']+r['panel_s']-r['overlap_s'], r['union_s'])

    def test_smoke_cannot_be_used_as_full(self):
        smoke = pair(smoke=True)
        self.assertEqual(measure(*smoke, smoke=True)['modes']['serial']['games'], 4)
        with self.assertRaises(ValueError):
            measure(*smoke)
        with self.assertRaises(ValueError):
            measure(*pair(), smoke=True)

    def test_must_overlap_an_update_and_serial_must_run_panel_first(self):
        runs, order = pair()
        start = runs[1]['start']
        # A whole panel during training startup or between updates is insufficient.
        for a, b in ((2, 5), (23, 25)):
            runs[1].update(panel=[start+a, start+b], panel_seconds=b-a)
            with self.assertRaisesRegex(ValueError, 'missed all updates'):
                measure(runs, order)
        runs, order = pair()
        for panel in ([119, 120], [2, 32.1]):
            runs[0].update(panel=panel, panel_seconds=.8)
            with self.assertRaisesRegex(ValueError, 'serial panel'):
                measure(runs, order)

    def test_reject_bad_clocks_dispatch_and_order(self):
        for edit in [dict(end=float('inf')), dict(unix_start=float('nan')), dict(unix_end=1.8e9+121),
                     dict(start=True), dict(panel_seconds=31), dict(panel_seconds=-1), dict(panel=[0, 0]),
                     dict(panel=[-1, 30]), dict(train=[31, 121]), dict(mode='overlap')]:
            runs, order = pair()
            runs[0].update(edit)
            with self.subTest(edit=edit), self.assertRaises(ValueError):
                measure(runs, order)
        runs, order = pair()
        with self.assertRaises(ValueError):
            measure(runs, order[::-1])
        with self.assertRaises(ValueError):
            measure(runs[::-1], order[::-1])
        with self.assertRaises(ValueError):
            measure([runs[0]] * 2, ['serial'] * 2)
        runs[1]['unix_start'] += 10
        runs[1]['unix_end'] += 10
        with self.assertRaisesRegex(ValueError, 'inconsistent runs'):
            measure(runs, order)

    def test_reject_invalid_timers_and_population_swaps(self):
        for edit in [dict(i=0), dict(i=True), dict(start=52, end=70), dict(start=110, end=128),
                     dict(credit_s=float('nan')), dict(rollout_s=6), dict(staging_s=-1, ppo_s=10),
                     dict(save_s=True), dict(ppo_s=0, staging_s=9), dict(games=431),
                     dict(decisions=True), dict(decisions=0)]:
            runs, order = pair()
            runs[0]['updates'][1].update(edit)
            with self.subTest(edit=edit), self.assertRaises(ValueError):
                measure(runs, order)
        runs, order = pair()
        runs[1]['updates'][0]['decisions'] += 1
        runs[1]['updates'][1]['decisions'] -= 1
        with self.assertRaisesRegex(ValueError, 'per update'):
            measure(runs, order)
