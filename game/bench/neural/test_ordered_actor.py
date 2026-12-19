"""E442 in a training process. No change to sampling, state lifetime or repair accounting."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_compact import _CPU
from model import Policy
from native_forward import Forward
import ordered_actor as actor
from test_actor_speed import frame, linked
from test_belief_loss import SPEC


class Graphs(_CPU):
    bf16 = False
    replays = 0
    oom = ()

    def __call__(self, *inputs, **kwargs):
        before = self.fallback
        result = super().__call__(*inputs, **kwargs)
        self.replays += int(before == self.fallback)
        return result


class ActorTests(unittest.TestCase):
    def test_mixed_routes_retry_and_next_round_keep_only_graphs(self):
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled(),
                        warn_only=torch.is_deterministic_algorithms_warn_only_enabled())
        torch.use_deterministic_algorithms(True)
        with torch.random.fork_rng(devices=[]):
            torch.manual_seed(442)
            net = Policy(dict(SPEC, profile='manual-compact-9-pass'), width=192, depth=1).eval()
        session = actor.Session(Graphs(net), Graphs(net))
        for i in range(2):
            a = session.actor([dict(index=0), dict(index=1)])
            b = Forward(net, Graphs(net), 2, optimized=True)
            for batch in ([linked(0, False, 31), frame(1, True, 7, 1)],
                          [linked(0, True, 32)], [frame(0, False, 7, 65)]):
                x = a.step(batch, bf16=False)
                y = b.step(batch, bf16=False)
                for actual, expected in zip(x[:3], y[:3], strict=True):
                    self.assertTrue(torch.equal(actual, expected))
                self.assertTrue(torch.equal(a._history, b._history))
                self.assertNotIn('_members', vars(net))
            retry = session.actor([dict(index=1)])
            self.assertIs(a.fast, retry.fast)
            self.assertFalse(retry._history.any())
            retry.step([linked(0, True, 1)], bf16=False)
            proof = session.finish([[2, 1, 0], [0]], [1])
            self.assertEqual(proof['before'], [2*i, i, i])
            self.assertEqual(proof['frames'], [2, 1, 1])
            self.assertEqual(proof['discarded'], [1, 0])
            self.assertEqual(proof['ordered'], [2, 2])
            self.assertEqual(proof['wide'], [1, 1])
            self.assertEqual(proof['dynamic'], [1, 1])

    def test_missing_rows_or_duplicate_repairs_fail(self):
        ledger = actor.Ledger()
        ledger.begin([dict(index=0)])
        with self.assertRaises(ValueError):
            ledger.finish([[0]], [])
        ledger.begin([dict(index=0)])
        with self.assertRaises(ValueError):
            ledger.begin([dict(index=0)])
        with self.assertRaises(ValueError):
            actor.inject('native.py', b'not pinned')

    def test_receipt_checks_accepted_counts_and_graph_deltas(self):
        proof = dict(ordered=[48, 40], wide=[1, 0], dynamic=[2, 1], discarded=[4, 2],
                     guard_s=.0001, before=[4, 3, 2], frames=[3, 1, 1])
        log = [dict(streamed=True, replayed=[0], verified=2), dict(oom=0, replays=11, dynamic=3),
               dict(teacher_free=True, games=2, decisions=41), {}, {}, dict(ordered_actor=proof)]
        with patch('ordered_learner.verify', return_value=dict(observations=51)):
            self.assertEqual(actor.verify(log, True), proof)
            for change in (dict(ordered=[47, 40]), dict(ordered=[48, 39]), dict(before=[4, 3, 1]),
                           dict(frames=[3, 0, 1]), dict(guard_s=float('nan'))):
                bad = deepcopy(log)
                bad[-1]['ordered_actor'].update(change)
                with self.assertRaises(ValueError):
                    actor.verify(bad, True)
            with self.assertRaises(ValueError):
                actor.verify(log, False)
            log[-1]['ordered_actor'] = None
            self.assertIsNone(actor.verify(log, False))


if __name__ == '__main__':
    unittest.main()
