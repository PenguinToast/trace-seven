"""E1517 program selection, hidden-state separation and live controls."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import click_sequence as c


class Clicks(unittest.TestCase):
    def test_commit_once_across_worlds(self):
        early = np.zeros((16, 4))
        early[2] = .6
        late = np.full((16, 4), .25)
        late[8:] = -.25
        late[4] = [1, -1, 1, 0]
        late[15] = [.6, .8, .6, .8]
        self.assertEqual(c.choose(early, late), dict(plain=0, opening=0, root=8,
                         second=12, third=14, joint=15, short=2, staged=0))
        late[9, 3] = np.nan
        with self.assertRaises(ValueError):
            c.choose(early, late)

    def test_horizon_precedes_terminal_and_any_missing_path_releases_every_arm(self):
        paths = {(i, j): dict(one=.5, end=dict(kind='terminal', winner='corp'))
                 for i in range(16) for j in range(4)}
        one, two, issue = c.table(paths)
        self.assertIsNone(issue)
        self.assertTrue(all(r == [.5]*4 for r in one))
        self.assertTrue(all(r == [-1.]*4 for r in two))
        paths[7, 2]['end'] = dict(kind='invalid', reason='reconstruction')
        self.assertEqual(c.table(paths), (None, None, 'reconstruction'))
        self.assertEqual(c.choose(None, None), dict.fromkeys(c.ARMS, 0))
        del paths[0, 0]
        with self.assertRaises(ValueError):
            c.table(paths)

    def test_alternative_only_on_voluntary_mains_in_the_target_turn(self):
        main = dict(side='runner', count=8, turn=3, main=True)
        self.assertEqual([c.alternate(11, main, 3, j) for j in range(5)], [True, False, True, True, False])
        for change in [dict(side='corp'), dict(main=False), dict(count=1), dict(turn=4)]:
            self.assertFalse(c.alternate(15, {**main, **change}, 3, 2))

    def test_runner_draws_are_common_across_worlds_and_independent_of_timing(self):
        player = c.Sequence.__new__(c.Sequence)
        player.rng = {}
        player.config = dict(jobs=c.schedule('a', 0))
        main = dict(side='runner', count=8, turn=3, phase='action', main=True)
        def pair(key, timing):
            first = player.draw(key, main)
            if timing:
                player.draw(key, dict(main, main=False))
            return first, player.draw(key, main)
        ref = pair((0, 'actual', 7, -1, 'runner'), False)
        self.assertNotEqual(ref[0], ref[1])
        for w in range(4):
            self.assertEqual(ref, pair((1, 'sample', 3, w, 'runner'), True))
        self.assertNotEqual(pair((0, 'sample', 2, 1, 'corp'), True),
                            pair((0, 'sample', 2, 3, 'corp'), True))

    def test_reject_real_prefix_change_and_unearned_move(self):
        job = c.schedule('a', 0)[0]
        info = dict(prefix='aa')
        p = dict(**job, root_info=info, choices=c.choose(None, None),
                 issue='invalid', one=None, two=None)
        out = dict(mains=1, changes=0, winner='corp')
        r = dict(**job, root_info=info, **dict.fromkeys(c.ARMS, out))
        self.assertEqual(len(c.join([job], [p], [r])), 1)
        for change in [dict(root_info=dict(prefix='bb')), dict(joint=dict(out, changes=1))]:
            with self.assertRaises(ValueError):
                c.join([job], [p], [{**r, **change}])


if __name__ == '__main__':
    unittest.main()
