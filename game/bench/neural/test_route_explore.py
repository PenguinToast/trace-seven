import argparse
from pathlib import Path
import sys
import tempfile
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import Policy, load, save
from route_explore import Explore, export, fit
from test_routes import IDS, position
from train import make_optimizer


class ExplorationTest(unittest.TestCase):
    def setUp(self):
        self.spec = dict(version=2, cardIds=IDS, dimensions=dict(board=32, actions=36))
        self.net = Policy(self.spec, width=16, depth=1).eval()

    def test_uniform_only_on_runner_main_menu(self):
        state, board, actions = (t.repeat_interleave(5, 0) for t in position())
        state[:, 3] = 2
        state[1, 0] = 0
        state[2, 3] = 3
        state[3, 24] = 1
        actions[4, :3, 1] = 1
        hidden = torch.zeros(5, self.net.width)
        args = state, board, actions, hidden
        raw = self.net(*args)
        mixed = Explore(self.net)(*args)
        self.assertTrue(torch.isneginf(mixed[0][0, -1]))
        self.assertEqual(mixed[0][0, :-1].abs().sum(), 0)
        self.assertTrue(torch.equal(raw[0][1:], mixed[0][1:]))
        self.assertTrue(all(torch.equal(a, b) for a, b in zip(raw[1:], mixed[1:], strict=True)))

    def test_fit_and_resume_keep_trunk_and_ancestry(self):
        mask = torch.tensor([[0, 1, 0, 0], [0, 0, 0, 0]], dtype=torch.bool)
        result = fit([(torch.tensor([-5., 0.]), mask, 0)] * 16)
        self.assertGreater(result['logits']['run_matched'], 1)
        self.assertEqual(result['logits']['run_unmatched'], 0)
        self.assertLess(result['loss_after'], result['loss_before'])
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp) / 'base.pt'
            out = Path(tmp) / 'fit.pt'
            args = argparse.Namespace(lr=.0003, route_features=False, reset_optimizer=False, belief_mode='none')
            opt = make_optimizer(self.net, None, args)
            sum(p.sum() for p in self.net.parameters()).backward()
            opt.step()
            save(base, self.net, opt, 16, teacher_free=True, games=4)
            model, cp = load(base, self.spec, 'cpu')
            export(model, cp, out, dict(fit=result))
            updated, meta = load(out, self.spec, 'cpu')
            self.assertTrue(meta['metadata']['teacher_free'])
            self.assertEqual(meta['metadata']['games'], 4)
            self.assertAlmostEqual(updated.routes(*position())[0, 0].item(), result['logits']['run_matched'], 5)
            resumed = make_optimizer(updated, meta, args)
            for key, p in self.net.named_parameters():
                q = updated.get_parameter(key)
                self.assertTrue(torch.equal(p, q))
                self.assertTrue(torch.equal(opt.state[p]['exp_avg'], resumed.state[q]['exp_avg']))
            self.assertFalse(resumed.state[updated.routes.weight])


if __name__ == '__main__':
    unittest.main()
