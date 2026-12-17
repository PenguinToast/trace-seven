"""Match complete panels and check the detached belief negative control."""
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from belief_curve import ARMS, curve
from scorecard import FINAL, TRANSFER
from test_scorecard import fixtures


class BeliefCurveTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def panel(self, lane, arm, stage, *, move=None, seed=17):
        path = self.root / lane / arm / str(stage)
        path.mkdir(parents=True)
        identity = lane if lane == 'scratch' and stage == 0 else str(path)
        checkpoint = hashlib.sha256(identity.encode()).hexdigest()
        for rival in FINAL:
            rows = list(fixtures(4, (rival,)))
            for i, row in enumerate(rows):
                row.update(checkpoint=checkpoint, seed=seed)
                is_net = 'net' in (row['corp'], row['runner'])
                outcome = row['outcome']
                outcome.update(steps=110, reason='points', i=i)
                if is_net:
                    improves = arm == 'shared' and stage and rival in TRANSFER and row['index'] < 2
                    outcome['winner'] = 'runner' if row['runner'] == 'net' and improves else 'corp'
                if move is not None and row['index'] == 0 and is_net == (move == 'candidate'):
                    outcome['steps'] += 1
            if arm == 'detached':
                rows.reverse()
            (path / (rival + '.jsonl')).write_text(''.join(json.dumps(r) + '\n' for r in rows), encoding='utf8')
        return path

    def test_raw_rates_transfer_clustering_and_reordered_detached_equivalence(self):
        for stage in (0, 1024):
            for arm in ARMS:
                self.panel('scratch', arm, stage)
        report = curve(self.root)
        self.assertEqual(report['deals'], 4)
        self.assertEqual(report['detached_verified'], [
            dict(lane='scratch', stage=s, controls=28, candidates=32) for s in (0, 1024)])
        rows = {(r['stage'], r['group']): r for r in report['rows'] if r['seat'] == 'runner'}
        effect = rows[1024, 'transfer']['shared_minus_none']
        self.assertEqual(effect['delta_pp'], 50.)
        self.assertAlmostEqual(effect['paired95_pp'][0], 50. - 1.959964 * 100 / 12**.5, places=5)
        self.assertEqual(effect['paired95_pp'][1], 100.)
        self.assertEqual(rows[1024, 'transfer']['shared']['since_zero'], effect)
        self.assertEqual(rows[1024, 'transfer']['shared']['games'], 12)
        self.assertEqual(rows[1024, 'hard']['shared_minus_none']['delta_pp'], 0.)
        for opponent in TRANSFER:
            self.assertEqual(rows[1024, opponent]['shared']['wins'], 2)
            self.assertEqual(rows[1024, opponent]['detached_minus_none']['delta_pp'], 0.)
        self.assertIsNone(rows[0, 'transfer']['shared_minus_none']['paired95_pp'])

    def test_partial_panels_do_not_supply_unpaired_effects(self):
        self.panel('imitation', 'shared', 25)
        path = self.panel('imitation', 'none', 25)
        (path / 'plan.json').write_text('{}', encoding='utf8')
        result = curve(self.root)
        self.assertIn('imitation/none/25', result['pending'])
        self.assertIn('scratch/detached/25', result['pending'])
        self.assertFalse(result['detached_verified'])
        self.assertEqual(len(result['rows']), 10)
        for row in result['rows']:
            self.assertNotIn('shared_minus_none', row)
            self.assertNotIn('since_zero', row['shared'])

    def test_detached_fails_even_when_only_a_candidate_step_count_changes(self):
        self.panel('imitation', 'none', 0)
        self.panel('imitation', 'detached', 0, move='candidate')
        with self.assertRaisesRegex(ValueError, 'detached and none outcomes'):
            curve(self.root)

    def test_both_lanes_must_have_the_same_settings_and_control_outcomes(self):
        self.panel('scratch', 'none', 0)
        self.panel('imitation', 'none', 0, move='control')
        with self.assertRaisesRegex(ValueError, 'control outcomes'):
            curve(self.root)
        self.panel('scratch', 'shared', 0, seed=40)
        with self.assertRaisesRegex(ValueError, 'Unmatched panel settings'):
            curve(self.root)


if __name__ == '__main__':
    unittest.main()
