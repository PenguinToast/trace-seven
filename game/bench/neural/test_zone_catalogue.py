"""Exactness gates for a disposable joint catalogue read."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import torch
from torch.nn import functional as F

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import Policy
from resident import Resident
from test_belief_loss import SPEC
from test_belief_padding import fixture
from zone_catalogue import Joint, routed, step


class ZoneCatalogueTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_collisions_retain_original_reductions_and_padding_semantics(self):
        with torch.random.fork_rng(devices=[]):
            torch.manual_seed(51)
            cards = torch.randn(19, 32, requires_grad=True)
            zones = torch.randn(5, 32, requires_grad=True)
            index = torch.randint(0, 19, (8, 43))
            zone = torch.randint(0, 5, (8, 43, 3), dtype=torch.int32)[:, :, 1]
            upstream = torch.randn(8, 43, 32)
        index[:, 0], zone[:, 0] = 0, 2
        reference = cards[index] + F.embedding(zone, zones, padding_idx=0)
        trial = Joint.apply(cards, index, zones, zone)
        torch.testing.assert_close(trial, reference, atol=0, rtol=0)
        gradients = torch.autograd.grad(trial, (cards, zones), upstream)
        self.assertTrue(gradients[0][0].any())
        self.assertFalse(gradients[1][0].any())
        torch.testing.assert_close(gradients, torch.autograd.grad(reference, (cards, zones), upstream),
                                   atol=0, rtol=0)
        for invalid in (-1, len(zones)):
            zone[0, 0] = invalid
            with self.assertRaises(IndexError):
                Joint.apply(cards, index, zones, zone)

    def test_two_updates_and_dense_probe_on_deepcopy(self):
        rows, blocks = fixture()
        cache = Resident(rows.sequences, SPEC, 3, 'cpu', beliefs=False)
        with torch.random.fork_rng(devices=[]):
            torch.manual_seed(17)
            net = Policy(SPEC, width=16, depth=3, mechanics=True)
        net.configure_indexing('padding')
        opt = torch.optim.AdamW(net.parameters(), lr=3e-6, fused=True)
        base, first = deepcopy((net, opt))
        with routed(net) as counts:
            other, second = deepcopy((net, opt))
            for group in (blocks, blocks[::-1]):
                baseline = step(base, first, cache, group)
                candidate = step(other, second, cache, group)
                torch.testing.assert_close(baseline, candidate, atol=0, rtol=0)
                self.assertTrue(candidate[2]['design.weight'][0].any())
                self.assertFalse(candidate[2]['zone.weight'][0].any())
            with torch.no_grad():
                inputs, hidden, *_ = cache.gather(blocks, 3, False)
                torch.testing.assert_close(base(*inputs, hidden), other(*inputs, hidden), atol=0, rtol=0)
        self.assertEqual((counts['calls'], counts['rows']), (2, 144))
        self.assertNotIn('forward', vars(net.zone))
        self.assertTrue(all(p.grad is None for p in net.parameters()))
