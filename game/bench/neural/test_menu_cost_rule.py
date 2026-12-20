"""E803. Accepted interleavings, independent seat clocks and replay evidence."""
from copy import deepcopy
from hashlib import sha256
import json
from math import log
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import menu_cost_rule as rule


PLAY = [(0, 2, .75), (1, 2, .25), (0, 1, 1.), (1, 4, .5),
        (1, 1, 1.), (0, 3, .8), (1, 2, .25), (1, 2, .875)]


def history(play=PLAY):
    seats = [SimpleNamespace(rows=[], behavior=[], value_weights=None, result=1-2*s)
             for s in (0, 1)]
    tapes = [SimpleNamespace(prior_counts=[]) for _ in seats]
    digest = sha256()
    for i, (side, width, p) in enumerate(play):
        seq = seats[side]
        tapes[side].prior_counts.append(len(seats[1-side].rows))
        # Every move selects index zero. The observation digest must still
        # distinguish schedules differing only in their interleaving.
        row = np.array([1, width, -1, 0, side, 10+i], dtype='<i2')
        digest.update(row.nbytes.to_bytes(4, 'little') + row.tobytes() + bytes(4))
        row[2] = 0
        seq.rows.append(row)
        seq.behavior.append((log(p), (i % 3-1)*.125, None))
    for seq in seats:
        seq.rows[-1][3] = seq.result
        seq.returns = np.empty(len(seq.rows), dtype=np.float32)
        seq.advantages = np.empty_like(seq.returns)
        actor = critic = seq.result
        for i in reversed(range(len(seq.rows))):
            value = seq.behavior[i][1]
            seq.advantages[i] = actor-value
            seq.returns[i] = critic
            if seq.rows[i][1] > 1:
                actor = value + .8*(actor-value)
                critic = value + .95*(critic-value)
    sim = SimpleNamespace(trace=[[0]*len(play)], digests=[digest.hexdigest()])
    return seats, tapes, sim


