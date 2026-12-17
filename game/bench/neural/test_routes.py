"""Full-encoder Runner policy features. No simulator or accelerator required."""
import sys
import unittest
from pathlib import Path

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from routes import Routes


IDS = ['palisade', 'scatter_field', 'hafrun', 'bran_1_0', 'whitespace', 'marjanah',
       'cleaver', 'unity', 'mayfly', 'sure_gamble', 'muse']


def card(name):
    return IDS.index(name) + 1


def position():
    state = torch.zeros(48, dtype=torch.int32)
    state[:2] = 1
    board = torch.zeros(13, 32, dtype=torch.int32)
    # Server A has a matching breaker. Server B has two ICE, one unmatched.
    # Server C is empty. One-based links refer to rows, not server ordinals.
    board[:3, 1] = 14
    for i, (name, server, category) in enumerate(
            [('palisade', 1, 23), ('scatter_field', 2, 24), ('palisade', 2, 23)], 3):
        board[i, 0], board[i, 1], board[i, 21] = card(name), 15, server
        board[i, 5] = board[i, 14] = board[i, category] = 1
    board[6, 0], board[6, 1] = card('marjanah'), 13
    actions = torch.zeros(10, 36, dtype=torch.int32)
    for i in range(3):
        actions[i, 1], actions[i, 3] = 3, i + 1
    for i, name in enumerate(['cleaver', 'unity', 'mayfly', 'sure_gamble'], 7):
        board[i, 0], board[i, 1] = card(name), 6
        actions[i - 4, 0], actions[i - 4, 1], actions[i - 4, 2] = card(name), 4, i + 1
    actions[7, 1], actions[7, 3] = 8, 2  # unrelated ability pointing at server B
    actions[8, 1] = 1  # basic credit, plus one padding row
    return state[None], board[None], actions[None]


class RouteTest(unittest.TestCase):
    def setUp(self):
        self.net = Routes(IDS)
        self.state, self.board, self.actions = position()

    def features(self):
        return self.net.features(self.state, self.board, self.actions)[0].int().tolist()

    def test_destination_and_program_are_both_conditioned_on_current_rig(self):
        self.assertEqual(self.features(), [
            [0, 1, 0, 0], [1, 0, 0, 0], [0] * 4,  # A, B, C
            [0, 0, 0, 1], [0, 0, 1, 0], [0, 0, 1, 0],  # fracter, decoder, AI
            *([[0] * 4] * 4),
        ])
        # A dual-type wall requires one match, not both types.
        self.board[0, 4, 0] = card('hafrun')
        self.board[0, 4, 23] = 1
        self.assertEqual(self.features()[1], [0, 1, 0, 0])
        self.assertEqual(self.features()[4], [0, 0, 0, 1])

    def test_only_live_public_stops_and_installed_programs_count(self):
        # The decklist, held cards and a suppressed program are not a rig.
        self.board[0, 11, 0], self.board[0, 11, 1] = card('unity'), 2
        self.board[0, 12, 0], self.board[0, 12, 1] = card('unity'), 17
        self.board[0, 12, 26] = -1
        self.assertEqual(self.features()[1], [1, 0, 0, 0])
        self.board[0, 12, 26] = 1
        self.assertEqual(self.features()[1], [0, 1, 0, 0])
        self.board[0, 12, 19] = 3
        self.assertEqual(self.features()[1], [1, 0, 0, 0])
        # Even a remembered or known print does not count before rez.
        self.board[0, 4, 5] = 0
        self.board[0, 5, 14] = 0
        self.assertEqual(self.features()[1], [0] * 4)
        self.board[0, 3, 19] = 2
        self.assertFalse(any(map(any, self.features())))
        self.board[0, 3, 19], self.board[0, 4, 5] = 0, 1
        self.board[0, 3, 0], self.board[0, 4, 0] = card('bran_1_0'), card('whitespace')
        self.assertFalse(any(map(any, self.features())))

    def test_links_survive_row_permutations_and_do_not_cross_seats(self):
        expected = self.features()
        # Reverse all row addresses, with one extra copy of this position
        # from the opposite seat in the same batch.
        b = self.board.size(1)
        self.board = self.board.flip(1)
        for pointer in [self.board[:, :, 21], self.actions[:, :, 2:4]]:
            pointer[pointer > 0] = b + 1 - pointer[pointer > 0]
        self.assertEqual(self.features(), expected)
        result = self.net.features(torch.cat([self.state, self.state * 0]),
                                   self.board.repeat(2, 1, 1), self.actions.repeat(2, 1, 1))
        self.assertEqual(result[0].int().tolist(), expected)
        self.assertFalse(result[1].any())

    def test_intervention_counts_games_once_and_matches_the_same_site_assignment(self):
        from route_probe import contrast
        from styles import SITES
        by_site = {name: dict(offered=i+1, chosen=1) for i, name in enumerate(SITES)}
        a = dict(index=3, preferred=SITES[0], winner='runner', sites=by_site, chosen={}, offered={})
        b = dict(a, index=4, preferred=SITES[2], winner='corp')
        treatment = [dict(b, winner='runner'), a]
        result = contrast([a, b], treatment)
        self.assertEqual((result['games'], result['gained'], result['lost']), (2, 1, 0))
        self.assertEqual(result['baseline']['sites']['preferred']['offered'], 4)
        for rows in ([a], [a, a], [a, dict(b, preferred=SITES[1])]):
            self.assertRaises(ValueError, contrast, [a, b], rows)

    def test_neutral_start_gradient_and_bounded_offsets(self):
        before = torch.random.get_rng_state()
        net = Routes(IDS)
        torch.testing.assert_close(torch.random.get_rng_state(), before)
        with torch.autocast('cpu', dtype=torch.bfloat16):
            delta = net(self.state, self.board, self.actions)
        self.assertEqual(delta.dtype, torch.float32)
        self.assertEqual(delta.tolist(), [[0.] * 10])
        delta.sum().backward()
        self.assertEqual(net.weight.grad.tolist(), [32., 32., 64., 32.])
        with torch.no_grad():
            net.weight.copy_(torch.tensor([-1., 1., 1., -1.]))
        delta = net(self.state, self.board, self.actions)
        self.assertEqual(delta.tolist(), [[1., -1., 0., -1., 1., 1., 0., 0., 0., 0.]])


if __name__ == '__main__':
    unittest.main()
