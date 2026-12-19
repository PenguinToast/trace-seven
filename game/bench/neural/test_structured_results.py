"""Check the paired evidence, including changes in the untrained policy."""
from copy import deepcopy
from dataclasses import replace
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import heads_replicates as heads
import link_replicates as links
import structured_results as reader
import test_heads_replicates as fixtures
import test_link_replicates as pairs


ARMS = reader.PROFILES
STUDY = replace(links.LINKS, key='runs', rounds=1, arms={a: {'lr': 3e-6} for a in ARMS})


class StructuredResultsTest(unittest.TestCase):
    def test_profile_is_part_of_the_accepted_workload_and_the_training_identity(self):
        cards = {str(i): 1 for i in range(611)}
        decks = [dict(identity='corp', cards=cards), dict(identity='runner', cards={})]
        spec = dict(seed='runs-402-b/0/0', games=432, parallel=128, pairs=[decks]*432)
        raw = json.dumps(dict(rounds=[spec]))
        ordered = json.dumps([spec['pairs']], separators=(',', ':')).encode()
        with patch.object(links, 'REGISTRATIONS', heads.digest(ordered)):
            current, structured = [links.schedule(raw, 'runs-402-b', arm, STUDY)[0] for arm in ARMS]
        self.assertTrue(current['current_links'] and current['access_links'] and current['run_history'])
        self.assertTrue(structured.pop('structured_runs'))
        self.assertEqual(current, structured)
        for arm in ARMS:
            marker, _, check = fixtures.TrainingTest().evidence(
                arm, 'runs-402-b', 571, protocol=STUDY, profile=links.profile(arm, ARMS))
            self.assertEqual(check(marker)[0]['games'], 432)
            for override in [dict(structured_runs=arm == 'current'), dict(current_links=False),
                             dict(access_links=False), dict(run_history=True), dict(seed=569)]:
                with self.subTest(arm=arm, override=override), self.assertRaisesRegex(ValueError, 'Changed'):
                    check(deepcopy(marker), **override)
            marker['identity']['args'][-1] = '--current-links' if arm == 'structured' else '--structured-runs'
            with self.assertRaisesRegex(ValueError, 'commit mismatch'):
                check(marker)

    def test_direct_effect_is_removed_and_past_is_excluded_from_field(self):
        panel = pairs.ComparisonTest.panel
        panels = {name: panel(won) for name, won in {
            'full': [], 'current-before': [], 'current-after': [0],
            'structured-before': [0, 1], 'structured-after': [0, 1, 2]}.items()}
        panels['structured-after'][1][2].winners['past', 'net'] = 'corp'
        costs = {k: dict(games=6912, wall_s=1800) for k in ARMS}
        recorded = links.comparisons(panels, ARMS)
        rows = {(r['seat'], r['opponent']): r
                for r in links.results(panels, costs, recorded, ARMS, field=True)}
        field = rows['runner', 'medium+guarded']
        self.assertEqual((field['games'], field['structured']['after']), (288, 6))
        self.assertEqual(field['gain_difference']['pp'], 0)
        self.assertAlmostEqual(field['endpoint']['pp'], 200/144)
        self.assertEqual(field['families']['own']['improved'], 2)
        self.assertLess(rows['runner', 'transfer']['gain_difference']['pp'], 0)
        self.assertEqual(rows['runner', 'hard']['endpoint']['pp'], 0)
        self.assertEqual(rows['corp', 'medium+guarded']['gain_difference']['pp'], 0)
        with self.assertRaisesRegex(ValueError, 'paired outcomes'):
            list(links.results(panels, costs, recorded[::-1], ARMS, field=True))


if __name__ == '__main__':
    unittest.main()