class MenuCost(unittest.TestCase):
    def test_actor_skips_own_present_cost_and_critic_sees_all_future_costs(self):
        seats, tapes, sim = history()
        frozen = deepcopy(seats)
        receipt = rule.adjust(seats, tapes, sim, True)
        a, b, c, d, e, f = [log(width*p) for _, width, p in PLAY if width > 1]
        last = e+f-d
        runner = d-.8*(e+.8*f)
        value = d-.95*(e+.95*f)
        actor = [[b+c+.8*last, 0., e+f], [.8*(runner-c), runner, 0., -.8*f, 0.]]
        critic = [[b+c-a+.95*last, c+.95*last, last], [-b+.95*(value-c), value-c, value, -e-.95*f, -f]]
        for i, (seq, old) in enumerate(zip(seats, frozen, strict=True)):
            np.testing.assert_array_equal(seq.advantages, (old.advantages+.0003*np.array(actor[i])).astype('f'))
            np.testing.assert_array_equal(seq.returns, (old.returns+.0003*np.array(critic[i])).astype('f'))
            self.assertEqual(seq.behavior, old.behavior)
            np.testing.assert_equal(seq.rows, old.rows)
            row = receipt[rule.SEATS[i]]
            self.assertEqual(row['changed'], [2, 3][i])
            self.assertEqual(row['returns_changed'], len(seq.rows))
            self.assertAlmostEqual(row['cost'], [a+d, b+c+e+f][i])
            active = [r[1] > 1 for r in seq.rows]
            expected = np.linalg.norm((seq.advantages.astype(float)-old.advantages)[active])
            self.assertAlmostEqual(row['ratio'], expected/np.linalg.norm(old.advantages[active].astype(float)))
        self.assertAlmostEqual(receipt['corp']['net'], b+c+e+f-a-d)
        self.assertEqual(receipt['runner']['net'], -receipt['corp']['net'])
        self.assertAlmostEqual(receipt['net_p95'], abs(b+c+e+f-a-d))

    def test_control_runs_the_same_checks_and_preserves_arrays(self):
        seats, tapes, sim = history()
        before = [(s.returns, s.advantages) for s in seats]
        control = rule.adjust(seats, tapes, sim, False)
        for s, (v, a) in zip(seats, before, strict=True):
            self.assertIs(s.returns, v)
            self.assertIs(s.advantages, a)
        altered = rule.adjust(seats, tapes, sim, True)
        for name in rule.SEATS:
            for k in ('rows', 'choices', 'cost', 'net', 'base2'):
                self.assertEqual(control[name][k], altered[name][k])
            for k in ('change2', 'changed', 'returns_changed', 'ratio'):
                self.assertEqual(control[name][k], 0)

    def test_uniform_and_forced_moves_have_zero_sample_cost(self):
        for width in (1, 2):
            play = [(0, width, 1/width), (1, width, 1/width)]
            row = rule.adjust(*history(play), True)
            for seat in rule.SEATS:
                self.assertEqual(row[seat]['choices'], int(width > 1))
                for k in ('change2', 'cost', 'net', 'changed', 'returns_changed'):
                    self.assertEqual(row[seat][k], 0)

    def test_invalid_second_pair_leaves_first_pair_intact(self):
        for issue in ('mixed', 'prior', 'menu', 'forecast', 'forced', 'target', 'repeated'):
            with self.subTest(issue=issue):
                seats, tapes, sim = history()
                later, other, extra = history()
                sim.trace += extra.trace
                sim.digests += extra.digests
                if issue == 'mixed':
                    other[0].prior_counts[0], other[1].prior_counts[0] = 1, 0
                elif issue == 'prior':
                    other[0].prior_counts.pop()
                elif issue == 'menu':
                    later[0].rows[0][1] += 1
                elif issue == 'forecast':
                    later[0].behavior[0] = (np.nan, -.125, None)
                elif issue == 'forced':
                    later[0].behavior[1] = (-1., .125, None)
                elif issue == 'target':
                    later[1].advantages[2] += .1
                else:
                    later[0] = seats[0]
                first = deepcopy(seats)
                with self.assertRaises(ValueError):
                    rule.adjust(seats+later, tapes+other, sim, True)
                for seq, original in zip(seats, first, strict=True):
                    np.testing.assert_equal(seq.advantages, original.advantages)
                    np.testing.assert_equal(seq.returns, original.returns)

    def test_validate_json_on_resume(self):
        receipt = json.loads(json.dumps(rule.adjust(*history(), True), allow_nan=False))
        rule.check(receipt, True, 1, 6)
        for r in (dict(receipt, enabled=False), dict(receipt, games=2), dict(receipt, strength=.003),
                  dict(receipt, net_p95=float('nan'))):
            with self.assertRaises(ValueError):
                rule.check(r, True, 1, 6)
        for key, value in [('ratio', 2.), ('net', .1), ('cost', .1), ('choices', True),
                           ('change2', 0.), ('changed', 0), ('returns_changed', 4)]:
            with self.subTest(field=key), self.assertRaises(ValueError):
                rule.check(dict(receipt, corp={**receipt['corp'], key: value}), True, 1, 6)

    def test_matched_assignment_with_reversed_lane_order(self):
        for name, seed, lane in [('cost-a', 1277, 1), ('cost-b', 1279, 0)]:
            left, right = [rule.assignment(seed, f'lane{i}', 'same') for i in range(2)]
            self.assertEqual(left['parent'], rule.PARENTS[name])
            self.assertEqual((left['entropy'], left['rate'], left['shared']), (.003, 3.e-6, True))
            self.assertIs(left.pop('regularized'), lane == 0)
            self.assertIs(right.pop('regularized'), lane == 1)
            self.assertEqual(left, right)


if __name__ == '__main__':
    unittest.main()
