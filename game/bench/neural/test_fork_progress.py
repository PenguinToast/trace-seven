"""Matching is within an optimizer lineage and only before the first update."""
from copy import deepcopy
import unittest

import fork_progress as progress


def sample():
    evidence = [{}, {}, {}]
    for name in progress.fork_receipt.INITIAL:
        first = dict(input=name, choices='trace', checked='checked', decisions=14)
        evidence[0][name] = dict(first=first, mode='ordinary')
        for wave, arm in enumerate(progress.fork_receipt.ORDER[name.split('/')[0]]):
            evidence[wave+1][name] = dict(first=first.copy(), mode=arm,
                                          shared=dict(openings='opening', roots=4, common='common'))
    return evidence


class MatchedTest(unittest.TestCase):
    def test_require_same_ordinary_line_and_same_target_rows(self):
        starts = sample()
        progress.compare(starts)
        learner = 'traverse-b/lane1'
        for wave, key, field in [(1, 'first', 'input'), (2, 'first', 'choices'), (1, 'first', 'checked'),
                                  (2, 'shared', 'openings'), (1, 'shared', 'roots'), (2, 'shared', 'common')]:
            broken = deepcopy(starts)
            broken[wave][learner][key][field] = 'different'
            with self.assertRaises(ValueError):
                progress.compare(broken)
        starts[2][learner]['mode'] = starts[1][learner]['mode']
        with self.assertRaises(ValueError):
            progress.compare(starts)

    def test_allow_a_partial_latest_publication_only(self):
        starts = sample()
        del starts[2]['traverse-b/lane1']
        progress.compare(starts)
        del starts[1]['traverse-b/lane1']
        with self.assertRaisesRegex(ValueError, 'Incomplete predecessor'):
            progress.compare(starts)
        progress.compare(starts[:2])
        with self.assertRaises(ValueError):
            progress.compare([starts[0], {}])


if __name__ == '__main__':
    unittest.main()
