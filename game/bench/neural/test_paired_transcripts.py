"""De-duplicate at the final audited game boundary, independent of receipt order."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from paired_transcripts import compare


def fixture():
    for lane, menus in [('lane0', ((1, 2), (3, 4))), ('lane1', ((1, 2), (3, 5)))]:
        for i, ids in enumerate(menus):
            records = [dict(deal=j, digest=f'{mark:064x}', winner='runner', steps=3, passes=1)
                       for j, mark in enumerate(ids)]
            if lane == 'lane1':
                records.reverse()
            yield lane, dict(checked=records, disputed=[0], replayed=[0]), dict(
                iteration=i, decisions=3, forced_passes=2)


class PairedHistories(unittest.TestCase):
    def test_one_extra_repeat_and_reversed_audit_rows(self):
        stats, digests = compare(list(fixture())[::-1], rounds=2, games=2)
        self.assertEqual((stats['accepted'], len(digests), stats['matches']), (8, 5, [2, 1]))
        self.assertEqual(stats['same_after_opening'], 1)
        self.assertEqual(stats['decisions'], dict(lane0=6, lane1=6))

    def test_independent_seeds_cannot_claim_a_fully_repeated_opening(self):
        rows = list(fixture())
        with self.assertRaises(ValueError):
            compare(rows, rounds=2, games=2, independent=True)
        rows[2][1]['checked'][0]['digest'] = 'd'*64
        stats, seen = compare(rows, rounds=2, games=2, independent=True)
        self.assertEqual((stats['matches'], len(seen)), ([1, 1], 6))

    def test_reject_missing_or_substituted_deals_and_inconsistent_receipts(self):
        for key, value in [('digest', 'f'*64), ('deal', 0), ('passes', 2), ('winner', 'corp')]:
            rows = list(fixture())
            rows[2][1]['checked'][0][key] = value
            with self.assertRaises(ValueError):
                compare(rows, rounds=2, games=2)
        for rows in (list(fixture())[:-1], list(fixture()) + [next(fixture())]):
            with self.assertRaises(ValueError):
                compare(rows, rounds=2, games=2)


if __name__ == '__main__':
    unittest.main()
