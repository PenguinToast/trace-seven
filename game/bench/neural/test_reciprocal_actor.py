"""Exercise reciprocal packed rollouts, TS recovery and snapshot reuse on CPU."""
from hashlib import sha256
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from model import Policy
from native import _prepare_credit
from native_audit import replace_games
from ordered_actor import Session
from paired_actor import _verify
from reciprocal_actor import CrossActor
from test_dispatch_record import FRAMES
from test_native_forward import SPEC, manual


ROLES = ('runner', 'corp', 'runner')
RETRY = [([(0, 'runner', 8, 4)], []), ([(0, 'corp', 3, 7)], []),
         ([(0, 'runner', 4, 2)], []), ([], [(0, 1, 3)])]


class CpuGraph:
    """Record graph ownership and refreshes without constructing CUDA state."""
    def __init__(self, net, bf16=False, *, compact=True, lean=False):
        self.net, self.bf16, self.compact, self.lean = net, bf16, compact, lean
        self.replays = self.invalidations = 0
        self.oom = set()

    def __call__(self, *args, **kw):
        self.replays += 1
        return self.net(*args, **kw)

    def invalidate_catalog(self):
        self.invalidations += 1


class ReciprocalActorTest(unittest.TestCase):
    def setUp(self):
        torch.set_num_threads(1)
        torch.manual_seed(691)
        spec = dict(SPEC, profile='manual-compact-9-pass')
        self.live = Policy(spec, width=16, depth=1)
        self.peer = Policy(spec, width=16, depth=1)
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.path = Path(temp.name)/'rival.pt'
        self.write()
        args = SimpleNamespace(device='cpu', bf16=False, shared_encoder=True, packed_rollout=True,
                               stream_audit=True, audit_workers=1, repair_mismatches=True, reference=False)
        self.actor = CrossActor(args, play)

    def write(self, **changes):
        state = dict(model=self.peer.state_dict(), metadata=dict(teacher_free=True), schema=self.peer.spec,
                     config=self.peer.config, catalog_hash=self.peer.catalog_hash)
        torch.save(dict(state, **changes), self.path)
        self.digest = sha256(self.path.read_bytes()).hexdigest()

    def rollout(self, *, session=None, roles=ROLES, retry=False):
        def cross(*args, **kw):
            graphs = None if session is None else {'net': session}
            return self.actor.play_cross(self.path, self.digest, roles, *args, graphs=graphs, **kw)
        with patch('test_native_forward.play', cross):
            return manual(self.live, True, RETRY if retry else FRAMES, retry=retry,
                          defer_hashes=True, pinned_readback=True)

    def test_repair_uses_original_roles_and_verified_action_order(self):
        results, tapes, sim = self.rollout()
        with self.assertRaisesRegex(ValueError, 'during recovery'):
            self.rollout(roles=('runner', 'runner', 'runner'), retry=True)
        merged = replace_games(results, tapes, sim, *self.rollout(retry=True))
        sequences, *_ = _prepare_credit(results, merged, 3, False, None)
        for i in range(3):
            _verify(sequences[2*i:2*i+2], merged[2*i:2*i+2], sim.trace[i], sim.digests[i])
        # Reference each seat using only its assigned network. Different
        # partition sizes can change FP32 low bits.
        for rival, network in [(False, self.live), (True, self.peer)]:
            base = manual(network, True, FRAMES)
            expected = replace_games(*base, *manual(network, True, RETRY, retry=True))
            for k, (actual, ref) in enumerate(zip(merged, expected, strict=True)):
                side = ('corp', 'runner')[k % 2]
                self.assertEqual(actual.rotation, (k//2, side, ROLES[k//2] == side))
                if actual.rotation[-1] == rival:
                    for sample, match in zip(actual, ref, strict=True):
                        np.testing.assert_array_equal(sample[0], match[0])
                        for field, target in zip(sample[1:], match[1:], strict=True):
                            np.testing.assert_allclose(field, target, atol=2e-6, rtol=2e-6)

    def test_empty_session_refreshes_peer_in_place_without_touching_ordered_ledger_or_rng(self):
        session = Session(CpuGraph(self.live), CpuGraph(self.live))
        before = [x.clone() for x in self.live.parameters()]
        rng = torch.get_rng_state()
        with patch('reciprocal_actor.RolloutGraphs', CpuGraph):
            self.rollout(session=session)
            graph = self.actor.graph
            pointers = [x.data_ptr() for x in graph.net.parameters()]
            with torch.no_grad():
                self.peer.design.weight.add_(1.)
            self.write()
            self.rollout(session=session)
            self.rollout(session=session, retry=True)
        self.assertTrue(torch.equal(rng, torch.get_rng_state()))
        self.assertIs(graph, self.actor.graph)
        self.assertEqual(graph.invalidations, 2)
        self.assertTrue(graph.replays and session.stock.replays)
        self.assertEqual(session.fast.replays, 0)
        self.assertEqual(session.previous, [0, 0, 0])
        self.assertFalse(session.ledger.games)
        self.assertEqual(pointers, [x.data_ptr() for x in graph.net.parameters()])
        self.assertFalse(graph.net.training)
        self.assertTrue(self.live.training)
        for old, live, peer, frozen in zip(before, self.live.parameters(), self.peer.parameters(),
                                          graph.net.parameters(), strict=True):
            self.assertTrue(torch.equal(old, live) and torch.equal(peer, frozen))
            self.assertFalse(frozen.requires_grad)
            self.assertNotEqual(live.data_ptr(), frozen.data_ptr())

    def test_reject_wrong_snapshot_or_graph_before_play(self):
        with self.assertRaisesRegex(ValueError, 'stock graph'):
            self.rollout(session=Session(CpuGraph(self.peer), CpuGraph(self.live)))
        self.digest = '0'*64
        with self.assertRaisesRegex(ValueError, 'Changed reciprocal peer'):
            self.rollout()
        self.write(metadata=dict(teacher_free=False))
        with self.assertRaisesRegex(ValueError, 'Scratch'):
            self.rollout()
        self.write(catalog_hash='0'*64)
        with self.assertRaisesRegex(ValueError, 'catalog'):
            self.rollout()
        bad = self.peer.state_dict()
        bad['queries'] = bad['queries'].half()
        self.write(model=bad)
        with self.assertRaisesRegex(ValueError, 'Invalid reciprocal weights'):
            self.rollout()
        self.assertIsNone(self.actor.rival)
