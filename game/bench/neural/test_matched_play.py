"""Use exact tapes and referee evidence on the same deals, including forced passes."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from matched_play import compare


class MatchedPlayTest(unittest.TestCase):
    def setUp(self):
        self.files = {}
        for i in range(2):
            self.files[f'lane{i}-workload.json'] = b'shared'
            for update in (0, 1):
                stem = f'lane{i}/{update:04d}'
                self.files[stem+'.choices.json'] = json.dumps([[0, 1], [1, i*update, 0]])
                rows = [dict(deal=d, steps=3+d, passes=1, winner='corp', digest=str(i*d*update)*64)
                        for d in (1, 0)]
                self.files[stem+'.audit.json'] = json.dumps(dict(checked=rows, replayed=[], disputed=[]))

    def test_winners_can_match_after_different_play(self):
        self.assertEqual(compare(self.files, 2, 2), dict(opening=2, later=2, identical=1, same_winner=2,
                                                        median_equal_choices_before_divergence=1))

    def test_changed_opening_and_incomplete_or_inconsistent_evidence_are_rejected(self):
        for n, tape in [(0, [[0, 1], [1, 1, 0]]), (1, [[0, 1], [1]]), (1, [[0, 1], [1, 0, 0]])]:
            with self.assertRaises(ValueError):
                compare(dict(self.files, **{f'lane1/{n:04d}.choices.json': json.dumps(tape)}), 2, 2)
