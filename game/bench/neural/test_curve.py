"""Paired learning curves use the same deals even while later panels are running."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import compare_panels, curve, family_effects
from scorecard import Deal, FINAL, TRANSFER
from test_scorecard import fixtures


class CurveTest(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        plan = dict(fixed=dict(evaluation=4, training='test', imitation='2'*64, rival='3'*64),
                    steps=[dict(end=4096, evaluate=True), dict(end=16384, evaluate=True)])
        (self.root / 'experiment.json').write_text(json.dumps(plan))

    def panel(self, lane, end, wins, *, control=None, **override):
        name = f'{lane}-{end:06d}'
        folder = self.root / (name + '-panel')
        folder.mkdir()
        digest = str((1 if lane == 'scratch' else 2) + (3 if end else 0)) * 64
        (folder / 'plan.json').write_text(json.dumps(dict(checkpoint=digest)))
        (self.root / (name + '.json')).write_text(json.dumps(dict(sha256=digest)))
        for opponent in FINAL:
            with (folder / (opponent + '.jsonl')).open('w') as out:
                for row in fixtures(4, (opponent,)):
                    row.update(checkpoint=digest, deals='test-development', selective=True)
                    if control:
                        row['control_reference'] = control * 63 + str(FINAL.index(opponent))
                        row['split_controls'] = True
                    row.update(override)
                    if 'net' in (row['corp'], row['runner']):
                        seat = 'corp' if row['corp'] == 'net' else 'runner'
                        won = wins(row['index'], seat, opponent)
                        row['outcome']['winner'] = 'corp' if won == (seat == 'corp') else 'runner'
                    print(json.dumps(row), file=out)
        summary = dict(lane=lane, end=end, report=folder.name)
        (self.root / (name + '-dev.json')).write_text(json.dumps(summary))

    def test_interrupted_run_and_clustered_changes(self):
        self.assertEqual(curve(self.root)['rows'], [])
        self.panel('scratch', 0, lambda i, s, o: False)
        self.panel('imitation', 0, lambda i, s, o: i < 2)
        self.panel('scratch', 4096, lambda i, s, o: s == 'runner' and o != 'hard' and i < 2)
        partial = curve(self.root)
        self.assertIn('imitation-004096', partial['pending'])
        self.assertNotIn('imitation_minus_scratch', partial['rows'][-1])
        self.panel('imitation', 4096, lambda i, s, o: True)
        report = curve(self.root)
        self.assertEqual(len(report['pending']), 2)
        rows = {(r['seat'], r['group']): r for r in report['rows'] if r['games'] == 4096}
        transfer = rows['runner', 'transfer']
        self.assertEqual(transfer['scratch']['rate'], .5)
        self.assertEqual(transfer['imitation']['since_zero']['delta'], .5)
        self.assertEqual(transfer['imitation_minus_scratch']['delta'], .5)
        # Two of four openings improved against all three transfer opponents.
        # There are four independent deal clusters, not twelve observations.
        lower, upper = transfer['scratch']['since_zero']['paired95']
        self.assertAlmostEqual(lower, .5 - 1.959964 / 12**.5, places=6)
        self.assertEqual(upper, 1)
        self.assertEqual(rows['runner', 'hard']['imitation_minus_scratch']['delta'], 1)
        self.assertIsNone(rows['runner', 'hard']['scratch']['since_zero']['paired95'])
        self.assertEqual(rows['corp', 'transfer']['scratch']['rate'], 0)

    def test_repeat_requires_fresh_deals_and_keeps_policies(self):
        self.panel('scratch', 0, lambda *_: False, control='a')
        self.panel('imitation', 0, lambda *_: True, control='a')
        paths = self.root / 'imitation-000000-panel', self.root / 'scratch-000000-panel'
        with self.assertRaisesRegex(ValueError, 'Repeated deal stream'):
            compare_panels(*paths, repeats=[paths])
        self.panel('scratch', 4096, lambda *_: True, deals='second', checkpoint='1'*64, control='b')
        self.panel('imitation', 4096, lambda *_: False, deals='second', checkpoint='2'*64, control='b')
        repeat = self.root / 'imitation-004096-panel', self.root / 'scratch-004096-panel'
        report = compare_panels(*paths, repeats=[repeat])
        self.assertEqual(report['streams'], ['test-development', 'second'])
        self.assertEqual(report['deals'], 8)
        self.assertTrue(all(row['delta'] == 0 for row in report['rows']))
        with self.assertRaisesRegex(ValueError, 'Repeat changed'):
            compare_panels(*paths, repeats=[repeat[::-1]])
        self.panel('scratch', 8192, lambda *_: True, deals='third', checkpoint='1'*64, control='b')
        self.panel('imitation', 8192, lambda *_: True, deals='third', checkpoint='2'*64, control='b')
        stale = self.root / 'imitation-008192-panel', self.root / 'scratch-008192-panel'
        with self.assertRaisesRegex(ValueError, 'fresh isolated controls'):
            compare_panels(*paths, repeats=[repeat, stale])
        with self.assertRaisesRegex(ValueError, 'family pairs'):
            compare_panels(*paths, families=True)

    def test_omitting_both_variants_finds_gain_confined_to_one_runner_family(self):
        new, old = [], []
        for c in range(12):
            for r in range(12):
                for variant in 'ab':
                    labels = (f'dev-corp-{c+1}-{variant}', f'dev-runner-{r+1}-{variant}')
                    for target, won in [(old, False), (new, r == 0)]:
                        winners = {(o, 'net'): 'runner' if won else 'corp' for o in TRANSFER}
                        winners.update({(o, 'hard'): 'runner' if c == 3 else 'corp' for o in TRANSFER})
                        target.append(Deal((), (), labels, winners))
        result = family_effects(new, old, 'runner', TRANSFER)
        self.assertEqual(result['own']['improved'], 1)
        self.assertEqual(result['own']['tied'], 11)
        self.assertEqual(result['own']['families']['dev-runner-1'], dict(games=72, before=0, after=72, hard=6))
        self.assertEqual(result['own']['leave_one_out'], [0, 1/11])
        self.assertEqual(result['opposing']['improved'], 12)
        self.assertEqual(result['opposing']['leave_one_out'], [1/12, 1/12])
        with self.assertRaisesRegex(ValueError, 'family pairs'):
            family_effects(new[:-1], old[:-1], 'runner', TRANSFER)

    def test_reject_mismatched_panels(self):
        self.panel('scratch', 0, lambda *args: True)
        self.panel('imitation', 0, lambda *args: False, seed=99)
        with self.assertRaisesRegex(ValueError, 'Unmatched settings or deals'):
            curve(self.root)

    def test_reject_stale_stage(self):
        self.panel('imitation', 4096, lambda *args: False)
        (self.root / 'imitation-004096.json').write_text(json.dumps(dict(sha256='b'*64)))
        with self.assertRaisesRegex(ValueError, 'Wrong checkpoint'):
            curve(self.root)

    def test_reject_changed_frozen_control_before_caching(self):
        for lane in ('scratch', 'imitation'):
            self.panel(lane, 0, lambda *args: False)
        log = self.root / 'imitation-000000-panel/past.jsonl'
        rows = [json.loads(line) for line in log.read_text().splitlines()]
        record = next(r['outcome'] for r in rows if 'net' not in (r['corp'], r['runner']))
        record['winner'] = 'runner' if record['winner'] == 'corp' else 'corp'
        log.write_text(''.join(json.dumps(r) + '\n' for r in rows))
        with self.assertRaisesRegex(ValueError, 'changed control winners'):
            curve(self.root)


if __name__ == '__main__':
    unittest.main()
