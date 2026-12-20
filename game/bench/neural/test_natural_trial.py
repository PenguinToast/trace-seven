"""Curriculum verification uses the final TS transcript and genuine live outcomes."""
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

from arena import Trajectory
import natural_trial as trial
import natural_results as checks
from test_natural_prefix import row


class NaturalTrial(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.object(trial, 'SPLIT', 2))
        self.branch = trial.Continuations({1: 2}, [[1], [0, 1, 0]])
        self.trace = [[], []]

    def send(self, deal, traces, marker, seat=0, pick=1):
        item = dict(i=deal, side=trial.native.SEATS[seat], row=row(seat, marker))
        actual = self.branch.dispatch([item], [pick], traces)
        traces[deal].extend(actual)

    def ordinary(self):
        self.send(0, self.trace, 1)
        self.send(1, self.trace, 2)
        self.send(1, self.trace, 3, 1, 0)
        self.send(1, self.trace, 4)
        self.assertEqual(self.trace, [[1], [0, 1, 1]])
        self.branch.verify(self.trace)

    def test_repair_disposes_failed_prefix_and_remaps_both_seats(self):
        self.ordinary()
        original = self.branch.signature()
        curriculum = trial.Curriculum.__new__(trial.Curriculum)
        curriculum.branch, curriculum.seed = self.branch, 101201
        sim = SimpleNamespace(shadow=False, reference=True, retry=[1])
        before = torch.get_rng_state()
        def retry(*args, **kw):
            self.assertEqual(torch.initial_seed(), 101201)
            trace = [[]]
            self.send(0, trace, 2)
            self.send(0, trace, 3, 1, 0)
            self.send(0, trace, 4, pick=0)
            self.trace[1] = trace[0]
            return [], [Trajectory(0), Trajectory(0)]
        with patch.object(trial.native, 'play', retry):
            _, seats = curriculum.play({}, [], {}, simulator=sim)
        self.assertTrue(torch.equal(before, torch.get_rng_state()))
        self.assertEqual([t.job for t in seats], [1, 1])
        self.assertEqual(self.trace, [[1], [0, 1, 0]])
        self.assertEqual(self.branch.moves, {(0, 'corp'): [1], (1, 'corp'): [0]})
        self.branch.verify(self.trace)
        self.assertEqual(self.branch.signature(), original)
        with self.assertRaisesRegex(ValueError, 'Unexpected reference'):
            self.branch.retry([1])

    def test_changed_observation_blocks_credit_even_after_valid_moves(self):
        self.ordinary()
        expected = self.branch.signature()
        self.branch.streams[1, 'runner'][0] = row(1, 16)
        curriculum = trial.Curriculum.__new__(trial.Curriculum)
        curriculum.branch, curriculum.update = self.branch, 0
        curriculum.items = [dict(evidence=dict(prefix_sha256=expected))]
        check = dict(streamed=True, checked=[{}, {}], replayed=[])
        with patch.object(trial, 'GAMES', 2), self.assertRaisesRegex(ValueError, 'private history'):
            curriculum.accepted(0, [], SimpleNamespace(trace=self.trace), check)

    def test_historical_rows_must_be_excluded_from_both_passes(self):
        self.ordinary()
        fields = dict(subgames=1, roots='test', excluded=2, observations=2, choices=2,
                      by_seat={'corp': 1, 'runner': 1}, continued_choices=1)
        measure = dict(natural=fields, decisions=2)
        item = dict(cuts=[[1, 2]], evidence=dict(prefix_sha256='test', burn_in=dict(corp=1, runner=1)))
        passes = [dict(steps=2, choices=2, batches=1) for _ in range(2)]
        with patch.object(checks, 'GAMES', 2):
            self.assertEqual(checks.verify_credit(item, measure, passes, self.trace, self.branch.choices), 2)
            for run in passes:
                run['steps'] = 4
                with self.assertRaisesRegex(ValueError, 'Historical credit'):
                    checks.verify_credit(item, measure, passes, self.trace, self.branch.choices)
                run['steps'] = 2
            self.trace[1][0] = 1
            with self.assertRaisesRegex(ValueError, 'Changed historical'):
                checks.verify_credit(item, measure, passes, self.trace, self.branch.choices)

    def test_no_speculative_or_unbound_curriculum(self):
        with self.assertRaisesRegex(ValueError, 'matching natural'):
            trial.native.run(SimpleNamespace(natural_starts='abc'))
        args = SimpleNamespace(natural_starts='abc', overlap_credit=True)
        with self.assertRaisesRegex(ValueError, 'speculative'):
            trial.native.run(args, curriculum=object())
