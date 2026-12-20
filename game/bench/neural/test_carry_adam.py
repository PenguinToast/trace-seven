"""E680. Distinguish a new rollout fork from a full resume or a cold AdamW."""
from copy import deepcopy
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import torch

from native_resume import start_with_moments
import span_parents


class Fork(unittest.TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = Path(folder.name)/'parent.pt'
        self.net = torch.nn.Linear(2, 1)
        self.net.config = self.net.spec = {}
        self.opt = torch.optim.AdamW(self.net.parameters())
        self.update(self.net, self.opt, 1)
        self.update(self.net, self.opt, 2)
        self.saved = dict(step=2, metadata=dict(teacher_free=True), schema={}, config={},
                          model=self.net.state_dict(), optimizer=self.opt.state_dict())

    @staticmethod
    def update(net, opt, sign):
        opt.zero_grad()
        (sign * net(torch.tensor([[1., -2.]]))).sum().backward()
        opt.step()

    def restore(self, net, opt, age=2):
        torch.save(self.saved, self.path)
        fingerprint = sha256(self.path.read_bytes()).hexdigest()
        with patch.dict(span_parents.PARENTS, test=dict(checkpoint=fingerprint, update=1, adam_steps=age)):
            start_with_moments(net, opt, self.path, fingerprint)

    def test_fork_continues_parent_update_without_resetting_rng(self):
        fork = deepcopy(self.net)
        opt = torch.optim.AdamW(fork.parameters())
        rng = torch.get_rng_state()
        self.restore(fork, opt)
        self.assertTrue(torch.equal(rng, torch.get_rng_state()))
        self.update(self.net, self.opt, -1)
        self.update(fork, opt, -1)
        for a, b in zip(fork.parameters(), self.net.parameters(), strict=True):
            self.assertTrue(torch.equal(a, b))
            for k, value in self.opt.state[b].items():
                self.assertTrue(torch.equal(value, opt.state[a][k]))

    def test_reject_changed_age_order_missing_slot_or_policy(self):
        opt = torch.optim.AdamW(self.net.parameters())
        with self.assertRaises(ValueError):
            self.restore(self.net, opt, 3)
        with self.assertRaises(ValueError):
            self.restore(self.net, torch.optim.AdamW(reversed(list(self.net.parameters()))))
        fork = deepcopy(self.net)
        with torch.no_grad():
            fork.bias.add_(1)
        with self.assertRaises(ValueError):
            self.restore(fork, torch.optim.AdamW(fork.parameters()))
        del self.saved['optimizer']['state'][0]
        with self.assertRaises(ValueError):
            self.restore(self.net, opt)
        self.assertFalse(opt.state)
