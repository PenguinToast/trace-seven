"""Cross-arm checks independent of the sampled loss receipt validator."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sample_replicates as study
from scorecard import Deal, FINAL, TRANSFER


def fixture():
    n = study.SAMPLE.rounds
    runs, openings = {}, {}
    for arm in study.SAMPLE.arms:
        openings[arm] = dict(rollout='same', behavior='same', recovery={})
        item = dict(steps=16384, choices=10000, receipt=None)
        if arm != 'control':
            receipt = dict(mode=arm, population_steps=16384, population_choices=10000,
                           population_blocks=1024, selected_blocks=512, batches=16)
            item = dict(steps=8192, choices=5200, receipt=receipt)
        runs[arm] = dict(games=432*n, decisions=10000*n, wall_s=1800,
                         coverage=[deepcopy(item) for _ in range(2*n)])
    return runs, openings


def panel(arm):
    rows = []
    for i in range(144):
        wins = {}
        for rival in FINAL:
            wins[rival, 'hard'] = wins['hard', rival] = 'corp'
            gain = arm == 'priority' and i == 0 and rival in TRANSFER
            wins[rival, 'net'] = 'runner' if gain else 'corp'
            wins['net', rival] = 'corp'
        rows.append(Deal((), (), (f'c{i//12}-a', f'r{i%12}-a'), wins))
    return {}, rows


class SampleStudyTests(unittest.TestCase):
    def test_accepted_counts_and_optimized_subset(self):
        runs, opening = fixture()
        study.coverage(runs, opening)
        self.assertEqual(runs['control']['ppo_work']['step_fraction'], 1)
        self.assertEqual(runs['uniform']['ppo_work']['step_fraction'], .5)
        self.assertEqual(runs['priority']['ppo_work']['choice_fraction'], .52)
        self.assertEqual(runs['priority']['decisions'], 160000)
        for mutate in (
                lambda r, o: o['priority'].update(behavior='different'),
                lambda r, o: r['uniform']['coverage'][0]['receipt'].update(population_steps=16380),
                lambda r, o: r['control']['coverage'][1].update(receipt={}),
                lambda r, o: r['priority']['coverage'][0]['receipt'].update(batches=15),
                lambda r, o: r['priority']['coverage'][-1].update(choices=200000)):
            trial, starts = fixture()
            mutate(trial, starts)
            with self.assertRaises(ValueError):
                study.coverage(trial, starts)

    def test_reversed_training_keeps_directions_and_time_denominators(self):
        runs, _ = fixture()
        order = ['priority', 'uniform', 'control']
        panels = {a: panel(a) for a in ['full', 'direct', *order, *(k+'-mid' for k in order)]}
        pairs = [('full', 'direct'), *((a, b) for b in order for a in ('full', 'direct')),
                 ('control', 'uniform'), ('control', 'priority'), ('uniform', 'priority')]
        recorded = [dict(before=a, treatment=b, rows=list(study.heads.compare(panels[a], panels[b])))
                    for a, b in pairs]
        def results():
            return [r for r in study.results(panels, runs, order, recorded)
                    if r['seat'] == 'runner' and r['opponent'] == 'transfer']

        mid, end = results()
        self.assertEqual((mid['at_games'], end['at_games']), (3456, 6912))
        self.assertNotIn('pp_per_training_hour', mid['since_direct']['uniform'])
        self.assertEqual(mid['differences']['uniform-priority']['pp'], 0)
        self.assertAlmostEqual(end['differences']['uniform-priority']['pp'], 100/144)
        self.assertAlmostEqual(end['since_direct']['priority']['pp_per_training_hour'], 200/144)
        panels['priority-mid'][1][0].winners['hard', 'hard'] = 'runner'
        with self.assertRaises(ValueError):
            results()
        panels['priority-mid'] = panel('priority-mid')
        recorded.pop()
        with self.assertRaises(ValueError):
            results()
