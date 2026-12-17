"""Keep the four common endings and the two seat-specific controls separate."""
import hashlib
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from outcomes import breakdown, run_choices
from scorecard import FINAL, load
from test_scorecard import fixtures


class OutcomesTest(unittest.TestCase):
    def test_capped_game_is_neither_a_real_loss_nor_an_extra_swing(self):
        rows = list(fixtures(144, FINAL))
        for row in rows:
            row['outcome']['reason'] = 'points'
        # Hard Corp also lost on deal 0, so this is not a swing.
        result = rows[1]['outcome']
        result.pop('winner')
        result.pop('reason')
        result.update(step_cap=3000, steps=3000, turns=163)
        _, deals, _ = load(rows, 0, 144, False)
        corp = breakdown(rows, deals)['corp']['hard']
        self.assertEqual(corp['paths']['step_cap']['candidate'], 1)
        self.assertEqual(corp['paths']['runner/points']['candidate'], 47)
        self.assertNotIn('step_cap', corp['lost_while_hard_won'])

    def test_same_seat_paths_and_discordant_deals(self):
        rows = list(fixtures(4, FINAL))
        for row in rows:
            # Hard vs Hard provides a single shared game, even though it
            # supplies the control when evaluating each seat separately.
            if row['corp'] == row['runner'] == 'hard':
                winner, reason = 'corp', 'flatline'
            elif row['runner'] == 'net':
                winner = 'corp' if row['index'] < 2 else 'runner'
                reason = 'flatline' if winner == 'corp' else 'points'
            elif row['runner'] == 'hard':
                winner, reason = 'runner', 'exhaustion'
            else:
                winner, reason = 'corp', 'points'
            row['outcome'].update(winner=winner, reason=reason)
        rows.reverse()
        _, deals, _ = load(rows, 0, 4, False)
        result = breakdown(rows, deals)
        corp, runner = result['corp']['hard'], result['runner']['hard']
        self.assertEqual(corp['hard_wins'], 4)
        self.assertEqual(runner['hard_wins'], 0)
        self.assertEqual(corp['paths']['runner/exhaustion']['candidate'], 4)
        self.assertEqual(runner['paths']['runner/points']['candidate'], 2)
        self.assertEqual(corp['lost_while_hard_won'], {'runner/exhaustion': 4})
        self.assertEqual(runner['won_while_hard_lost'], {'runner/points': 2})
        transfer = result['runner']['transfer']
        self.assertEqual(transfer['games'], 12)
        self.assertEqual(transfer['lost_while_hard_won'], {'corp/flatline': 6})
        self.assertEqual(transfer['won_while_hard_lost'], {})
        metric = transfer['paths']['corp/flatline']
        self.assertEqual(metric['delta'], .5)
        self.assertAlmostEqual(metric['paired95'][0], .5 - 1.959964 / 12**.5, places=6)
        rows[0]['outcome'].update(winner='runner', reason='flatline')
        with self.assertRaisesRegex(ValueError, 'ending'):
            breakdown(rows, deals)

    def test_run_counts_use_visible_zones_and_require_matching_snapshot(self):
        root = [2, 0, 0, 0, 0, 0, 0, 0, 1]
        advanced = [*root[:6], 2, 0, 1]
        central = [*root[:8], 0]
        # The actual hidden assignment isn't required.
        rows = [dict(game='test/0', decision='run', state=[1, 1, 1], slots=[root, advanced]),
                dict(game='test/0', decision='credit', state=[1, 1, 2], slots=[central]),
                dict(game='test/0', decision='credit', state=[1, 1, 3], slots=[root]),
                dict(game='test/0', decision='advance', state=[0, 0, 1], slots=[])]
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / 'validation.jsonl'
            path.write_text(''.join(json.dumps(row) + '\n' for row in rows))
            manifest = dict(version=2, seed='test', games=1, observations=4, checkpoint='a'*64,
                            digest=hashlib.sha256(path.read_bytes()).hexdigest(), inconsistent=0)
            Path(str(path) + '.manifest.json').write_text(json.dumps(manifest))
            runs = run_choices(path, 'a'*64)
            self.assertEqual(runs['all'], dict(observations=3, runs=1))
            self.assertEqual(runs['advanced'], dict(observations=1, runs=1))
            self.assertEqual(runs['unadvanced'], dict(observations=1, runs=0))
            self.assertEqual(runs['no_unknown_remote'], dict(observations=1, runs=0))
            with self.assertRaisesRegex(ValueError, 'mismatched'):
                run_choices(path, 'b'*64)
            with path.open('a') as stream:
                print(json.dumps(rows[0]), file=stream)
            with self.assertRaisesRegex(ValueError, 'eligible'):
                run_choices(path, 'a'*64)


if __name__ == '__main__':
    unittest.main()
