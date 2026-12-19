"""E565. Compare the training intervention to the independent E564 calculation."""
from copy import deepcopy
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lagged_baseline as diagnostic
import runner_baseline as actor


def game():
    pair = []
    for side, result in enumerate((1, -1)):
        rows = [[0, count, 0, 0, side, 0, 0, phase]
                for count, phase in ((3, 2), (1, 6), (2, 6), (1, 2), (4, 2))]
        rows[-1][3] = result
        v = [.6, .95, -.68, -.98, .9]
        a, returns = np.empty(5, np.float32), np.empty(5, np.float32)
        credit = target = result
        for i in reversed(range(len(rows))):
            a[i], returns[i] = credit-v[i], target
            if rows[i][1] > 1:
                credit = v[i] + .8*(credit-v[i])
                target = v[i] + .95*(target-v[i])
        pair.append(SimpleNamespace(rows=rows, advantages=a, returns=returns, result=result,
                                    behavior=[(0., val, None) for val in v], value_weights=None))
    return pair


class RunnerBaseline(unittest.TestCase):
    def test_only_runner_voluntary_terms_change_and_game_resets_match_e564(self):
        control = game() + game()[::-1]
        treatment = deepcopy(control)
        original = [seq.advantages for seq in control]
        before = actor.adjust(control, 2, 12, False)
        after = actor.adjust(treatment, 2, 12, True)
        self.assertEqual(before['applied'], after['base'])
        self.assertEqual(after['applied'], before['weighted'])
        self.assertEqual(dict(before, enabled=True, applied=before['weighted']), after)
        self.assertEqual([s['count'] for s in after['seats']], [6, 6])
        self.assertEqual([s['changed'] for s in after['seats']], [0, 4])
        self.assertEqual([s['flips'] for s in after['seats']], [0, 2])
        actor.verify(json.loads(json.dumps(after)), True, 12)
        for a, b, initial in zip(control, treatment, original, strict=True):
            self.assertIs(a.advantages, initial)
            self.assertEqual((a.rows, a.behavior, a.result), (b.rows, b.behavior, b.result))
            np.testing.assert_array_equal(a.returns, b.returns)
            if a.rows[0][4] == 0:
                np.testing.assert_array_equal(a.advantages, b.advantages)
                continue
            voluntary = np.array([r[1] > 1 for r in a.rows])
            v = np.array([x[1] for x in a.behavior])[voluntary]
            _, (old, new) = diagnostic.terms(v, a.result, np.ones(len(v)))
            np.testing.assert_array_equal(a.advantages[voluntary], old)
            np.testing.assert_array_equal(b.advantages[voluntary], new)
            np.testing.assert_array_equal(a.advantages[~voluntary], b.advantages[~voluntary])
            self.assertEqual(b.advantages.dtype, np.float32)
            self.assertEqual(b.advantages[0], a.advantages[0])

    def test_unchanged_forecasts_and_single_voluntary_prompt(self):
        for single in (False, True):
            pair = game()
            runner = pair[1]
            if single:
                for row in runner.rows[1:]:
                    row[1] = 1
            else:
                runner.behavior = [(0., .25, None)] * 5
            runner.advantages[0] = -0.
            old = runner.advantages.tobytes()
            receipt = actor.adjust(pair, 1, 4 if single else 6, True)
            self.assertEqual(runner.advantages.tobytes(), old)
            self.assertEqual(receipt['base'], receipt['weighted'])
            self.assertEqual(receipt['seats'][1]['changed'], 0)

    def test_invalid_late_game_or_wrong_count_rejects_before_any_replacement(self):
        for cause in ('seat', 'forecast', 'credit', 'decisions'):
            batch = game() + game()
            saved = [seq.advantages for seq in batch]
            if cause == 'seat':
                batch[-1].rows[1][4] = 0
            elif cause == 'forecast':
                batch[-1].behavior[2] = (0., np.nan, None)
            elif cause == 'credit':
                batch[-1].returns[1] = np.inf
            with self.assertRaises(ValueError):
                actor.adjust(batch, 2, 11 if cause == 'decisions' else 12, True)
            self.assertTrue(all(seq.advantages is a for seq, a in zip(batch, saved, strict=True)))

    def test_restart_checks_gains_counts_sum_of_squares_and_arm(self):
        row = actor.adjust(game(), 1, 6, True)
        for bad in (dict(row, gain=.5), dict(row, enabled=False), dict(row, applied=row['base']),
                    dict(row, weighted=row['base'], applied=row['base'])):
            with self.assertRaises(ValueError):
                actor.verify(bad, True, 6)
        for key in ('count', 'active_games', 'changed', 'flips', 'base_sq', 'weighted_sq', 'delta_sq', 'base_delta'):
            bad = deepcopy(row)
            bad['seats'][1][key] += 3
            with self.assertRaises(ValueError):
                actor.verify(bad, True, 6)
        bad = deepcopy(row)
        bad['seats'].reverse()
        with self.assertRaises(ValueError):
            actor.verify(bad, True, 6)

    def test_matched_parents_and_counterbalanced_treatment(self):
        for name, seed, parent, slot in [('baseline-a', 857, 'span-a', 1), ('baseline-b', 859, 'span-b', 0)]:
            self.assertEqual(actor.SEEDS[name], (seed, seed))
            for i in (0, 1):
                self.assertEqual(actor.assignment(seed, f'lane{i}', 'work'),
                                 dict(parent=actor.SOURCES[parent], seed=seed, workload='work', rate=3e-6,
                                      entropy=.003, lagged=i == slot, gain=diagnostic.GAIN))
        with self.assertRaises(ValueError):
            actor.assignment(839, 'lane0', 'work')

    def test_paired_results_reject_swapped_arms_and_unmatched_counterfactuals(self):
        import baseline_results as results
        import bounded_replicates
        import retire_rounds
        from test_group_results import sample
        from test_span_results import panels

        paired, study = results.paired, results.plan
        spec = results.protocol()
        self.assertEqual(paired.base.study_for(study.TARGET), spec)
        self.assertIs(retire_rounds.window_reader(spec.root), results)
        scores, _ = panels()
        grid = {k.replace('120', '16').replace('240', '40'): v for k, v in scores.items()}
        for slot, (name, seeds) in enumerate(spec.seeds.items()):
            files = sample(slot)
            for j, lane in enumerate(paired.base.LANES):
                workload = paired.digest(files[lane+'-workload.json'])
                record = actor.assignment(seeds[j], lane, workload)
                receipt = actor.adjust(game(), 1, 6, j == study.TREATMENT[name])
                for n in range(study.ROUNDS):
                    path = f'{lane}/{n:04d}.ready.json'
                    log = json.loads(files[path])['log']
                    log[0]['decisions'] = log[-2]['ppo']['choices'] = 6
                    log[-1].update(warm_rate=record, effective_entropy=.003, baseline_adjustment=receipt)
                    bounded_replicates.check_boost_timer(log[-1], lane, n, spec, seed=seeds[j], workload=workload)
                    files[path] = json.dumps(dict(log=log))
            detail = paired.detail(files, grid, slot=slot, study=study)
            treated = detail['training']['weighted']
            self.assertEqual(treated['lane'], f'lane{1-slot}')
            self.assertEqual([t['changed'] for t in treated['totals']], [0, 2*study.ROUNDS])
            # A valid receipt in the wrong lane must never pass.
            a, b = ('lane0/0019.ready.json', 'lane1/0019.ready.json')
            swapped = {**files, a: files[b], b: files[a]}
            with self.assertRaises(ValueError):
                paired.detail(swapped, grid, slot=slot, study=study)
            # Leave the applied treatment digest intact, corrupt only its
            # ordinary alternative. Checking each learner alone would miss it.
            path = treated['lane']+'/0000.ready.json'
            bad = json.loads(files[path])
            bad['log'][-1][study.FIELD]['base'] = 'a'*64
            files[path] = json.dumps(bad)
            with self.assertRaisesRegex(ValueError, 'Changed opening'):
                paired.detail(files, grid, slot=slot, study=study)


if __name__ == '__main__':
    unittest.main()
