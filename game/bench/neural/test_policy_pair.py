"""Synthetic E440 export and paired evaluation checks. No checkpoint inputs."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import policy_pair as build
import policy_pair_worker as worker
from scorecard import Deal


def panels():
    # Both constituents win exactly one Runner field game per opening.
    # The mean wins two then zero. Treat the two opponents as one cluster.
    result = {}
    for arm in worker.ARMS:
        deals = []
        for i in range(2):
            d = Deal(('corp', 'runner'), ('a', 'b'), (f'dev-corp-{i+1}-a', 'dev-runner-1-a'))
            for r in worker.RIVALS:
                for key in [('net', r), (r, 'net'), ('hard', r)]:
                    d.winners[key] = 'corp'
                win = i == 0 if arm == 'mean' else r == worker.FIELD[worker.ARMS.index(arm)]
                if win:
                    d.winners[r, 'net'] = 'runner'
            deals.append(d)
        result[arm] = dict(pool='dev', deals='fixture'), deals
    return result


class PolicyPairTest(unittest.TestCase):
    def test_weight_mean_uses_double_and_never_mixes_auxiliaries(self):
        maximum = np.finfo(np.float32).max
        a = {'policy.weight': np.array([maximum, 8], dtype=np.float32)}
        a.update({k+'weight': np.ones(3, dtype=np.float32) for k in ('belief.', 'value.', 'effects.')})
        b = deepcopy(a)
        b['policy.weight'][1] = 4
        result = build.actor_weights(a, a, b)
        np.testing.assert_array_equal(result['policy.weight'], np.array([maximum, 6], dtype=np.float32))
        self.assertEqual(result['policy.weight'].dtype, np.float32)
        self.assertTrue(all(not result[k].any() for k in a if k != 'policy.weight'))
        self.assertTrue(a['value.weight'].all())
        self.assertEqual(build.actor_weights(a, a)['policy.weight'][1], 8)
        for bad in [np.zeros(2), np.ones(3, dtype=np.float32), np.array([1, np.nan], dtype=np.float32)]:
            with self.assertRaises(ValueError):
                build.actor_weights(a, a, {**b, 'policy.weight': bad})

    def test_contrasts_keep_both_opponents_and_both_parents_together(self):
        cases = panels()
        stats = worker.contrasts(cases)
        field, = [r for r in stats if r['opponent'] == 'medium+guarded' and r['seat'] == 'runner']
        self.assertEqual(field['wins'], dict(first=2, second=2, mean=2))
        self.assertEqual(field['mean_minus']['parents']['pp'], 0.)
        np.testing.assert_allclose(field['mean_minus']['parents']['paired95_pp'], [-97.9982, 97.9982])
        medium, = [r for r in stats if r['opponent'] == 'medium' and r['seat'] == 'runner']
        self.assertEqual([medium['mean_minus'][k]['pp'] for k in ('first', 'second', 'parents')], [-50, 50, 0])
        for field in ('controls', 'lists', 'cap'):
            broken = deepcopy(cases)
            row = broken['second'][1][0]
            if field == 'controls':
                row.winners['hard', 'medium'] = 'runner'
            elif field == 'lists':
                row.lists = ('x', 'y')
            else:
                row.capped['net', 'medium'] = 6000
            with self.assertRaisesRegex(ValueError, 'pairing'):
                worker.contrasts(broken)

    def test_cpu_dev_has_full_protocol_and_never_consumes_smoke_prefix(self):
        manifest = dict(pair='pair-a', seeds=[541, 547], profile=worker.PROFILE,
                        source=worker.FROZEN, parity_inputs=worker.PARITY, update=40,
                        config=worker.CONFIG, teacher_free=True, inference_only=True,
                        digests=dict(first='a'*64, second='b'*64, mean='c'*64))
        cpu = worker.plan('pair-a', manifest, 'd'*64, False, True)
        smoke = worker.plan('pair-a', manifest, 'd'*64, True)
        self.assertEqual(cpu['games'], 144)
        self.assertEqual(cpu, dict(worker.plan('pair-a', manifest, 'd'*64, False), cpu_dev=True))
        self.assertNotEqual(cpu['deals'], smoke['deals'])
        with self.assertRaises(ValueError):
            worker.plan('pair-a', manifest, 'd'*64, True, True)
        with self.assertRaises(ValueError):
            worker.plan('pair-b', manifest, 'd'*64, False)
        with self.assertRaises(ValueError):
            worker.plan('pair-a', dict(manifest, update=16), 'd'*64, False)


if __name__ == '__main__':
    unittest.main()
