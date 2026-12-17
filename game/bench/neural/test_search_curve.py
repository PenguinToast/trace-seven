"""Matched frozen-search panels, including incomplete runs and cached controls."""
import hashlib
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from controls import control_checksum
from scorecard import evaluate, FINAL
from search_curve import search_curve
from test_scorecard import fixtures


class SearchCurveTest(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def panel(self, label, *, complete=True, count=2, wrong_key=False, changed=1, profile=True):
        folder = self.root / 'scratch' / label
        folder.mkdir(parents=True)
        settings = None if label == 'base' else dict(count=count, proposals=8, limit=3,
                                                       generator='b'*64 if label == 'learned' else None)
        all_rows = []
        for rival in FINAL:
            rows = list(fixtures(4, (rival,)))
            for i, r in enumerate(rows):
                r.update(split_controls=True, refinement=settings)
                result = r['outcome']
                result.update(i=i, steps=12, reason='points')
                if 'net' not in (r['corp'], r['runner']):
                    continue
                side = 'corp' if r['corp'] == 'net' else 'runner'
                won = label == 'learned' and side == 'runner' and rival != 'hard' and r['index'] < 2
                result['winner'] = 'runner' if won == (side == 'runner') else 'corp'
                if settings:
                    result['refinement'] = dict(windows=3, searched=2, changed=changed, proposals=24,
                        pairs=2*count, rejected=count, kinds=dict(play=[1, 1], run=[1, 0]),
                        zones={'rd': [2, 1], 'ice-new': [2, 1]})
            key = hashlib.sha256((rival + str(wrong_key)).encode()).hexdigest()
            controls = [r for r in rows if 'net' not in (r['corp'], r['runner'])]
            checksum = control_checksum(key, controls)
            for r in rows:
                r.update(control_key=key, control_reference=checksum)
            all_rows.extend(rows)
            with (folder / (rival + '.jsonl')).open('w') as f:
                for r in rows:
                    print(json.dumps(r), file=f)
            if profile:
                with (folder / (rival + '.log')).open('w') as f:
                    if label == 'base':
                        # Cold controls can have exactly as many games as the challenger.
                        print(json.dumps(dict(arena=dict(games=len(controls), steps=12*len(controls),
                                                         seconds=123.))), file=f)
                    print(json.dumps(dict(arena=dict(games=8, steps=96, seconds=1. if not settings else 2.))), file=f)
                    print(json.dumps(dict(seconds=127.)), file=f)
        if complete:
            (folder / 'report.json').write_text(json.dumps(evaluate(all_rows)))

    def test_running_panel_cost_and_matched_effects(self):
        self.assertEqual(search_curve(self.root)['lanes'], {})
        self.panel('base')
        partial = search_curve(self.root)
        self.assertIn('scratch/legal', partial['pending'])
        self.assertEqual(partial['lanes']['scratch']['comparisons'], {})
        self.panel('legal')
        self.panel('learned')
        lane = search_curve(self.root)['lanes']['scratch']
        self.assertEqual(set(lane['comparisons']), {'legal-base', 'learned-base', 'learned-legal'})
        self.assertEqual(lane['comparisons']['learned-base']['time_ratio'], 2.)
        self.assertEqual(lane['arms']['base']['compute']['seconds'], 4.)
        learned = lane['arms']['learned']
        self.assertEqual(learned['compute']['steps'], 32*12)
        self.assertEqual(learned['compute']['skipped'], 32)
        self.assertEqual(learned['compute']['rejected'], 64)
        runner = learned['seats']['runner']['transfer']
        self.assertEqual(runner['rate'], .5)
        self.assertEqual(runner['games'], 12)
        self.assertEqual(runner['kinds']['play']['changed'], 12)
        self.assertEqual(runner['zones']['ice-new']['searched'], 24)
        rows = {(r['seat'], r['group']): r for r in lane['comparisons']['learned-legal']['rows']}
        self.assertEqual(rows['runner', 'transfer']['delta'], .5)
        self.assertAlmostEqual(rows['runner', 'transfer']['paired95'][0], .5-1.959964/12**.5, places=6)
        self.assertEqual(rows['runner', 'hard']['delta'], 0.)
        self.assertEqual(rows['corp', 'transfer']['delta'], 0.)

    def test_unprofiled_panels_and_missing_completion_marker(self):
        self.panel('base', profile=False)
        self.panel('learned', complete=False)
        result = search_curve(self.root)
        self.assertIn('scratch/learned', result['pending'])
        self.assertIsNone(result['lanes']['scratch']['arms']['base']['compute']['seconds'])

    def test_mismatched_world_counts(self):
        self.panel('legal')
        self.panel('learned', count=3)
        with self.assertRaisesRegex(ValueError, 'Different refinement budgets'):
            search_curve(self.root)

    def test_changed_control_key(self):
        self.panel('base')
        self.panel('legal', wrong_key=True)
        with self.assertRaisesRegex(ValueError, 'Vary only'):
            search_curve(self.root)

    def test_inconsistent_decision_counters(self):
        self.panel('legal', changed=2)
        with self.assertRaisesRegex(ValueError, 'Action kinds'):
            search_curve(self.root)


if __name__ == '__main__':
    unittest.main()
