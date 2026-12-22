from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from turn_recall import ARMS, Recall, first_change


class RecallTest(unittest.TestCase):
    def test_paired_wins_and_caps_keep_the_original_denominator(self):
        from turn_recall_score import effects
        win = dict(winner='runner', step_cap=None, steps=89, decisions=6, first=None)
        cap = dict(winner=None, step_cap=3000, steps=3000, decisions=24, first=dict(step=4, turn=3))
        game = dict(full=win, two=win, round=cap, current=win)
        result = effects(game)
        self.assertEqual(result['full_round'], 100)
        self.assertEqual(result['round_current'], -100)
        self.assertEqual(result['full_two'], 0)
        with self.assertRaisesRegex((RuntimeError, ValueError, AssertionError), 'diverged'):
            effects(dict(game, two=dict(cap, first=None)))

    def test_rolling_window_matches_clean_replay_including_setup_and_skips(self):
        torch.manual_seed(11)
        net = SimpleNamespace(history=torch.nn.GRU(3, 3, batch_first=True), width=3)
        runner = Recall(net, len(ARMS))
        memory = {(0, 'corp'): 'unrelated'}
        rounds = [0, 1, 1, 2, 3, 3, 5, 5, 6]
        x = torch.randn(len(ARMS), len(rounds), 3)

        def decide(batch, nets, states):
            seats = [(job['i'], 'runner') for job in batch]
            h = torch.stack([states.get(k, torch.zeros(3)) for k in seats])
            _, nxt = net.history(x[:, step:step+1], h[None])
            states.update(zip(seats, nxt[0], strict=True))
            return [0]*len(seats)

        runner.original = decide
        with net.history.register_forward_pre_hook(runner.capture), torch.inference_mode():
            for step, turn in enumerate(rounds):
                row = np.array([1, 2, 0, 0, 1, 1, turn], dtype='<i2').tobytes()
                jobs = [dict(i=i, pilot='net', side='runner', row=row) for i in range(len(ARMS))]
                runner.decide(jobs, {'net': net}, memory)
                for i, arm in enumerate(ARMS):
                    minimum = {'full': 0, 'two': turn-1, 'round': turn, 'current': turn}[arm]
                    start = step if arm == 'current' else next(
                        j for j, t in enumerate(rounds) if max(t, 1) >= minimum)
                    _, expected = net.history.forward(x[i:i+1, start:step+1])
                    torch.testing.assert_close(memory[i, 'runner'], expected[0, 0])
        self.assertEqual(memory[0, 'corp'], 'unrelated')

    def test_prechange_information_must_match(self):
        a = [(1, 'a', 0), (2, 'b', 1)]
        b = [(1, 'a', 0), (2, 'b', 3), (3, 'other', 0)]
        self.assertEqual(first_change(a, b), dict(step=1, turn=2))
        self.assertIsNone(first_change(a, a))
        with self.assertRaisesRegex((RuntimeError, ValueError, AssertionError), 'Different Runner'):
            first_change(a, [(1, 'other', 1)])


if __name__ == '__main__':
    unittest.main()
