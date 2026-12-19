"""E464. Projection coverage, drift and the immutable fallback route."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import projection_cuda as trial
import projection_cuda_results as results
from index_replicates import fingerprint


def fixture(slot):
    records = [dict(experiment='E464', device='cuda', simulator=trial.SIM, slot=slot,
                    matmul='high', warm=trial.WARM, preflight=dict(ordered=8, fallback=4))]
    pins = {}
    for label in (trial.TAPES[slot], trial.FALLBACK):
        wide = label == trial.FALLBACK
        proof = [[dict(layout=fingerprint([label, i, n]), batches=n, board=10*n,
                       send=n*(10 if wide else 3), receive=n*(10 if wide else 1))
                  for n in (6, 3)] for i in range(2)]
        capture = dict(audit={'complete': 432}, coverage=dict(fallback='links' if wide else 'none'), proof=proof)
        pins[label] = fingerprint(capture)
        records.append(dict(tape=label, replay_s=3., capture=capture))
        for i, pair in enumerate(proof):
            for precision, expected in zip(('bf16', 'fp32'), pair, strict=True):
                checks = trial.error_summary()
                for entry in checks.values():
                    entry['exact'] = expected['batches']
                records.append(dict(tape=label, epoch=i, first=(slot+i) % 2, precision=precision, **expected,
                                    unix_start=len(records), unix_end=len(records)+1, comparisons=checks,
                                    pairs_s=[[.4,.01],[.1,.05],[.2,.1]], peak_bytes=123))
    records.append(dict(status='passed', bf16_drift=[]))
    return records, pins


class ProjectionTest(unittest.TestCase):
    def test_measured_gradients_and_full_dense_fallback(self):
        import torch
        torch.set_num_threads(1)
        for fallback in ('none', 'links'):
            links = torch.zeros((2, 40, 2), dtype=torch.int32)
            if fallback == 'links':
                links[0, :, 0] = 1
            rows = [(0, links)]
            proof = trial.layout_proof(rows, fallback)
            n = 0 if fallback == 'none' else 80
            self.assertEqual((proof['send'], proof['receive']), (n, n))
            report = trial.measure(1, 0, rows, fallback, proof, device='cpu', bf16=False)
            self.assertTrue(all(v['exact'] == 1 for v in report['comparisons'].values()))
            self.assertEqual(set(report['comparisons']), set(trial.FIELDS))
        with self.assertRaisesRegex(ValueError, 'fallback'):
            trial.layout_proof(rows, 'none')

    def test_bf16_gradient_drift_disqualifies_speedup_even_when_forward_matches(self):
        for slot, label in enumerate(trial.TAPES):
            records, pins = fixture(slot)
            with patch.dict(trial.LAYOUTS, pins):
                result = results.verify(slot, records)
                self.assertAlmostEqual(result['tapes'][label]['bf16']['speedup'], 2)
                self.assertIsNone(result['tapes'][label]['fp32']['speedup'])
                records[4]['comparisons']['receive.layer.weight']['exact'] -= 1
                with self.assertRaisesRegex(ValueError, 'Misclassified'):
                    results.verify(slot, records)
                records[-1] = dict(status='rejected', bf16_drift=[label])
                result = results.verify(slot, records)
                self.assertIsNone(result['tapes'][label]['bf16']['speedup'])
                self.assertEqual(result['status'], 'rejected')

    def test_incomplete_tampered_or_unmatched_pairs_are_errors(self):
        records, pins = fixture(0)
        with patch.dict(trial.LAYOUTS, pins):
            for change in (
                lambda r: r.pop(4),
                lambda r: r[1]['capture']['audit'].update(complete=431),
                lambda r: r[2].update(first=1),
                lambda r: r[2].update(layout='0'*64),
                lambda r: r[4]['comparisons'].pop('input_grad'),
                lambda r: r[3]['pairs_s'].pop(),
                lambda r: r[4].update(unix_start=r[2]['unix_start']),
                lambda r: r[7]['comparisons']['output'].update(exact=2),
                lambda r: r[10]['comparisons']['output'].update(max_abs=float('nan')),
            ):
                bad = deepcopy(records)
                change(bad)
                with self.assertRaises(ValueError):
                    results.verify(0, bad)


if __name__ == '__main__':
    unittest.main()
