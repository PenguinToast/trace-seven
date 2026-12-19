"""E556. Credit, lane assignment and recovery invariants for the matched fork."""
from copy import deepcopy
import json
from pathlib import Path
from types import SimpleNamespace
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import phase_actor as actor
import phase_weight_results as results


def game():
    # One main decision, one forced main choice and a response in each seat.
    return [SimpleNamespace(rows=[[0, 3, 1, 0, side, 0, 0, 2], [0, 1, 0, 0, side, 0, 0, 2],
                                  [0, 2, 1, outcome, side, 0, 0, 6]],
                            advantages=np.array([-.5, .375, .75], dtype=np.float32),
                            returns=np.full(3, outcome, np.float32), value_weights=None,
                            result=outcome, behavior=[(0., 0.)]*3) for side, outcome in enumerate((1, -1))]


class PhaseActor(unittest.TestCase):
    def test_only_voluntary_actor_terms_change(self):
        control, treatment = game(), game()
        before = actor.adjust(control, 1, 4, False)
        after = actor.adjust(treatment, 1, 4, True)
        self.assertEqual(before['applied'], after['base'])
        self.assertEqual(before['weighted'], after['applied'])
        self.assertEqual(before['seats'], after['seats'])
        for i, (a, b) in enumerate(zip(control, treatment, strict=True)):
            np.testing.assert_array_equal(a.advantages, [-.5, .375, .75])
            d = actor.DENOMINATORS[i]
            np.testing.assert_allclose(b.advantages, [-1/d, .375, .75/d])
            np.testing.assert_array_equal(a.returns, b.returns)
            self.assertEqual((a.rows, a.behavior), (b.rows, b.behavior))

    def test_failure_before_any_replacement(self):
        for cause in ('seat', 'credit', 'decisions'):
            seq = game()
            old = [s.advantages for s in seq]
            if cause == 'seat':
                seq[1].rows[1][4] = 0
            elif cause == 'credit':
                seq[1].returns[1] = np.nan
            with self.assertRaises(ValueError):
                actor.adjust(seq, 1, 3 if cause == 'decisions' else 4, True)
            self.assertTrue(all(s.advantages is a for s, a in zip(seq, old, strict=True)))

    def test_reject_tampered_restart(self):
        row = actor.adjust(game(), 1, 4, True)
        with self.assertRaises(ValueError):
            actor.verify(row, False, 4)
        with self.assertRaises(ValueError):
            actor.verify(dict(row, applied=row['base']), True, 4)
        bad = deepcopy(row)
        bad['seats'][1]['weighted_sq'] *= 1.01
        with self.assertRaises(ValueError):
            actor.verify(bad, True, 4)

    def test_counterbalanced_arms(self):
        spec = results.protocol()
        for i, (name, seeds) in enumerate(spec.seeds.items()):
            a, b = [actor.assignment(seed, 'lane'+str(j), 'workload') for j, seed in enumerate(seeds)]
            self.assertEqual(a['parent']['checkpoint'], results.plan.PARENTS[name])
            self.assertIs(a.pop('phase_weight'), i == 1)
            self.assertIs(b.pop('phase_weight'), i == 0)
            self.assertEqual(a, b)

    def test_paired_results_reject_an_unmatched_opening(self):
        from test_span_results import panels
        from test_group_results import sample
        import bounded_replicates
        import retire_rounds

        spec = results.protocol()
        self.assertEqual(results.base.study_for(results.plan.TARGET), spec)
        self.assertIs(retire_rounds.window_reader(spec.root), results)
        scores, _ = panels()
        grid = {k.replace('120', '16').replace('240', '40'): v for k, v in scores.items()}
        for i, (name, seeds) in enumerate(spec.seeds.items()):
            files = sample(i)
            for j, lane in enumerate(results.base.LANES):
                raw = files[lane+'-workload.json']
                record = actor.assignment(seeds[j], lane, results.digest(raw))
                row = actor.adjust(game(), 1, 4, i != j)
                for n in range(40):
                    path = f'{lane}/{n:04d}.ready.json'
                    log = json.loads(files[path])['log']
                    log[0]['decisions'] = log[-2]['ppo']['choices'] = 4
                    log[-1].update(warm_rate=record, effective_entropy=.003, phase_weights=row)
                    bounded_replicates.check_boost_timer(log[-1], lane, n, spec,
                                                          seed=seeds[j], workload=results.digest(raw))
                    files[path] = json.dumps(dict(log=log))
            detail = results.detail(files, grid, slot=i)
            weighted = detail['training']['weighted']
            self.assertEqual(weighted['lane'], f'lane{1-i}')
            self.assertEqual(weighted['totals'][1]['main'], 40)
            first = f'lane{1-i}/0000.ready.json'
            data = json.loads(files[first])
            data['log'][-1]['phase_weights']['base'] = 'a'*64
            files[first] = json.dumps(data)
            with self.assertRaisesRegex(ValueError, 'Changed opening'):
                results.detail(files, grid, slot=i)


if __name__ == '__main__':
    unittest.main()
