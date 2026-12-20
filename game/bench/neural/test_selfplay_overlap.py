"""Matched chance schedules can produce different play. Fresh seeds can repeat play."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from selfplay_overlap import count


class TestOverlap(unittest.TestCase):
    def test_same_deal_and_same_transcript_are_separate_counts(self):
        runs = [('a', [('one', b'a', 0), ('two', b'b', 1)]),
                ('b', [('one', b'a', 0), ('two', b'c', 1), ('three', b'b', 2)])]
        out = count(runs)
        self.assertEqual((out['processed'], out['distinct_deals'], out['distinct_transcripts']), (5, 3, 3))
        self.assertEqual(out['runs']['b'], dict(processed=3, repeated_deals=2, repeated_transcripts=2,
                                                 repeated_at_opening_update=1, new_transcripts=1))
        with self.assertRaises(ValueError):
            count(runs+runs)


if __name__ == '__main__':
    unittest.main()
