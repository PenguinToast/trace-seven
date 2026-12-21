"""Synthetic paired timing checks using the same save cutoffs as the live reader."""
from copy import deepcopy
import json
from math import sqrt
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache_factorial as trial
import circuit_activity


def series(work):
    groups = []
    for device in (0, 1):
        clock = dict(start=0., unix_start=1_800_000_000.+device, runs=[dict(events=[]), dict(events=[])])
        choices = []
        t = 0.
        for j in range(480):
            if j < 32:
                duration, count = 1000, 9_999_999  # Must not enter either clock.
            else:
                block = j//16-2
                cache = (block % 4 in (1, 2)) != bool(device)
                compact = ('00111100'[block % 8] == '1') != bool(device)
                duration, count = work(device, block//4, cache, compact, j % 16)
            t += duration
            clock['runs'][j % 2]['events'].append(dict(event='saved', clock=t, index=j))
            choices.append(count)
        rows = circuit_activity._blocks(clock, device, choices)
        for j, row in enumerate(rows):
            repaired = int(j == 0)
            row.update(cache=row.pop('large'), compact=('00111100'[j % 8] == '1') != bool(device),
                       repairs=repaired, joined=16-repaired)
        groups.append(rows)
    return groups


class Factorial(unittest.TestCase):
    def test_separate_main_and_conditional_effects_and_charge_every_repair(self):
        def work(slot, period, cache, compact, pos):
            seconds = (120, 60, 40, 4)[cache+2*compact]
            return seconds*(slot+1), 200 if compact else 100

        inputs = series(work)
        before = deepcopy(inputs)
        report = trial.report(inputs)
        self.assertEqual(inputs, before)
        self.assertEqual(report, json.loads(json.dumps(report, allow_nan=False)))
        self.assertEqual(report['cluster_starts'], [16, 48, 80, 112, 144, 176, 208])
        for slot, output in enumerate(report['devices']):
            for label, duration in zip(trial.CELLS, [120, 60, 40, 4], strict=True):
                cell = output['cells'][label]
                self.assertEqual(cell['games'], 7*16*432)
                self.assertEqual(cell['interior_games'], 7*12*432)
                self.assertEqual(cell['seconds'], duration*(slot+1)*7*16)
                self.assertEqual(cell['interior_s'], duration*(slot+1)*7*12)
                self.assertEqual(cell['decisions'], (200 if label in ('compact', 'both') else 100)*7*16)
        cells = report['pooled']['cells']
        self.assertEqual(sum(c['games'] for c in cells.values()), 2*448*432)
        self.assertEqual(cells['control']['games_h'], 432*3600/180)
        self.assertEqual(cells['both']['voluntary_s'], 200/6)
        self.assertEqual(cells['both']['interior_decisions'], 14*12*200)
        self.assertEqual([cells[k]['repaired_updates'] for k in trial.CELLS], [1, 0, 0, 1])
        self.assertEqual(sum(c['joined_updates'] for c in cells.values()), 2*448-2)
        effects = report['pooled']['effects']
        expected = dict(cache_standard_verifier=2, cache_compact_verifier=10,
                        compact_standard_builder=3, compact_cached_builder=15, interaction=5,
                        cache=sqrt(20), compact=sqrt(45), both_vs_control=30)
        for term, ratio in expected.items():
            for measure in ('games_h', 'interior_games_h'):
                self.assertAlmostEqual(effects[term][measure]['ratio'], ratio)
            factor = 2 if term.startswith('compact') or term == 'both_vs_control' else 1
            self.assertAlmostEqual(effects[term]['voluntary_s']['ratio'], factor*ratio)

    def test_one_changed_period_on_one_gpu_is_one_of_seven_matched_contrasts(self):
        report = trial.report(series(lambda d, p, c, v, j: (1 if d == p == 0 and c else 4, 100)))
        effect = report['pooled']['effects']['cache']['games_h']
        self.assertAlmostEqual(effect['ratio'], 2**(1/7))
        self.assertEqual(effect['cluster_pct'], [100.]+[0.]*6)
        lo, hi = effect['paired95_pct']
        self.assertAlmostEqual(lo, 100*(2**((1-2.446911851)/7)-1))
        self.assertAlmostEqual(hi, 100*(2**((1+2.446911851)/7)-1))
        lo, hi = effect['leave_one_out_pct']
        self.assertEqual(lo, 0.)
        self.assertAlmostEqual(hi, 100*(2**(1/6)-1))
        for term in ('compact', 'interaction'):
            self.assertEqual(report['pooled']['effects'][term]['games_h']['ratio'], 1.)

    def test_trim_both_learners_at_each_boundary(self):
        def edge(slot, period, cache, compact, pos):
            if cache and pos in (0, 1, 14, 15):
                return 5, 300
            return 1, 100
        effect = trial.report(series(edge))['pooled']['effects']['cache']
        self.assertAlmostEqual(effect['games_h']['ratio'], .5)
        self.assertAlmostEqual(effect['voluntary_s']['ratio'], .75)
        self.assertEqual(effect['interior_games_h']['ratio'], 1.)
        self.assertEqual(effect['interior_voluntary_s']['ratio'], 1.)

    def test_reject_missing_stale_or_misassigned_blocks_even_with_equal_cell_counts(self):
        groups = series(lambda *args: (2, 100))
        for invalid in ([], groups[:1], groups[::-1], [groups[0], groups[0]], [groups[0], groups[1][:-1]]):
            with self.assertRaises(ValueError):
                trial.report(invalid)
        for key in ('compact', 'cache'):
            altered = deepcopy(groups)
            for row in altered[1][:4]:
                row[key] = not row[key]
            with self.assertRaisesRegex(ValueError, 'assignment'):
                trial.report(altered)
        for patch in (dict(start=16), dict(cache=1), dict(compact=0), dict(seconds=float('nan')),
                      dict(interior_s=33), dict(unix_start=0.), dict(interior_decisions=1601),
                      dict(joined=15), dict(repairs=True), dict(decisions=0)):
            altered = deepcopy(groups)
            altered[0][1].update(patch)
            with self.subTest(patch=patch), self.assertRaises(ValueError):
                trial.report(altered)


if __name__ == '__main__':
    unittest.main()
