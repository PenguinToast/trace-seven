"""Check both ordered passes and the conditions for a matched throughput claim."""
import copy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import join_results as results


class JoinEvidence(unittest.TestCase):
    def setUp(self):
        self.batches = dict(forward=3, backward=3, board=8192, actions=1392)
        self.counts = dict(shared=3, dense=0, board=8192, actions=1392)
        self.row = dict(timing=dict(join_cast=dict(enabled=True, passes=[self.counts, self.counts.copy()])),
                        routes=dict(ordered_ppo=dict(fallback='links', passes=[self.batches]*2)))

    def test_high_fan_in_does_not_disable_the_join(self):
        self.assertEqual(results.dispatch(self.row, 'shared', False), 6)
        with self.assertRaisesRegex(ValueError, 'wrong board cast arm'):
            results.dispatch(self.row, 'ordinary', False)
        for key, value in (('board', 0), ('shared', 2), ('actions', 1391), ('dense', 1)):
            row = copy.deepcopy(self.row)
            row['timing']['join_cast']['passes'][1][key] = value
            with self.assertRaisesRegex(ValueError, 'missed'):
                results.dispatch(row, 'shared', False)
        self.row['timing']['join_cast']['passes'].pop()
        with self.assertRaisesRegex(ValueError, 'wrong board cast arm'):
            results.dispatch(self.row, 'shared', False)

    def test_dense_and_cpu_paths_cannot_count_as_shared_bf16(self):
        zero = dict(shared=0, dense=0, board=0, actions=0)
        for amp in (True, False):
            results.check_pass(zero, self.batches, 'dense', amp)
            with self.assertRaisesRegex(ValueError, 'missed'):
                results.check_pass(self.counts, self.batches, 'dense', amp)
        results.check_pass(dict(self.counts, shared=0, dense=3), self.batches, 'none', False)
        with self.assertRaisesRegex(ValueError, 'missed'):
            results.check_pass(self.counts, self.batches, 'none', False)

    def test_either_external_or_paired_drift_cancels_every_speedup(self):
        cases = [dict(slot=i, start=i, end=400, stock_vs_e428=[{'update': 1}], stock_vs_e470=[], drift=[],
                      metrics=dict(ordinary=dict(seconds=100+i*10, ppo_s=90),
                                   shared=dict(seconds=95+i*20, ppo_s=80))) for i in range(2)]
        paired = results.summarize(cases)
        self.assertTrue(paired['exact'])
        self.assertEqual(paired['comparisons']['seconds']['ratio'], 1.)
        self.assertEqual(paired['comparisons']['ppo_s']['ratio'], 90/80)
        for key in ('drift', 'stock_vs_e470'):
            changed = copy.deepcopy(cases)
            changed[1][key].append(dict(lane=0, update=2, fields=['tensors']))
            rejected = results.summarize(changed)
            self.assertFalse(rejected['exact'])
            for value in rejected['comparisons'].values():
                self.assertIsNone(value['ratio'])
                self.assertIsNone(value['by_gpu'])
        cases[1]['start'] = 400
        with self.assertRaisesRegex(ValueError, 'disjoint'):
            results.summarize(cases)


if __name__ == '__main__':
    unittest.main()
