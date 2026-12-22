"""E1102. A score-only analysis must never substitute for ordinary archive checks."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scored_history as history


PIN = history.PINS['relay.verified.json'][2]


class RelayScores(unittest.TestCase):
    def test_reject_unknown_report_before_reading_scores(self):
        with patch.object(history, '_outcome_files') as outcomes, self.assertRaisesRegex(ValueError, 'Unknown'):
            history.relay_scores('0'*64)
        outcomes.assert_not_called()

    def test_outcome_digests_are_course_specific_and_bound_to_the_report(self):
        for name in ('stride', 'credit', 'cache', 'sweep', 'sustain', 'grow'):
            field = history.panels.study(**{name: True})
            with self.subTest(name=name), patch.object(history, '_outcome_files') as outcomes:
                with self.assertRaisesRegex(ValueError, 'Unknown terminal scores'):
                    history.scores_only(field, PIN)
                outcomes.assert_not_called()
        self.assertEqual(len(set(history.OUTCOMES.values()) | {history.RELAY_OUTCOMES}), 7)

    def test_compare_only_shared_results_but_require_the_entire_grid(self):
        games = [SimpleNamespace(families=divmod(i, 12), identities=('x', 'y'), lists=(i, i),
                                 labels=('a', 'b'), capped=False,
                                 winners={('net', 'past'): 'corp', ('hard', 'past'): 'runner'})
                 for i in range(144)]
        expected = history._paired(games)
        games[0].winners['net', 'past'] = 'runner'
        self.assertEqual(history._paired(games), expected)
        games[0].winners['hard', 'past'] = 'corp'
        self.assertNotEqual(history._paired(games), expected)
        with self.assertRaisesRegex(ValueError, 'grid'):
            history._paired([games[0], *games[:-1]])
        games[0].capped = True
        with self.assertRaisesRegex(ValueError, 'capped'):
            history._paired(games)

    def test_default_analysis_never_falls_back_on_missing_archives(self):
        import course_trend
        with (patch.object(course_trend, 'archived', side_effect=FileNotFoundError) as archive,
              patch.object(course_trend, 'relay_scores') as scores):
            with self.assertRaises(FileNotFoundError):
                course_trend.collect(history.PINS['cache.verified.json'][2])
            self.assertEqual(archive.call_args.args[0].receipt, 'relay.verified.json')
            scores.assert_not_called()

    @unittest.skipUnless(Path('.neural/relay-field-e859/through-240.json').is_file(),
                         'Needs the operator E859 development records')
    def test_checked_historical_scores_do_not_read_model_files(self):
        original = Path.open

        def checked(path, *args, **kwargs):
            self.assertIn(path.suffix, ('.jsonl', '.json'))
            return original(path, *args, **kwargs)

        with patch.object(Path, 'open', checked):
            # The old physical reader still requires the two terminal
            # archives as well as the input package, even after retirement.
            paths = history.sources(history.panels.study(relay=True), PIN)
            self.assertEqual({p.name for p in paths}, {'inputs.tar.gz', 'relay-a.tar.gz', 'relay-b.tar.gz'})
            proof, rows = history.relay_scores(PIN)
            self.assertEqual(set(rows), {'relay-a', 'relay-b'})
            self.assertEqual(sum(len(v) for v in rows.values()), 12)
            self.assertEqual(proof['growth']['240']['corp']['hard']['base']['games'], 288)
            with patch.object(history, 'RELAY_OUTCOMES', '0'*64), self.assertRaisesRegex(ValueError, 'game records'):
                history.relay_scores(PIN)


if __name__ == '__main__':
    unittest.main()
