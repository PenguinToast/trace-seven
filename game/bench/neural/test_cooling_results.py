"""Independent E1138 synthetic comparisons. Do not open real panels."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cooling_results as study
from scorecard import Deal


def panel(i):
    labels = (f'c{i//12}-a', f'r{i%12}-a')
    winners = {}
    for rival in study.FINAL:
        winners['net', rival] = 'runner'
        winners[rival, 'net'] = 'corp'
        winners['hard', rival] = winners[rival, 'hard'] = 'runner'
    return Deal(labels, labels, labels, winners)


def fixture():
    def games():
        old = [panel(i) for i in range(144)]
        new = deepcopy(old)
        for i, item in enumerate(new):
            for rival in study.TRANSFER:
                if i < 72:
                    item.winners[rival, 'net'] = 'runner'
                if i >= 132:
                    old[i].winners[rival, 'net'] = 'runner'
            # Hard moves against the treatment and cannot decide the transfer gate.
            old[i].winners['hard', 'net'] = 'runner'
        return old, new
    return {g: {r: games() for r in study.RATES} for g in study.GRIDS}


class TestCooling(unittest.TestCase):
    def test_identical_changes_cancel_before_interaction_interval(self):
        grids = fixture()
        delta = study.interactions(grids)['runner']['transfer']
        self.assertEqual(delta['net_by_grid'], [0, 0])
        self.assertIsNone(delta['paired95_pp'])
        for block in grids.values():
            block['6e-6'] = block['6e-6'][::-1]
        delta = study.interactions(grids)['runner']
        self.assertAlmostEqual(delta['transfer']['pp'], 100*120/144)
        self.assertEqual(delta['transfer']['net_by_grid'], [360, 360])
        self.assertEqual(delta['medium_guarded']['net_by_grid'], [240, 240])
        self.assertIsNotNone(delta['transfer']['paired95_pp'])

    def test_shared_deals_are_not_independent_samples(self):
        result = study.analyze(fixture())
        self.assertTrue(result['primary']['passed'])
        runner = result['rows']['runner']
        pooled = runner['transfer']['pooled']
        self.assertEqual(pooled['openings'], 288)
        self.assertEqual(pooled['games'], 1728)
        self.assertEqual(pooled['hard_control'], dict(games=864, wins=864))
        self.assertEqual((pooled['gained'], pooled['lost']), (864, 144))
        self.assertAlmostEqual(pooled['gain']['pp'], 100*60/144)
        self.assertEqual(pooled['gain'], runner['transfer']['by_rate']['3e-6']['gain'])
        self.assertEqual(runner['hard']['pooled']['gain']['pp'], -100)
        self.assertEqual(result['rows']['corp']['hard']['pooled']['after'], 0)
        omissions = runner['transfer']['omit_one_family_pp']
        self.assertAlmostEqual(omissions['opposing']['c0'], 100*48/132)
        self.assertAlmostEqual(omissions['opposing']['c11'], 100*72/132)
        self.assertEqual(len(omissions['own']), 12)

    def test_sibling_disagreement_collapses_within_each_opening(self):
        grids = fixture()
        for block in grids.values():
            block['6e-6'] = block['6e-6'][::-1]
        row = study.summary(grids, 'runner', study.TRANSFER)
        self.assertEqual(row['gain']['pp'], 0)
        self.assertIsNone(row['gain']['paired95_pp'])
        self.assertEqual(row['gained'], row['lost'])

    def test_each_primary_condition_is_required(self):
        base = study.analyze(fixture())['rows']
        for group, key in [('by_grid', 'sweep-b'), ('by_rate', '3e-6')]:
            rows = deepcopy(base)
            rows['runner']['transfer'][group][key]['gain']['pp'] = 0
            self.assertFalse(study.primary(rows)['passed'])
        for i in range(2):
            rows = deepcopy(base)
            rows['corp']['hard']['pooled']['caps'][i] = 1
            self.assertFalse(study.primary(rows)['passed'])
        rows = deepcopy(base)
        rows['runner']['transfer']['pooled']['gain']['paired95_pp'] = None
        self.assertFalse(study.primary(rows)['passed'])
        base['runner']['past']['pooled']['gain']['pp'] = -1
        self.assertTrue(study.primary(base)['passed'])
        base['runner']['medium']['pooled']['gain']['pp'] = 0
        self.assertFalse(study.primary(base)['passed'])

    def test_changed_sibling_deal_or_control_rejected(self):
        grids = fixture()
        old, new = grids['sweep-b']['6e-6']
        for games in old, new:
            games[0], games[1] = games[1], games[0]
        with self.assertRaisesRegex(ValueError, 'sibling'):
            study.alignment(grids)
        for games in old, new:
            games[0], games[1] = games[1], games[0]
            games[1].winners['past', 'hard'] = 'corp'
        with self.assertRaisesRegex(ValueError, 'controls'):
            study.alignment(grids)

    def test_reversed_training_rates_use_the_right_sibling_and_temperature(self):
        field = study.circuit_panels.study(sweep=True)

        def panels(cold, warm):
            name, lane = cold.parts[-2:]
            self.assertEqual(cold, study.COLD/name/lane)
            self.assertEqual(warm, field.root/name/(lane+'-120'))
            ref = dict(deals=name+'-dev', seed=17, checkpoint=name+lane, games=144,
                       pool='dev', start=0, past=field.plan.PAST_SHA, temperature=.6,
                       controls={k: name+k for k in study.FINAL})
            return 'temperature', dict(ref, temperature=.3), ref, 'cold', 'warm'

        with patch('cooling_trial.run'), patch.object(study, 'matched_panels', side_effect=panels):
            groups, metadata = study.load()
        self.assertEqual(groups['sweep-b']['3e-6'], ('warm', 'cold'))
        self.assertEqual(metadata['sweep-a']['6e-6']['lane'], 'lane1')
        self.assertEqual(metadata['sweep-b']['6e-6']['lane'], 'lane0')

    def test_replication_keeps_the_lower_rate_primary_and_uses_both_grids(self):
        grids = dict(zip(study.LATER, fixture().values(), strict=True))
        for block in grids.values():
            block['6e-6'] = block['6e-6'][::-1]
        result = study.replicate(grids)
        self.assertTrue(result['primary']['passed'])
        self.assertEqual(result['rows']['runner']['transfer']['pooled']['gain']['pp'], 0.)
        self.assertAlmostEqual(result['interaction']['runner']['transfer']['pp'], 100*120/144)
        second = grids['sustain-b']
        second['3e-6'] = (second['3e-6'][0],)*2
        result = study.replicate(grids)
        self.assertFalse(result['primary']['passed'])
        self.assertFalse(result['primary']['checks']['both_grids'])
        with self.assertRaisesRegex(ValueError, 'development grid'):
            study.replicate(fixture())

    def test_no_scores_before_verified_evidence(self):
        with patch('cooling_trial.run', side_effect=ValueError('Incomplete')) as run, \
                patch.object(study, 'matched_panels') as panels:
            with self.assertRaisesRegex(ValueError, 'Incomplete'):
                study.load()
            run.assert_called_once_with(False)
            panels.assert_not_called()


if __name__ == '__main__':
    unittest.main()
