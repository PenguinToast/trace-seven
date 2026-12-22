"""E1278. Check openings, ability to learn across turns and treatment assignment."""
from types import SimpleNamespace
import unittest

import test_stitch_results as old
from span_window import _bind
import unroll_results as reader
from unroll_results import plan, worker


def marker(job, slot, lane, i, record):
    row = old.marker(job, slot, lane, i, record)
    proof = row['unroll'] = row.pop('stitch')
    if proof['enabled']:
        for p in proof['passes']:
            p['cuts'] = 0
    proof['reach'] = dict(games=430, main=30, rounds=12, same16=8, same64=10,
                          pairs=6, pair16=1, pair64=4, sha256='9'*64)
    return row


class Unroll(unittest.TestCase):
    pair = _bind(old.MatchedStitch.pair, plan=plan,
                 reader=SimpleNamespace(detail=reader.detail, heads=reader.paired.heads))
    fixtures = _bind(old.MatchedStitch.fixtures, plan=plan, marker=marker, stitch_parents=plan.adapter,
                     Course=plan.adapter.Course)

    def test_four_arms_only_count_paths_once_and_keep_paired_wins(self):
        data = reader.summarize(*self.pair())
        self.assertEqual(data['games'], 69120)
        for arm, n in [('base', 1), ('unroll', 4)]:
            coverage = data['reach'][arm]
            self.assertEqual(coverage['adjacent'], n * 80)
            self.assertEqual(coverage['counts']['pairs'], 6 * 80)
            self.assertEqual(coverage['counts']['games'], 34400)
        for i, d in enumerate(data['devices']):
            arms = d['detail']['training']
            self.assertEqual(arms['unroll']['lane'], plan.LANES[1-i])
            self.assertEqual(arms['unroll']['memory']['cuts'], 0)
            self.assertEqual(arms['base']['memory']['cuts'], 160)
        row = data['replication']['runner_transfer_40']
        self.assertEqual(row['net_by_grid'], [90, 60])
        self.assertTrue(data['replication']['passes'])

    def test_opening_must_match_even_when_the_reach_counts_agree(self):
        left = {'iteration': 0, 'enabled': False, 'slot': 0, 'passes': [{'cuts': 1}]*2,
                'reach': {'sha256': 'a'*64}}
        right = dict(left, enabled=True, slot=1, passes=[{'cuts': 0}]*2)
        worker.match_opening(left, right)
        with self.assertRaisesRegex(ValueError, 'Unmatched first'):
            worker.match_opening(left, dict(right, reach={'sha256': 'b'*64}))


if __name__ == '__main__':
    unittest.main()
