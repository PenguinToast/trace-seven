"""Paired action collection must preserve the root and both recurrent streams."""
from io import BytesIO
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import Policy, batch_rows
from twin_collect import SEATS, Twins, ancestry, arrays, eligible, proposal, schedule


def request(i, seat, kinds, turn=3, pilot='net'):
    actions = np.zeros((len(kinds), 36), dtype='<i2')
    actions[:, 1] = kinds
    actions[:, 4] = np.arange(len(kinds))
    row = np.zeros(52 + 33 + actions.size, dtype='<i2')
    row[:8] = (1, len(kinds), -1, 0, *[SEATS.index(seat)] * 2, turn, 2)
    row[52:54] = [1, 14]
    row[84:-1] = actions.flatten()
    row[-1] = -1
    return dict(i=i, pilot=pilot, side=seat, row=row.tobytes())


class TwinCollectionTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_assignment_balanced_within_each_block_without_registration_parity(self):
        plans = schedule(1024, 'sample-a')
        self.assertEqual(plans, schedule(1024, 'sample-a'))
        self.assertEqual(plans[:24], schedule(24, 'sample-a'))
        self.assertNotEqual(plans, schedule(1024, 'sample-b'))
        self.assertEqual([p['index'] for p in plans], list(range(1024)))
        for i in range(0, len(plans), 4):
            self.assertEqual({(p['seat'], p['lag']) for p in plans[i:i+4]},
                             {(s, lag) for s in SEATS for lag in range(2)})
        for seat in SEATS:
            for lag in range(2):
                arm = [p for p in plans if p['seat'] == seat and p['lag'] == lag]
                self.assertEqual({p['index'] % 4 for p in arm}, set(range(4)))
                for i in range(0, len(arm)-4, 5):
                    self.assertEqual({p['turn'] for p in arm[i:i+5]}, set(range(2, 7)))
        self.assertRaises(ValueError, schedule, 1023, 'sample')

    def test_proposal_is_independent_of_the_policy_draw_and_balances_kinds(self):
        logits = np.log([.4, .1, .5])
        np.testing.assert_allclose(proposal(logits, np.array([4, 4, 2])), [.325, .175, .5])
        self.assertRaises(ValueError, proposal, np.array([0., -np.inf]), np.array([2, 0]))
        plan = dict(seat='runner', turn=3)
        root = request(0, 'runner', [1, 3])
        self.assertEqual(eligible(root, plan).tolist(), [1, 3])
        for index, value in [(5, 0), (6, 2), (7, 5), (4+24, 9)]:
            row = np.frombuffer(root['row'], '<i2').copy()
            row[index] = value
            self.assertIsNone(eligible(dict(root, row=row.tobytes()), plan))
        self.assertIsNone(eligible(request(0, 'runner', [1]), plan))
        for index in (2, 3, -1):
            row = np.frombuffer(root['row'], '<i2').copy()
            row[index] = 1
            self.assertRaises(ValueError, eligible, dict(root, row=row.tobytes()), plan)

    @torch.inference_mode()
    def test_hooks_filter_opponents_capture_post_adjustment_and_keep_misses_and_ties(self):
        spec = dict(version=2, dimensions=dict(board=32, actions=36), cardIds=['palisade'])
        net = Policy(spec, width=16, depth=1, kind_balance=.6).eval()
        plans = [dict(index=i, seat=s, lag=0, turn=3) for i, s in enumerate(['corp', 'runner', 'corp'])]
        batches = [[request(i, 'runner', [1, 3], pilot='past') for i in [4, 5]] +
                   [request(i, 'corp', [4, 4, 1]) for i in [1, 0]],
                   [request(i, 'runner', [2, 8, 8, 8, 1]) for i in [2, 3]]]
        sent = {}
        driver = SimpleNamespace(remaining=[4, 2], receive=lambda w: dict(batch=batches[w]),
                                 send=lambda w, replies: sent.update({w: replies}))
        pairs = Twins(driver, plans, 'test')
        items = [x for w in range(2) for x in pairs.receive(w)['batch'] if x['pilot'] == 'net']
        inputs = batch_rows([np.frombuffer(x['row'], '<i2') for x in items], net.device, spec)
        with net.policy[-1].register_forward_pre_hook(pairs.readout), net.register_forward_hook(pairs.capture):
            net(*inputs, hidden=torch.zeros(4, net.width))
        for i, seat in enumerate(SEATS):
            _, x, logits, kinds = pairs.events[i]
            self.assertEqual(x.shape, (3 + 2*i, net.width))
            raw = net.policy[-1](torch.from_numpy(x))[:, i].numpy()
            np.testing.assert_allclose(logits, raw - .6 * np.log(np.bincount(kinds)[kinds]), atol=1e-6)
        alt = pairs.events[0][0]['alternate']
        switch = (alt+1) % 3
        duplicate = pairs.events[1][0]['alternate']
        pairs.send(0, [1, 1, switch, switch])
        pairs.send(1, [duplicate, duplicate])
        self.assertEqual(sent, {0: [1, 1, alt, switch], 1: [duplicate, duplicate]})
        games = [dict(winner='corp', steps=1, corp='a', runner='b', lists=['left', 'right']) for _ in range(6)]
        records = list(pairs.results(games, 'sha'))
        archive = BytesIO()
        np.savez(archive, **arrays(records[::-1], dict(width=16)))
        archive.seek(0)
        with np.load(archive, allow_pickle=False) as data:
            meta = json.loads(data['metadata'].item())['pairs']
            self.assertEqual(data['offsets'].tolist(), [0, 3, 8, 8])
            self.assertEqual(data['features'].shape, (8, 16))
            self.assertEqual(data['kinds'].tolist(), [4, 4, 1, 2, 8, 8, 8, 1])
            self.assertEqual([(m['selected'], m['alternate']) for m in meta],
                             [(switch, alt), (duplicate, duplicate), (-1, -1)])
        games[3]['winner'] = 'runner'
        with self.assertRaisesRegex(ValueError, 'Unchanged'):
            list(pairs.results(games, 'sha'))

    def test_reject_pre_fork_divergence_including_the_other_seat(self):
        batch = [request(i, 'corp', [1, 4], pilot='past') for i in range(2)]
        driver = SimpleNamespace(remaining=[2], receive=lambda _: dict(batch=batch))
        twins = Twins(driver, [dict(seat='runner', turn=3)], 'test')
        twins.receive(0)
        self.assertRaisesRegex(ValueError, 'sampled actions', twins.send, 0, [1, 0])
        batch[1] = request(1, 'corp', [1, 2], pilot='past')
        self.assertRaisesRegex(ValueError, 'observations', twins.receive, 0)
        batch.pop()
        self.assertRaisesRegex(ValueError, 'Missing twin', twins.receive, 0)

    def test_distinct_older_opponents_require_verified_ancestry(self):
        base, a, b = [dict(games=n, sha256=str(n), teacher_free=True) for n in (30, 20, 10)]
        ancestry([base, a, b])
        for change in (dict(teacher_free=False), dict(teacher_free=None), dict(games=31),
                       dict(games=20), dict(sha256=a['sha256'])):
            self.assertRaises(ValueError, ancestry, [base, a, dict(b, **change)])


if __name__ == '__main__':
    unittest.main()
