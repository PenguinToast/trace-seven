"""Independent evidence checks for the E505 gather comparison."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gather_results as results
from test_guard_results import update


def preflight(slot, cpu):
    device = 'cpu' if cpu else 'cuda'
    coverage = dict(observations=631, peaks=[30, 32], maxima=[155, 23], fallback='links',
                    passes=[dict(forward=1, backward=1, board=99200, actions=14720)]*2)
    checks = [dict(bf16=amp, compared=1031, coverage=coverage,
                   counts=dict(forward=2, backward=2, board=198400, cpu=2 if cpu else 0, cuda=0 if cpu else 2))
              for amp in (True, False)]
    return dict(slot=slot, device=device, tape='b0-0013', deal=402, precision='high', verified_rows=186939,
                simulator=results.base.trial.WINDOWS if cpu else results.base.trial.SIM, checks=checks,
                proof=dict(device=device, exact=True, board=17520, cases=6, fp32=3, bf16=3))


def receipt(i, arm):
    row = update('python', i)
    del row['routes']['host_guard']
    enabled = arm == 'fused'
    passes = [dict(forward=1, backward=1, board=48, cpu=1, cuda=0) for _ in range(2)] if enabled else []
    row['timing']['gather_sum'] = dict(enabled=enabled, passes=passes)
    return row


class GatherEvidence(unittest.TestCase):
    def test_separate_proof_and_high_fan_in_gradients_in_both_precisions(self):
        row = preflight(0, False)
        results.preflight(0, row, False)
        for key, value in (('device', 'cpu'), ('exact', 1), ('board', 17519), ('bf16', 2)):
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, 'self-test'):
                results.preflight(0, dict(row, proof=dict(row['proof'], **{key: value})), False)
        row['checks'][1]['counts'].update(cpu=2, cuda=0)
        with self.assertRaisesRegex(ValueError, 'coverage'):
            results.preflight(0, row, False)
        with self.assertRaisesRegex(ValueError, 'preflight'):
            results.preflight(0, dict(row, checks=row['checks'][:1]), False)

    def test_only_dense_bypasses_fusion_and_no_cpu_batch_counts_as_cuda(self):
        row = receipt(0, 'fused')
        proof = row['routes']['ordered_ppo']
        proof['fallback'] = 'links'
        self.assertEqual(results.dispatch(row, 'fused', True), 2)
        with self.assertRaisesRegex(ValueError, 'coverage'):
            results.dispatch(row, 'fused', False)
        with self.assertRaisesRegex(ValueError, 'arm'):
            results.dispatch(row, 'ordinary', True)
        for key, value in (('forward', True), ('backward', 0), ('board', 47), ('cpu', 0), ('cuda', 1)):
            altered = deepcopy(row)
            altered['timing']['gather_sum']['passes'][1][key] = value
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, 'coverage'):
                results.dispatch(altered, 'fused', True)
        proof['fallback'] = 'dense'
        with self.assertRaisesRegex(ValueError, 'coverage'):
            results.dispatch(row, 'fused', True)
        route = row['timing']['gather_sum']
        route['passes'] = [dict.fromkeys(route['passes'][0], 0)]*2
        self.assertEqual(results.dispatch(row, 'fused', False), 0)
        route['passes'].pop()
        with self.assertRaisesRegex(ValueError, 'pass'):
            results.dispatch(row, 'fused', False)

    @patch.object(results.base, 'expected', return_value=dict(workload='b'*64, inputs=['b'*64]*2))
    def test_cpu_smoke_requires_matched_updates_in_reverse_order(self, _):
        rows = [preflight(1, True)]
        for i, arm in enumerate(('fused', 'ordinary')):
            lanes = [dict(slot=j, mode='submit', updates=[receipt(k, arm) for k in range(2)]) for j in range(2)]
            clock = dict(start=1, mode='overlap', seconds=15, unix_start=i*20+1, unix_end=i*20+16)
            rows.append(dict(slot=1, arm=arm, mode='submit', clock=clock, lanes=lanes))
        checked = results.verify(1, rows, cpu=True)
        self.assertEqual(checked['metrics']['fused']['fused_batches'], 8)
        self.assertEqual(checked['metrics']['ordinary']['fused_batches'], 0)
        self.assertEqual(checked['drift'], [])
        self.assertIsNone(checked['fused_vs_e470'])
        with self.assertRaisesRegex(ValueError, 'order'):
            results.verify(1, [rows[0], rows[2], rows[1]], cpu=True)
        rows[1]['lanes'][1]['updates'][0]['match']['behavior'] = 'e'*64
        self.assertEqual(results.verify(1, rows, cpu=True)['drift'],
                         [dict(lane=1, update=0, fields=['behavior'])])

    def test_drift_on_either_device_or_reference_suppresses_every_ratio(self):
        devices = [dict(slot=i, start=i, end=400, drift=[], ordinary_vs_e470=[], fused_vs_e470=[],
                        metrics=dict(ordinary=dict.fromkeys(results.CLOCKS, 100+i*10),
                                     fused=dict.fromkeys(results.CLOCKS, 80+i*10))) for i in range(2)]
        valid = results.summarize(devices)
        self.assertTrue(valid['exact'])
        self.assertEqual(valid['comparisons']['seconds']['ratio'], 210/170)
        self.assertEqual(valid['comparisons']['learning_s']['by_gpu'], [100/80, 110/90])
        for slot in (0, 1):
            for key in ('drift', 'ordinary_vs_e470', 'fused_vs_e470'):
                changed = deepcopy(devices)
                changed[slot][key].append(dict(lane=1, update=2, fields=['tensors']))
                rejected = results.summarize(changed)
                self.assertFalse(rejected['exact'])
                for comparison in rejected['comparisons'].values():
                    self.assertEqual(comparison, dict(ratio=None, by_gpu=None))
        devices[1]['start'] = 400
        with self.assertRaisesRegex(ValueError, 'disjoint'):
            results.summarize(devices)


if __name__ == '__main__':
    unittest.main()
