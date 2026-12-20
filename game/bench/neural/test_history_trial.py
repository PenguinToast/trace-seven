"""The extra critic may only change voluntary targets after its first fit."""
from collections import Counter
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from history_critic import Critic
import history_trial as trial
import native
from ordered_actor import Ledger
from scatter_session import Primary
from test_history_targets import sample


def accepted():
    seqs, tapes, trace, digests = sample()

    class History(list):
        pass

    retained = []
    for seq, tape in zip(seqs, tapes, strict=True):
        rows = History((row, *step) for row, step in zip(seq.rows, seq.behavior, strict=True))
        rows.prior_counts = tape.prior_counts
        retained.append(rows)
    sim = SimpleNamespace(trace=trace, digests=digests)
    return native._prepare_credit([dict(winner='corp')], retained, 1, False, None), retained, sim


class HistoryTrial(unittest.TestCase):
    def test_schedule_never_combines_with_policy_or_credit_treatments(self):
        base = trial.runner_trial.plan()
        for mode in trial.MODES:
            config = trial.config(mode)
            self.assertEqual(trial.training.schedule(config), base)
            for extra in (dict(two_step=True), dict(play_prior='offer'), dict(dispatch=True),
                          dict(history_critic='combined')):
                with self.assertRaises(ValueError):
                    trial.training.schedule(dict(config, **extra))

    def test_native_credit_uses_only_accepted_rows_and_restores_age(self):
        for mode in trial.MODES:
            critic = Critic(mode)
            for i in range(2):
                prepared, trajectories, sim = accepted()
                base = prepared[3].hexdigest()
                returns = [s.returns.copy() for s in prepared[0]]
                with self.assertRaisesRegex(ValueError, 'aligned history'):
                    native._history_credit(prepared, trajectories, sim, critic, 8)
                self.assertEqual(critic.updates, i)
                result = native._history_credit(prepared, trajectories, sim, critic, i)
                self.assertEqual(result[5]['baseline_behavior_sha256'], base)
                self.assertEqual(result[3].hexdigest() == base, i == 0)
                self.assertEqual(result[3].hexdigest(), native._hash_behavior(result[0], {}).hexdigest())
                self.assertEqual(result[5]['history_critic']['critic']['mode'], mode)
                json.dumps(result[5], allow_nan=False)
                for seq, old in zip(result[0], returns, strict=True):
                    np.testing.assert_array_equal(seq.returns, old)
                copy = Critic(mode)
                copy.load_state_dict(critic.state_dict())
                critic = copy

    def test_no_fit_if_the_audit_and_row_order_disagree(self):
        prepared, trajectories, sim = accepted()
        sim.digests[0] = '0'*64
        critic = Critic('joint')
        with self.assertRaisesRegex(ValueError, 'accepted observations'):
            native._history_credit(prepared, trajectories, sim, critic, 0)
        self.assertEqual(critic.updates, 0)

    def test_opening_checked_once_before_third_primary_and_never_on_recovery(self):
        driver = object.__new__(trial.training.Dispatch)
        driver.slot = 0
        driver.args = SimpleNamespace(output=Path('trial/graph/a-graph'))
        driver.config = trial.config('own')
        driver.session = object()
        with patch.object(trial.training.Actor, '__call__') as play, patch.object(trial, 'compare_opening') as check:
            for count in range(4):
                driver.proofs = [None]*count
                driver(simulator=SimpleNamespace(shadow=True))
                self.assertEqual(play.call_args.kwargs.get('frame_storage', False), count < 3)
                driver(simulator=SimpleNamespace(shadow=False))
                self.assertNotIn('frame_storage', play.call_args.kwargs)
                self.assertEqual(check.call_count, int(count >= 2))
            check.assert_called_once_with(driver.args.output, trial.CONTROL/'graph/a-graph')

    def test_primary_keeps_graph_addresses_but_resets_every_seat(self):
        table = torch.ones(4, 192)
        primary = SimpleNamespace(games=2, _history=table, stats=Counter(rows=2), upload_bytes=100)
        ledger = Ledger()
        jobs = [dict(index=0), dict(index=1)]
        Primary.begin(primary, ledger, jobs)
        self.assertIs(primary._history, table)
        self.assertEqual(torch.count_nonzero(table), 0)
        self.assertFalse(primary.stats)
        table.fill_(1.)
        with self.assertRaises(ValueError):
            Primary.begin(primary, ledger, jobs)
        self.assertTrue(table.all())
