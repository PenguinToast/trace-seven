"""E734. Counts describe voluntary typed plays on the sampled trajectories."""
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from play_counts import measure, play_prior


def menu(*options, choice=0, seat=1, active=1, phase=2, run=0, board=2):
    row = np.zeros(52+33*board+36*len(options), dtype='<i2')
    row[:3] = board, len(options), choice
    row[4], row[5], row[7], row[28] = seat, active, phase, run
    row[52+32*board:-board].reshape(-1, 36)[:, :2] = options
    return row


def seq(*rows):
    return SimpleNamespace(rows=list(rows))


class PlayCountsTest(unittest.TestCase):
    def setUp(self):
        # Exactly one low-use design. IDs 2/3 miss the selection/offer gates.
        counts = (('a', 'b', 'c', 'd'), np.array([False, True, True, True, False]),
                  np.array([0, 100, 100, 99, 0]), np.array([0, 9, 10, 2, 0]))
        fake = patch.object(play_prior, '_training', return_value=counts)
        fake.start()
        self.addCleanup(fake.stop)

    def test_same_title_counts_once_per_game_and_selections_use_sampled_index(self):
        a = menu((1, 4), (1, 4), (2, 4), choice=1)
        # Repeated title 1 play, then an ability on print 3 over a play.
        b = menu((1, 4), (3, 4), board=9)
        c = menu((3, 8), (3, 4), board=1)
        d = menu((1, 4), (2, 4), choice=1)
        histories = [seq(a, b, c), seq(menu((4, 4), (0, 2), seat=0)), seq(d)]
        expected = dict(games=2, voluntary=4, main=4, play_menus=4, offered=5, selected=2,
                        low_offered=2, low_selected=1)
        self.assertEqual(json.loads(json.dumps(measure(histories))), expected)
        for row in [a, b, c, d]:
            row[3] = -1
            row[-int(row[0]):] = 4
            row.flags.writeable = False
        self.assertEqual(measure(histories), expected)

    def test_no_exposure_from_forced_or_off_phase_plays(self):
        options = [(1, 4), (0, 2)]
        runner = seq(menu((1, 4)), menu(*options, active=0), menu(*options, phase=3),
                     menu(*options, run=10), menu((3, 8), (0, 2)))
        self.assertEqual(measure([runner, seq(menu((1, 4)))]),
                         dict(games=2, voluntary=4, main=1, play_menus=0, offered=0, selected=0,
                              low_offered=0, low_selected=0))
        self.assertEqual(measure([seq(menu((1, 4)))])['main'], 0)

    def test_reject_malformed_menu_and_wrong_seat(self):
        options = [(1, 4), (0, 2)]
        for bad in [seq(menu(*options)[:-1]), seq(menu(*options, choice=-1)),
                    seq(menu(*options, choice=2)), seq(menu(*options), menu(*options, seat=0)),
                    seq(menu((0, 4), (0, 1))), seq(menu((4, 4), (0, 1))),
                    seq(menu((5, 4), (0, 1))), seq(menu((2, 4), (0, 0)))]:
            with self.assertRaises(ValueError):
                measure([bad])


if __name__ == '__main__':
    unittest.main()
