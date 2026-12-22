"""Expanded learner restart checks with a small CPU model and no private artifacts."""
from copy import deepcopy
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

import torch
from torch import nn

import expanded_checkpoint as checkpoint


def step(net, opt, gradient=0.01):
    for name, p in net.named_parameters():
        if not name.startswith('belief.'):
            p.grad = torch.full_like(p, gradient)
    opt.step()
    opt.zero_grad(set_to_none=True)


def fixture():
    net = nn.Module()
    net.design = nn.Embedding(4, 3)
    net.text = nn.Linear(5, 3, bias=False)
    net.belief = nn.Linear(3, 1)
    net.register_buffer('prints', torch.eye(4, 5), persistent=False)
    net.catalog_hash = sha256(net.prints.numpy().tobytes()).hexdigest()
    net.spec = dict(cardIds=['one', 'two', 'three'], extended_catalog='test')
    net.config = dict(width=3)
    opt = torch.optim.AdamW(net.parameters(), lr=3e-6, fused=False)
    step(net, opt)
    checkpoint._attach(net, opt)
    return net, opt


class Checkpoints(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        self.path = self.folder/'child.pt'
        self.net, self.opt = fixture()
        step(self.net, self.opt, -0.04)
        self.receipt = dict(seed=1243, round=0, parent=checkpoint.PARENT, previous=None,
                            schedule='a'*64, audit='b'*64, adam=[1, 2], extra={'moves': [5, 7]})

    def publish(self):
        return checkpoint.publish(self.folder, self.net, self.opt, self.receipt)

    def test_exact_continuation_and_linked_successor(self):
        pin = self.publish()
        net, opt = fixture()
        self.assertEqual(checkpoint.restore(self.folder, pin, net, opt), self.receipt)
        for model, optimizer in ((net, opt), (self.net, self.opt)):
            step(model, optimizer, 0.08)
        self.assertTrue(checkpoint._same(self.net.state_dict(), net.state_dict()))
        self.assertTrue(checkpoint._same(self.opt.state_dict(), opt.state_dict()))
        dest = self.folder/'next'
        dest.mkdir()
        record = dict(self.receipt, round=1, previous=pin, adam=[2, 3])
        with self.assertRaisesRegex(ValueError, 'chain'):
            checkpoint.publish(dest, net, opt, dict(record, previous='f'*64))
        successor = checkpoint.publish(dest, net, opt, record)
        self.assertEqual(checkpoint.restore(dest, successor, *fixture()), record)
        self.assertEqual(sha256(self.path.read_bytes()).hexdigest(), pin)

    def test_reject_bad_receipt_or_parameters_before_publication(self):
        for changes in (dict(seed=True), dict(round=1), dict(parent='c'*64), dict(previous='d'*64),
                        dict(schedule='bad'), dict(audit=None), dict(adam=[1, 4]), dict(adam=[0, 2])):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                checkpoint.publish(self.folder, self.net, self.opt, dict(self.receipt, **changes))
        with torch.no_grad():
            self.net.belief.bias.fill_(float('nan'))
        with self.assertRaisesRegex(ValueError, 'weight'):
            self.publish()
        self.assertEqual(list(self.folder.iterdir()), [])

    def test_existing_file_and_wrong_digest(self):
        pin = self.publish()
        with self.assertRaisesRegex(ValueError, 'Existing'):
            self.publish()
        self.assertEqual(sha256(self.path.read_bytes()).hexdigest(), pin)
        self.path.write_bytes(b'not a checkpoint')
        with self.assertRaisesRegex(ValueError, 'bytes'):
            checkpoint.restore(self.folder, pin, *fixture())

    def test_reject_changed_frozen_features_and_optimizer(self):
        pin = self.publish()
        for change in ('schema', 'features', 'lr'):
            net, opt = fixture()
            if change == 'schema':
                net.spec['cardIds'].reverse()
            elif change == 'features':
                net.prints[0, 0] += 1
            else:
                opt.param_groups[0]['lr'] *= 2
            with self.subTest(change=change), self.assertRaises(ValueError):
                checkpoint.restore(self.folder, pin, net, opt)

    def test_malformed_state_never_partially_restores(self):
        self.publish()
        original = torch.load(self.path, map_location='cpu', weights_only=True)
        for change in ('shape', 'step', 'moment', 'missing', 'names'):
            state = deepcopy(original)
            slots = state['optimizer']['state']
            if change == 'shape':
                state['model']['design.weight'] = torch.zeros(4, 2)
            elif change == 'step':
                slots[0]['step'] += 1
            elif change == 'moment':
                slots[0]['exp_avg'].fill_(float('inf'))
            elif change == 'missing':
                del slots[0]
            else:
                state['template'] = state['template'].replace('text.weight', 'other.weight')
            torch.save(state, self.path)
            pin = sha256(self.path.read_bytes()).hexdigest()
            net, opt = fixture()
            weights, optimizer = deepcopy((net.state_dict(), opt.state_dict()))
            with self.subTest(change=change), self.assertRaises(ValueError):
                checkpoint.restore(self.folder, pin, net, opt)
            self.assertTrue(checkpoint._same(net.state_dict(), weights))
            self.assertTrue(checkpoint._same(opt.state_dict(), optimizer))


if __name__ == '__main__':
    unittest.main()
