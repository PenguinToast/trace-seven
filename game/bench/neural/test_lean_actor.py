"""CPU checks of E470 graph ownership across PPO updates, repairs and fallback."""
from copy import deepcopy
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from inference import RolloutGraphs
from model import Policy
from test_actor_speed import frame, linked
from test_belief_loss import SPEC
import lean_actor
import ordered_actor


class Emulated(RolloutGraphs):
    """Run the real population, selection and catalogue code without a CUDA device."""

    def __init__(self, net):
        with patch.object(Policy, 'device', torch.device('cuda')):
            super().__init__(net, True, compact=True)

    def _capture(self, static):
        output = []

        def replay():
            output[:] = self._forward(static, capture=True)

        return static, SimpleNamespace(replay=replay), output


def session(net, cls=lean_actor.Session):
    return cls(Emulated(net), Emulated(net))


def inputs(n=1):
    return [dict(index=i) for i in range(n)]


class LeanTest(unittest.TestCase):
    def setUp(self):
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled(),
                        warn_only=torch.is_deterministic_algorithms_warn_only_enabled())
        torch.use_deterministic_algorithms(True)
        with torch.random.fork_rng(devices=[]):
            torch.manual_seed(470)
            self.net = Policy(dict(SPEC, profile='manual-compact-9-pass'), width=192, depth=3)

    def test_primary_repair_and_next_update_refresh_both_tables_and_preserve_every_step(self):
        lean = session(self.net)
        base = session(deepcopy(self.net), ordered_actor.Session)

        def play(jobs, batches):
            # arena.play creates its actor before setting the policy to eval.
            a, b = lean.actor(jobs), base.actor(jobs)
            self.assertFalse(a._history.any())
            for net in (lean.net, base.net):
                net.eval()
            with (patch.object(lean.net.belief, 'forward', side_effect=AssertionError('unused head')),
                  patch.object(lean.net.text, 'forward', wraps=lean.net.text.forward) as project):
                for batch in batches:
                    x, y = a.step(batch, bf16=True), b.step(batch, bf16=True)
                    for actual, expected in zip((*x[:3], a._history), (*y[:3], b._history), strict=True):
                        torch.testing.assert_close(actual, expected, atol=0, rtol=0)
                    self.assertIsNone(lean.net._catalog)
            for net in (lean.net, base.net):
                net.train()
            return project.call_count

        previous = addresses = None
        for update in range(3):
            if update:
                # Mutate without a version bump, then with ordinary versioned writes.
                for net in (lean.net, base.net):
                    if update == 1:
                        net.design.weight.data[2, 0] += 1.
                    else:
                        with torch.no_grad():
                            net.text.weight.mul_(.5)
            fast = [linked(0, False, 31), frame(1, True, 6, 1)]
            wide = [linked(0, True, 32)]
            dynamic = [frame(1, False, 7, 65)]
            self.assertEqual(play(inputs(2), [fast, wide, fast, dynamic, wide]), 3)
            self.assertEqual(play([dict(index=1)], [[linked(0, True, 1)]]), 1)
            proof = lean.finish([[0]*4, [0]], [1])
            stock = base.finish([[0]*4, [0]], [1])
            self.assertEqual(proof.pop('guard_s') > 0, stock.pop('guard_s') > 0)
            self.assertEqual(proof, stock)
            self.assertEqual(lean.coverage, dict(leases=[[2, 2, 1], [1, 0, 0]], refreshes=[2, 1]))
            self.assertEqual(proof['before'], [3*update, 2*update, update])
            self.assertTrue(torch.equal(lean.fast._cards, lean.stock._cards))
            pointers = [g._cards.data_ptr() for g in (lean.fast, lean.stock)]
            self.assertNotEqual(*pointers)
            if previous is not None:
                self.assertFalse(torch.equal(previous, lean.fast._cards))
                self.assertEqual(addresses, pointers)
            addresses, previous = pointers, lean.fast._cards.clone()

    def test_no_table_for_a_dynamic_only_lease_and_no_stale_rebind(self):
        lean = session(self.net.eval())
        actor = lean.actor(inputs())
        actor.step([frame(0, True, 9, 65)], bf16=True)
        lean.finish([[0]], [])
        self.assertEqual(lean.coverage, dict(leases=[[0, 0, 1]], refreshes=[0, 0]))
        self.assertIsNone(lean.fast._cards)
        self.assertIsNone(lean.stock._cards)
        actor = lean.actor(inputs())
        actor.step([linked(0, False, 31)], bf16=True)
        lean.finish([[0]], [])
        lean.fast._cards = lean.fast._cards.clone()
        with self.assertRaisesRegex(ValueError, 'catalogue storage'):
            lean.actor(inputs())

    def test_reject_in_play_weight_change_or_new_parameter_storage(self):
        lean = session(self.net.eval())
        actor = lean.actor(inputs())
        actor.step([linked(0, True, 32)], bf16=True)
        with torch.no_grad():
            self.net.design.weight.add_(1.)
        with self.assertRaisesRegex(ValueError, 'weights changed'):
            lean.finish([[0]], [])
        lean = session(self.net)
        self.net.text.weight.data = self.net.text.weight.data.clone()
        with self.assertRaisesRegex(ValueError, 'model storage'):
            lean.actor(inputs())

    def test_reject_cross_model_graphs_and_incomplete_or_forged_coverage(self):
        with self.assertRaisesRegex(ValueError, 'fresh'):
            lean_actor.Session(Emulated(self.net), Emulated(deepcopy(self.net)))
        proof = dict(frames=[2, 3, 4])
        for bad in (None, dict(leases=[[2, 3, 4]], refreshes=[0, 1]),
                    dict(leases=[[2, 3, 3]], refreshes=[1, 1]),
                    dict(leases=[[1, 2, 4], [1, 1, 0]], refreshes=[1, 2]),
                    dict(leases=[[2, 3, 4]], refreshes=[True, 1])):
            with self.assertRaises(ValueError):
                lean_actor.verify(proof, bad)

    def test_install_requires_combined_audited_scratch_and_keeps_both_paths(self):
        args = dict(lean_actor=True, ordered_actor=True, queued_ppo=True, epochs=2, device='cuda',
                    compact_graphs=True, bf16=True, packed_rollout=True, forced_passes=True, current_links=True,
                    audit_workers=12, stream_audit=True, repair_mismatches=True, reference=False)
        for change in (dict(ordered_actor=False), dict(queued_ppo=False), dict(stream_audit=False),
                       dict(device='cpu'), dict(joint_recovery=True), dict(pipeline=True)):
            with self.assertRaises(ValueError):
                lean_actor.attach({'net': Emulated(self.net)}, SimpleNamespace(**(args | change)), True)
        graphs = {'net': Emulated(self.net)}
        with self.assertRaises(ValueError):
            lean_actor.attach(graphs, SimpleNamespace(**args), False)
        self.assertFalse(graphs['net'].lean)
        with patch('actor_speed._graphs', Emulated):
            installed = lean_actor.attach(graphs, SimpleNamespace(**args), True)
        self.assertIs(graphs['net'], installed)
        self.assertTrue(installed.fast.lean and installed.stock.lean)
        self.assertIs(installed.stock.net, installed.fast.net)


if __name__ == '__main__':
    unittest.main()
