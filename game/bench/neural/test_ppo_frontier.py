"""E1126. Verify chargeable padding, graph admission and the two-pass boundary."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ppo_frontier as f


def marker(maximum=40):
    # One already captured batch, two equal eager batches and a short tail.
    rows = [[64, 144, 48, 160, 16, 1], [64, 218, 105, 290, 26, 2], [8, 187, 64, 168, 16, 1]]
    epoch = dict(ppo=dict(padding=dict(actions=dict(live=12200), steps=dict(live=3100))))
    shared = dict(device='cuda', blocks=200, eligible=2, dynamic=6, captures=1, live=[28700, 8500, 12500],
                  capture_host_s=.2, projected=2*sum(g*(p+a)*n for g, p, a, _, _, n in rows),
                  readout=2*sum(g*16*m*n for g, _, _, _, m, n in rows),
                  passes=[dict(steps=4, shapes=deepcopy(rows)) for _ in range(2)])
    timer = dict(epochs_s=[1., .9], peak_MiB=128,
                 ordered_ppo=dict(maxima=[234, maximum]), shared=shared)
    return dict(log=[epoch, epoch, timer])


class PPOFrontier(unittest.TestCase):
    def test_single_step_reduces_to_dense_forward_model(self):
        shape = (50, 8, 110, 8)
        dense = f.MACS['steps']+50*f.MACS['board']+8*f.MACS['actions']
        self.assertEqual(f.macs(5, shape, length=1), 5*dense)
        self.assertGreater(f.macs(5, shape), 5*dense)
        self.assertLess(f.macs(5, shape), 5*16*dense)

    def test_charge_two_shuffles_one_capture_and_actual_padding(self):
        data = f.collect([marker()])
        cap = (224, 112, 320, 32)
        result = f.price(data, cap)
        self.assertEqual(result['converted'], 4)
        self.assertEqual(result['new_captures'], 1)
        self.assertEqual(result['one_bf16_readout_hidden_MiB'], 48.)
        self.assertEqual(result['extra_edge_rows'], 64*4*30)
        self.assertEqual(result['setup_proxy_s_per_update'], .2)
        delta = f.macs(64, cap)-f.macs(64, (218, 105, 290, 26))
        self.assertAlmostEqual(result['extra_forward_mac_fraction'], 4*delta/data.totals['macs'])
        stats = f.describe(data, result)
        self.assertEqual(stats['coverage_plus_one'], .75)
        self.assertEqual(stats['partial'], 2)
        self.assertEqual(stats['warmup_backwards'], 3)

    def test_short_address_table_cannot_replay_and_tail_stays_eager(self):
        data = f.collect([marker(), marker(30)])
        out = f.price(data, (224, 112, 320, 32))
        self.assertEqual((out['converted'], out['rejected_short_table'], out['new_captures']), (4, 4, 1))
        self.assertEqual(f.price(data, (224, 112, 256, 32))['converted'], 0)
        self.assertEqual(f.price(data, (224, 96, 320, 32))['converted'], 0)
        self.assertEqual(f.price(data, (208, 112, 320, 32))['converted'], 0)

    def test_held_out_different_menus_do_not_refit(self):
        with patch.object(f, 'GRID', ((224, 112, 320, 40), (224, 112, 320, 32))):
            best = f.fit(f.collect([marker()]))
            self.assertEqual(best['shape'], (224, 112, 320, 32))
            other = f.price(f.collect([marker(30)]), best['shape'])
            self.assertEqual(other['converted'], 0)
            self.assertIsNone(other['break_even_ms'])

    def test_size_lane_buffers_by_component_not_total_bytes(self):
        values = [(410, 32, 1000, 400, 0, 420), (420, 32, 900, 440, 1, 450)]
        cap = f.capacity(values, 10)
        self.assertEqual(cap, (462, 36, 1100, 484, 2, 495))
        before = f.resident_bytes(cap)
        self.assertEqual(f.resident_bytes((*cap[:5], 496))-before, 76)
        study = f.collect([marker()])
        study.inputs = [*values, (400, 31, 700, 225, 3, 440)]
        self.assertLess(f.resident_bytes(study.inputs[-1]), before)
        out = f.storage(study, cap)
        self.assertEqual(out['overflow'], 1)
        self.assertEqual(out['fits'], 2)
        self.assertEqual(out['two_lane_variable_MiB'], 2*out['variable_MiB'])

    def test_incomplete_multiset_or_changed_capture_count_fails(self):
        for key in ('captures', 'blocks', 'eligible', 'dynamic'):
            trial = marker()
            trial['log'][-1]['shared'][key] += 1
            with self.subTest(key=key), self.assertRaises(ValueError):
                f.collect([trial])


if __name__ == '__main__':
    unittest.main()
