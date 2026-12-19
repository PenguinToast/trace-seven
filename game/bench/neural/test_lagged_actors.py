"""CPU checks of frozen-seat dispatch, retained evidence and recovery."""
from copy import deepcopy
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_forward
from lagged_actors import LaggedForward, use_opponent
from model import Policy
from native_audit import replace_games
from native_forward import Forward
from test_native_forward import SPEC, manual, request


class LaggedActorsTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def setUp(self):
        torch.manual_seed(5701)
        spec = dict(SPEC, profile='manual-compact-9-pass')
        self.net = Policy(spec, width=16, depth=1).eval()
        self.old = Policy(spec, width=16, depth=1).eval().requires_grad_(False)
        self.roles = (None, 'runner', 'corp')

    def actor(self, roles=None, rival=None):
        return LaggedForward(self.net, None, 3, rival=rival or self.old, rival_graph=None,
                             roles=self.roles if roles is None else roles)

    def test_split_order_menu_padding_and_private_history(self):
        actor = self.actor()
        refs = [Forward(m, None, 3, optimized=True) for m in (self.net, self.old)]
        mixed = 0
        for batch in (
                [request(1, 'runner', 5, 1), request(2, 'runner', 2, 7), request(0, 'corp', 3, 3)],
                [request(2, 'corp', 3, 65), request(0, 'runner', 9, 2), request(1, 'runner', 2, 4)],
                [request(1, 'corp', 2, 3), request(0, 'corp', 2, 2)],
                [request(2, 'corp', 2, 4), request(1, 'runner', 5, 5)],
                [request(2, 'runner', 6, 2), request(1, 'runner', 3, 4), request(0, 'runner', 4, 2)]):
            ordered = [None] * len(batch)
            for old, ref in enumerate(refs):
                ids = [i for i, r in enumerate(batch) if (r['side'] == self.roles[r['i']]) == old]
                if ids:
                    logits, value, history, _ = ref.step([batch[i] for i in ids], bf16=False)
                    for k, i in enumerate(ids):
                        ordered[i] = logits[k], value[k], history[k]
                    mixed += int(old and len(ids) != len(batch)) * len(batch)
            logits, values, hidden, _ = actor.step(batch, bf16=False)
            self.assertEqual(logits.size(1), max(len(x[0]) for x in ordered))
            for i, (menu, value, before) in enumerate(ordered):
                self.assertTrue(torch.equal(logits[i, :len(menu)], menu))
                self.assertTrue(torch.isneginf(logits[i, len(menu):]).all())
                self.assertTrue(torch.equal(values[i], value))
                self.assertTrue(torch.equal(hidden[i], before))
            self.assertEqual(actor.upload_bytes, sum(ref.upload_bytes for ref in refs) + 8*mixed)

    def test_packed_play_preserves_both_trajectories_and_remaps_recovery(self):
        primary = [
            ([(0, 'corp', 3, 1), (1, 'runner', 8, 4)], []),
            ([(1, 'corp', 3, 7), (0, 'runner', 4, 2)], []),
            ([(0, 'corp', 7, 4), (1, 'runner', 6, 5)], []),
            ([(2, 'corp', 2, 3), (0, 'runner', 6, 7)], [(1, 2, 3)]),
            ([(2, 'runner', 4, 1)], [(0, 0, 4)]),
            ([(2, 'corp', 3, 2)], []),
            ([], [(2, 1, 3)]),
        ]
        retry = [([(0, 'runner', 8, 4)], []), ([(0, 'corp', 3, 7)], []),
                 ([(0, 'runner', 6, 5)], []), ([(0, 'corp', 4, 2)], []), ([], [(0, 1, 4)])]
        for pinned in (False, True):
            opts = dict(record_menu=True, pinned_readback=pinned, defer_hashes=True)
            with use_opponent(self.old, None, self.roles):
                results, pair, sim = manual(self.net, True, primary, **opts)
            # Original job 1 is local job 0 on the independent TS retry.
            with use_opponent(self.old, None, (self.roles[1],)):
                recovered = manual(self.net, True, retry, retry=True, **opts)
            self.assertEqual(sim.trace[1], recovered[2].trace[0][:3])
            complete = replace_games(results, pair, sim, *recovered)
            self.assertIs(native_forward.Forward, Forward)
            self.assertEqual(len(complete), 6)
            for model in (self.net, self.old):
                r, kept, ref = manual(model, True, primary, **opts)
                expected = replace_games(r, kept, ref, *manual(model, True, retry, retry=True, **opts))
                for i, (actual, original) in enumerate(zip(complete, expected, strict=True)):
                    seat = ('corp', 'runner')[i % 2]
                    if (self.roles[i // 2] == seat) != (model is self.old):
                        continue
                    for (row, logp, value, state, menu), want in zip(actual, original, strict=True):
                        np.testing.assert_array_equal(row, want[0])
                        self.assertEqual(logp, menu[row[2]])
                        for field, reference in zip((logp, value, state, menu), want[1:], strict=True):
                            # Reference uses different batch sizes and padding.
                            np.testing.assert_allclose(field, reference, atol=2e-6, rtol=2e-6)

    def test_control_dispatches_a_frozen_clone_and_restores_import(self):
        clone = deepcopy(self.net).requires_grad_(False)
        sizes = []
        clone.register_forward_pre_hook(lambda _, args: sizes.append(len(args[0])))
        with use_opponent(clone, None, self.roles):
            actor = native_forward.Forward(self.net, None, 3, optimized=True)
            actor.step([request(1, 'runner', 2, 3), request(2, 'runner', 3, 1)], bf16=False)
            with self.assertRaises(RuntimeError):
                native_forward.Forward(self.net, None, 3, optimized=True)
        self.assertEqual(sizes, [1])
        with self.assertRaises(RuntimeError):
            with use_opponent(clone, None, (None,)):
                pass
        with self.assertRaisesRegex(ValueError, 'interrupted'):
            with use_opponent(clone, None, (None,)):
                raise ValueError('interrupted')
        self.assertIs(native_forward.Forward, Forward)

    def test_subset_reordering_replays_physical_seats_with_new_local_ids(self):
        # The global job and any resulting row fields stay fixed. Only the
        # recurrent slot number and the position in the frame change.
        full = self.actor()
        jobs = (2, 1)
        retry = LaggedForward(self.net, None, len(jobs), rival=self.old, rival_graph=None,
                              roles=tuple(self.roles[j] for j in jobs))
        for left, right in (('corp', 'corp'), ('runner', 'runner'), ('corp', 'corp')):
            frame = [request(1, left, 3, 2), request(2, right, 4, 5)]
            subset = [dict(x, i=jobs.index(x['i'])) for x in reversed(frame)]
            a, b = full.step(frame, bf16=False), retry.step(subset, bf16=False)
            for before, after in zip(a[:3], b[:3], strict=True):
                self.assertTrue(torch.equal(before.flip(0), after))
        self.assertTrue(a[2].abs().sum() > 0)

    def test_reject_ambiguous_roles_unsafe_rival_and_duplicate_seats(self):
        for roles in ([], (), ('corp',), list(self.roles), (0, None, None), ('net', None, None)):
            with self.assertRaises(ValueError):
                self.actor(roles)
        wrong = deepcopy(self.old)
        wrong.spec['profile'] = 'manual-compact-8-pass'
        other = deepcopy(self.old)
        other.state_width += 1
        aliased = deepcopy(self.old)
        aliased.queries = torch.nn.Parameter(self.net.queries.detach(), requires_grad=False)
        for rival in (self.net, wrong, other, aliased, deepcopy(self.old).train(),
                      deepcopy(self.old).requires_grad_(True)):
            with self.assertRaises(ValueError):
                self.actor(rival=rival)
        graph = SimpleNamespace(net=self.net, bf16=True, compact=False, lean=False)
        for invalid in (None, graph, SimpleNamespace(net=self.old, bf16=False, compact=False, lean=False)):
            with self.assertRaises(ValueError):
                LaggedForward(self.net, graph, 3, rival=self.old, rival_graph=invalid, roles=self.roles)
        actor = self.actor()
        a, b = request(0, 'corp', 3, 2), request(2, 'corp', 3, 1)
        for bad in ([], [a, b, b], [dict(a, i=-1)], [dict(a, i=3)], [dict(a, i=True)],
                    [dict(a, side='guest')], [dict(a, pilot='past')]):
            with self.assertRaises(ValueError):
                actor.step(bad, bf16=False)
        self.assertEqual(actor.upload_bytes, 0)


if __name__ == '__main__':
    unittest.main()
