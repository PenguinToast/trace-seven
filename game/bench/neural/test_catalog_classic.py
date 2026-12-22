"""The matched control must use only its own receipts and the original 613 cards."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import catalog_classic as study


class OrdinaryControl(unittest.TestCase):
    def test_match_seeds_and_budget_but_isolate_provenance(self):
        for r in range(8):
            inputs = (r, [], None, study.wide.START, 'excluded', {})
            a, b = study.wide.record(*inputs), study.record(*inputs)
            for field in ('seed', 'label', 'temperature', 'mix', 'visit', 'parent',
                          'entropy', 'passes', 'revision', 'rules', 'vocabulary'):
                self.assertEqual(a[field], b[field])
            self.assertNotEqual(a['course'], b['course'])
            self.assertNotEqual(study.folder(r), study.wide.folder(r))
            self.assertEqual(study.folder(r).parent, Path('.neural'))

    def update(self, print_id=18, change=False):
        net = torch.nn.Module()
        net.design = torch.nn.Embedding(2654, 4)
        net.text = torch.nn.Linear(4, 4, bias=False)
        with torch.no_grad():
            net.design.weight[614:].zero_()
            net.text.weight[:, 2:].zero_()
        state = dict(step=10)
        opt = SimpleNamespace(state={net.design.weight: state})
        row = np.zeros(52+33+36, np.int16)
        row[:2] = (1, 1)
        row[52], row[84] = 1, print_id
        packets = [SimpleNamespace(rows=[row])]
        credit = (packets, None, Mock(), Mock(), 1, 0)
        updates = []

        def step(actor, optimizer, sequences, args, rng, rl):
            updates.append(optimizer is not None)
            if optimizer:
                state['step'] += 1
                if change:
                    with torch.no_grad():
                        actor.design.weight[614, 0] = 1.
            return dict(choices=1, steps=1, behavior_kl=0., clip_fraction=0.)

        with patch('native._prepare_credit', return_value=credit), patch('learning.epoch', step):
            report = study.train_sample(dict(cards=[None]*2653),
                SimpleNamespace(text=SimpleNamespace(in_features=2)), net, opt, [None]*102, [None]*204,
                formats=('historical','reboot'), seed=1, entropy=.003, visits=Mock())
        self.assertEqual(updates, [False, True, True])
        self.assertEqual(report['adam'], [10, 12])

    def test_reject_new_print_input_or_gradient(self):
        self.update()
        with self.assertRaisesRegex(ValueError, 'New print'):
            self.update(614)
        with self.assertRaisesRegex(ValueError, 'new print update'):
            self.update(change=True)
