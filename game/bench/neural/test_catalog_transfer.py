"""Test the trainable catalogue fork and masked bidirectional exchange without the private checkpoint."""
from copy import deepcopy
import json
import unittest

import numpy as np
import torch

import catalog_transfer as ext


def frame():
    row = np.zeros(52+33*2+36*2, np.int16)
    row[:5] = 2, 2, -1, 0, 0
    row[52:57] = 1, 1, 0, 0, 2
    row[84:89] = 614, 2, 0, 0, 1
    row[116:120] = 614, 1, 2, 1
    row[152:156] = 1, 1, 1, 0
    row[-2:] = -1
    return dict(side='corp', row=row.tolist())


class Transfer(unittest.TestCase):
    def test_masked_frame(self):
        row, lists = ext.decode(frame(), 614)
        self.assertEqual(row.dtype, np.int16)
        self.assertEqual(lists, ((1, 1, 2), (614, 2, 1)))
        for i, x in [(2, 0), (3, 1), (4, 1), (-1, 0), (118, 3), (116, 615), (84, 0), (85, 3), (52, 32769)]:
            data = frame()
            data['row'][i] = x
            with self.subTest(offset=i), self.assertRaises(ValueError):
                ext.decode(data, 614)
        with self.assertRaises(ValueError):
            ext.decode(dict(frame(), target=1), 614)

    def test_unchanged_prefix(self):
        a, b, c = [dict(side='corp', id=k) for k in 'abc']
        for items in ([b, a], [a, b, b], [a, c, b], [a, dict(b, replayOnly=True)], [a, dict(b, side=None)]):
            with self.assertRaises(ValueError):
                ext.extend_ids(['a'], items)

    def test_optimizer_transfer_and_learning(self):
        with torch.random.fork_rng(devices=[]):
            torch.manual_seed(1170)
            cards = sorted(json.loads(ext.model.CATALOG.read_text(encoding='utf8')), key=lambda d: d['id'])
            spec = dict(profile='manual-compact-9-pass', version=2, cardIds=[d['id'] for d in cards],
                        dimensions=dict(state=48, board=32, actions=36))
            net = ext.model.Policy(spec, width=192, depth=3, mechanics=True)
        old = torch.optim.AdamW(net.parameters(), lr=3e-6, fused=False)
        for name, p in net.named_parameters():
            if not name.startswith('belief.'):
                p.grad = torch.ones_like(p)
        old.step()
        old.zero_grad(set_to_none=True)
        saved = dict(schema=spec, model=net.state_dict(), optimizer=old.state_dict(), step=1,
                     metadata=dict(teacher_free=True), catalog_hash=net.catalog_hash)
        extra = dict(deepcopy(cards[0]), id='extra', text='zzunseen')
        candidate, opt = ext.fork(net, saved, [*cards, extra, dict(extra, id='more')])
        self.assertEqual(ext.coverage(net, candidate)['in_collision'], 2)
        self.assertEqual(candidate.spec['cardIds'][-2:], ['extra', 'more'])
        self.assertNotIn('extended_catalog', net.spec)
        for (name, p), (other, q) in zip(net.named_parameters(), candidate.named_parameters(), strict=True):
            self.assertEqual(name, other)
            for left, right in [(p, q), *((x, opt.state[q][k]) for k, x in old.state.get(p, {}).items())]:
                expected = left if left.shape == right.shape else ext.widen(left.detach(), right.shape)
                self.assertTrue(torch.equal(right, expected), name)
        row, _ = ext.decode(frame(), 615)
        inputs = ext.model.batch_rows([row], net.device, candidate.spec)
        scores, value, *_ = candidate(*inputs, torch.zeros(1, 192), compute_belief=False)
        (scores[0, 0]-scores[0, 1]+value.sum()).backward()
        for grad in (candidate.design.weight.grad[614], candidate.text.weight.grad[:, -1]):
            self.assertTrue(grad.isfinite().all() and grad.abs().sum() > 0)
        opt.step()
        self.assertTrue(candidate.design.weight[614].any())
        self.assertTrue(candidate.text.weight[:, -1].any())
        self.assertFalse(candidate.design.weight[615].any())
        self.assertEqual(old.state[net.design.weight]['step'], 1)
        self.assertEqual(opt.state[candidate.design.weight]['step'], 2)
        with self.assertRaises(ValueError):
            ext.fork(net, saved, [dict(cards[0], cost=777), *cards[1:], extra])


if __name__ == '__main__':
    unittest.main()
