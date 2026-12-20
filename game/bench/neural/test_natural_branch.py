"""Only a verified continuation can contribute live policy or value targets."""
import unittest

import numpy as np

from arena import Trajectory
from natural_branch import Branch, admit
from test_natural_prefix import row


class ContinuationTest(unittest.TestCase):
    def setUp(self):
        self.corp = row(0, 11)
        self.runner = row(1, 12)
        self.root = row(1, 13)
        self.branch = Branch({(0, 'corp'): (self.corp,), (0, 'runner'): (self.runner,)}, [[0, 1, 0]])
        self.traces = [[]]
        self.checked = [dict(deal=0, winner='runner')]

    def send(self, side, obs, sampled):
        moves = self.branch.dispatch([dict(i=0, side=side, row=obs)], [sampled], self.traces)
        self.traces[0].extend(moves)

    def replay(self):
        self.send('corp', self.corp, 1)
        self.send('runner', self.runner, 0)
        self.send('runner', self.root, 1)
        self.branch.verify(self.traces)
        self.assertEqual(self.traces, [[0, 1, 1]])

    @staticmethod
    def seats():
        corp, runner = Trajectory(0), Trajectory(0)
        for traj, side, move, outcome, value in [(corp, 0, 1, -1, .9), (runner, 1, 0, 0, .7),
                                                 (runner, 1, 1, 1, .4)]:
            traj.append((np.array([1, 2, move, outcome, side], dtype='<i2'), -.2, value,
                         np.full(192, value, dtype=np.float32)))
        return [corp, runner]

    def test_only_live_rows_with_their_own_hidden_state_are_credited(self):
        self.replay()
        trajectories = self.seats()
        seqs, info = admit(self.branch, self.checked, trajectories)
        self.assertEqual((info['only_one_active_seat'], info['choices'], info['continued_choices']), (1, 1, 1))
        self.assertEqual(len(seqs), 1)
        self.assertEqual(len(seqs[0].rows), 1)
        self.assertIs(seqs[0].behavior[0][2], trajectories[1][-1][3])
        self.assertEqual(seqs[0].returns[0], 1)
        self.assertAlmostEqual(seqs[0].advantages[0], .6)

    def test_wrong_history_incomplete_replay_and_forced_root_rejected(self):
        with self.assertRaisesRegex(ValueError, 'observation'):
            self.send('corp', self.runner, 1)
        with self.assertRaisesRegex(ValueError, 'Missing burn-in'):
            self.branch.verify(self.traces)
        self.send('corp', self.corp, 1)
        self.send('runner', self.runner, 0)
        with self.assertRaisesRegex(ValueError, 'singleton'):
            self.send('runner', row(1, 13, 1), 0)
        with self.assertRaisesRegex(ValueError, 'Incomplete roots'):
            self.branch.signature()

    def test_live_action_outcome_and_seat_coverage_checked(self):
        self.replay()
        for column in (2, 3):
            seats = self.seats()
            seats[1][-1][0][column] = 0
            with self.assertRaisesRegex(ValueError, 'live moves or outcome'):
                admit(self.branch, self.checked, seats)
        with self.assertRaisesRegex(ValueError, 'Dropped'):
            admit(self.branch, self.checked, self.seats()[1:])

    def test_unassigned_game_keeps_every_move(self):
        self.branch = Branch({}, [[0, 1, 0]])
        self.send('corp', self.corp, 1)
        self.send('runner', self.runner, 0)
        self.send('runner', self.root, 1)
        self.branch.verify(self.traces)
        seqs, info = admit(self.branch, self.checked, self.seats())
        self.assertEqual((len(seqs), info['choices'], info['continued_choices']), (2, 3, 0))
