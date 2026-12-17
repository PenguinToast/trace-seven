"""Paired development results share openings across opponents and distinguish seat-specific endings."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from breakdown import changes, ending_paths, events, study
from scorecard import FINAL, load
from test_scorecard import fixtures
import test_fork_curve as panels


class BreakdownTest(unittest.TestCase):
    def setUp(self):
        fixture = panels.ForkTest()
        self.addCleanup(fixture.doCleanups)
        fixture.setUp()
        self.base, self.fork = fixture.base, fixture.fork

    def edit(self, opponent, update):
        path = self.fork / 'scratch-000032-panel-fake' / (opponent + '.jsonl')
        rows = list(map(json.loads, path.read_text().splitlines()))
        update(rows)
        path.write_text(''.join(json.dumps(row) + '\n' for row in reversed(rows)))

    def test_shared_deals_cluster_opponents_and_keep_path_denominators(self):
        def flatlines(rows):
            for row in rows:
                if row['runner'] == 'net' and row['index'] >= 2:
                    row['outcome']['reason'] = 'flatline'

        for opponent in ('medium', 'guarded'):
            self.edit(opponent, flatlines)
        result = study(self.base, self.fork, lane='scratch')
        self.assertEqual((result['start'], result['at']), (32, 32))
        rows = {(r['seat'], r['group']): r for r in result['lanes']['scratch']['rows']}
        main = rows['runner', 'medium+guarded']
        self.assertEqual((main['before'], main['after'], main['games']), (0, 4, 8))
        # The same two deals swing twice. Four independent clusters, not eight.
        self.assertAlmostEqual(main['paired95'][0], .5 - 1.959964 / 12**.5, places=6)
        path = main['paths']['corp/flatline']
        self.assertEqual((path['before'], path['after'], path['paired95']), (0, 4, main['paired95']))
        self.assertEqual(rows['corp', 'medium+guarded']['paths']['corp/flatline']['after'], 0)
        self.assertEqual(rows['runner', 'past']['after'], 2)
        self.assertEqual(rows['runner', 'hard']['after'], 0)
        self.assertIsNone(rows['runner', 'hard']['paired95'])

    def test_caps_are_nonwins_and_separate_from_other_endings(self):
        def cap(rows):
            result = next(r['outcome'] for r in rows if r['index'] == 0 and r['runner'] == 'net')
            del result['winner'], result['reason']
            result.update(step_cap=3000, steps=3000, turns=150)

        self.edit('medium', cap)
        with self.assertRaisesRegex(ValueError, 'step cap'):
            study(self.fork, start=16, at=32)
        # In a larger field a single cap remains inside the scorecard limit.
        rows = list(fixtures(48, FINAL, cached=True))
        _, old, _ = load(rows, 0, 48, False)
        before = ending_paths(rows, old)
        cap([r for r in rows if r['corp'] == 'medium'])
        _, new, _ = load(rows, 0, 48, False)
        after = ending_paths(rows, new)
        rivals = ('medium', 'guarded')
        result = changes(events(old, before, 'runner', 'step_cap'),
                         events(new, after, 'runner', 'step_cap'), 'runner', rivals)
        self.assertEqual((result['before'], result['after']), (0, 1))
        self.assertEqual(after[0]['medium', 'net'], 'step_cap')

    def test_reject_mismatched_controls_or_budgets(self):
        with self.assertRaisesRegex(ValueError, 'same budget'):
            study(self.base, self.fork, start=16, at=32)
        self.edit('medium', lambda rows: next(r['outcome'] for r in rows if 'net' not in
                                             (r['corp'], r['runner'])).update(steps=999))
        with self.assertRaisesRegex(ValueError, 'control|Control'):
            study(self.fork)


if __name__ == '__main__':
    unittest.main()
