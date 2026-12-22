"""E1499. Training targets must never borrow time or outcomes across games."""
import unittest

import numpy as np
import torch

from turn_time_bands import portions, targets


class TimeBands(unittest.TestCase):
    def test_skipped_turns_and_terminal_boundary(self):
        # Missing third round. The second game starts at the same public
        # turn as the first game's last move but has the opposite result.
        game = np.array([0, 0, 0, 0, 0, 1])
        turn = np.array([1, 1, 2, 4, 5, 5])
        residual = np.array([1., .75, .5, .375, .125, -1.5])
        bands, cuts = portions(game, turn, residual)
        torch.testing.assert_close(bands, torch.tensor([
            [.25, .25, .125, .25],
            [.25, 0, .125, .25],
            [.125, 0, 0, .375],
            [.25, 0, .125, 0],
            [.125, 0, 0, 0],
            [-1.5, 0, 0, 0],
        ]))
        torch.testing.assert_close(bands.cumsum(1), cuts)

    def test_same_total_every_action(self):
        changes = torch.arange(40, dtype=torch.float32).reshape(10, 4)/100
        cuts = changes.cumsum(1)
        first = targets(changes, cuts, 704)
        other = targets(changes, cuts, 704)
        self.assertFalse(torch.equal(first['timed'], first['shuffled']))
        torch.testing.assert_close(first['shuffled'], other['shuffled'])
        for key in ('timed', 'shuffled'):
            torch.testing.assert_close(first[key].sum(1), first['four'][:, 0])
        torch.testing.assert_close(first['two'], cuts[:, 2:3])
        torch.testing.assert_close(first['shuffled'].sort(1).values, changes)
