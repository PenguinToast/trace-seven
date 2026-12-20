"""E842 seat dispatch, evidence binding and live-only control coverage."""
from copy import deepcopy
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import specialist_panels as trial


class Pilot(torch.nn.Module):
    def __init__(self, side):
        super().__init__()
        self.side = side
        self.spec = dict(version=2, profile=trial.PROFILE)
        self.device = torch.device('cpu')
        self.width, self.config = 1, {}
        self.registered = []

    def forward(self, state, board, actions, hidden, *, compute_belief):
        assert not compute_belief and not self.training and (state[:, 0] == self.side).all()
        self.registered.extend(board[:, :, 0].tolist())
        score = hidden + self.side*100 + actions[:, :, 0]
        return score.masked_fill(actions[:, :, 1] == 0, -torch.inf), hidden[:, 0], None, hidden+1+self.side


class SpecialistPanels(unittest.TestCase):
    @torch.inference_mode()
    def test_off_turn_actions_keep_both_lists_legal_mask_and_private_memory(self):
        model = trial.Specialists(Pilot(0), Pilot(1))
        state = torch.tensor([[1, 0], [0, 1], [1, 1]])
        board = torch.tensor([[[1], [2]], [[3], [4]], [[5], [6]]])
        actions = torch.tensor([[[7, 1], [8, 1]], [[9, 1], [0, 0]], [[1, 1], [0, 0]]])
        hidden = torch.tensor([[1.], [5.], [9.]])
        logits, values, _, memory = model(state, board, actions, hidden)
        self.assertEqual(model.corp.registered, [[3, 4]])
        self.assertEqual(model.runner.registered, [[1, 2], [5, 6]])
        self.assertEqual(logits.tolist(), [[108., 109.], [14., -torch.inf], [110., -torch.inf]])
        self.assertEqual(values.tolist(), [1., 5., 9.])
        self.assertEqual(memory.tolist(), [[3.], [6.], [11.]])
        # A subsequent Runner-only tail reverses the order and consumes its own state.
        ix = [2, 0]
        _, values, _, after = model(state[ix], board[ix], actions[ix], memory[ix])
        self.assertEqual(values.tolist(), [11., 3.])
        self.assertEqual(after.tolist(), [[13.], [5.]])
        self.assertEqual(model.corp.registered, [[3, 4]])
        state[0, 0] = 2
        with self.assertRaisesRegex(ValueError, 'Unknown acting seat'):
            model(state, board, actions, hidden)

    def test_only_complete_live_deal_pairs_enter_the_arena(self):
        play = Mock()
        net = dict(net=trial.Specialists(Pilot(0), Pilot(1)))
        run = trial.live_only(play)
        jobs = [dict(index=i, corp=c, runner=r) for i in range(144)
                for c, r in [('net', 'past'), ('past', 'net')]]
        run(dict(pool='dev'), jobs, net, True)
        play.assert_called_once_with(dict(pool='dev'), jobs, net, True)
        for replacement in (jobs[-2], jobs[1], dict(jobs[-1], runner='hard'), dict(jobs[-1], corp='net')):
            with self.assertRaises(ValueError):
                run(dict(pool='dev'), jobs[:-1]+[replacement], net, True)
        with self.assertRaises(ValueError):
            run(dict(pool='confirm'), jobs, net, True)
        self.assertEqual(play.call_count, 1)

    def test_binds_seat_order_and_rejects_changed_or_unverified_endpoints(self):
        with TemporaryDirectory() as tmp:
            fit = Path(tmp)
            learners = dict(a={}, b={})
            for arm in 'ab':
                for n, side in enumerate(trial.SIDES):
                    path = trial.member(fit, arm, side)
                    path.parent.mkdir()
                    torch.save(dict(arm=arm, seat=n, schema=Pilot(n).spec, metadata=dict(teacher_free=True, specialist=side)), path)
                    sha = trial.panels.training.digest(path)
                    learners[arm][side] = dict(checkpoints=['old']*23+[sha])
            bad = deepcopy(learners)
            bad['b']['corp']['checkpoints'].pop(0)
            with self.assertRaisesRegex(ValueError, 'age'):
                trial.candidate(fit, bad, {}, publish=True)
            reused = dict(control=dict(b=learners['b']['runner']['checkpoints'][-1]))
            with self.assertRaisesRegex(ValueError, 'repeated'):
                trial.candidate(fit, learners, reused, publish=True)
            self.assertFalse((fit/'panels').exists())
            point = trial.candidate(fit, learners, {}, publish=True)
            self.assertEqual(trial.candidate(fit, learners, {}).hashes, point.hashes)

            def load(raw, spec, device):
                state = torch.load(raw, weights_only=True, map_location=device)
                return Pilot(state['seat']), state

            path = point.checkpoint('a')
            pair, _ = trial.load_pair(path, Pilot(0).spec, 'cpu', load)
            self.assertEqual((pair.corp.side, pair.runner.side), (0, 1))
            data = torch.load(path, weights_only=True)
            hashes = data['specialists']
            hashes['corp'], hashes['runner'] = hashes['runner'], hashes['corp']
            torch.save(data, path)
            with self.assertRaisesRegex(ValueError, 'seat assignment'):
                trial.candidate(fit, learners, {})
            with self.assertRaisesRegex(ValueError, 'Changed specialist'):
                trial.load_pair(path, Pilot(0).spec, 'cpu', load)


if __name__ == '__main__':
    unittest.main()
