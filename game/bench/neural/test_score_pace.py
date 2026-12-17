"""Seat-private recurrence, matched streams and unconditional timing endpoints."""
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from score_pace import Branches, measures, summary, validate


class Pilot:
    width = 1
    spec = dict(dimensions=dict(board=32, actions=36))

    def __init__(self):
        self.calls = []

    def __call__(self, state, board, actions, hidden):
        self.calls.append(hidden.flatten().tolist())
        logits = torch.tensor([.6, .4]).log().repeat(len(state), 1)
        return logits, None, None, hidden + state[:, 2:3]


def request(i, side='runner', turn=1):
    row = np.zeros(52 + 33 + 2*36, dtype='<i2')
    row[:8] = [1, 2, -1, 0, int(side == 'runner'), 0, turn, 2]
    row[-1] = -1
    return dict(i=i, side=side, pilot='past' if side == 'corp' else 'net', row=row.tobytes())


class ScorePaceTest(unittest.TestCase):
    def setUp(self):
        self.pair = Branches([0], 17, 'pace-test', .6)
        self.nets = dict(runner=Pilot(), corp=Pilot())

    def test_only_corp_forks_and_runner_memory_is_private_and_carried_across_fork(self):
        pair, nets = self.pair, self.nets
        pair.choose([request(0), request(1)], nets)
        self.assertFalse(pair.split)
        # First Corp draw .641195 lies between P(0) = .6 and its tempered value.
        self.assertEqual(pair.choose([request(1, 'corp'), request(0, 'corp')], nets), [0, 1])
        self.assertEqual(pair.split[0]['step'], 1)
        self.assertEqual(nets['corp'].calls, [[0.]])
        self.assertEqual(pair.choose([request(0, turn=2)], nets),
                         pair.choose([request(1, turn=4)], nets))
        pair.choose([request(0), request(1)], nets)
        self.assertEqual(nets['runner'].calls, [[0.], [1.], [1.], [3., 5.]])
        self.assertEqual(pair.streams[0, 'runner'].getstate(), pair.streams[1, 'runner'].getstate())

    def test_sham_and_pre_fork_checks(self):
        pair = Branches([0], 17, 'pace-test', 1)
        self.assertEqual(pair.choose([request(0, 'corp'), request(1, 'corp')], self.nets), [1, 1])
        self.assertFalse(pair.split)
        with self.assertRaisesRegex(ValueError, 'observations'):
            pair.choose([request(0), request(1, turn=2)], self.nets)
        pair.hidden[0, 'runner'] = torch.zeros(1)
        with self.assertRaisesRegex(ValueError, 'memories'):
            pair.choose([request(0), request(1)], self.nets)

    def test_mixed_lineages_or_mismatched_checkpoint_hash_rejected(self):
        block = dict(lane='scratch', start=126976, end=129024, incomplete=0, sha256='a')
        meta = dict(teacher_free=True, games=129024)
        validate('scratch', 'corp', block, meta, 'a')
        for lane, seat, teacher, sha in [('imitation', 'corp', False, 'a'),
                                         ('scratch', 'runner', True, 'a'),
                                         ('scratch', 'corp', False, 'a'),
                                         ('scratch', 'corp', True, 'b')]:
            with self.assertRaises(ValueError):
                validate(lane, seat, block, dict(meta, teacher_free=teacher), sha)

    def test_capped_or_mispaired_games_cannot_enter_summary(self):
        row = dict(steps=0, deal='pace-test/0', winner='runner', corp='c', runner='r', lists=['a', 'b'])
        with self.assertRaises(ValueError):
            self.pair.complete(dict(row, i=0, winner=None))
        self.pair.complete(dict(row, i=0))
        with self.assertRaises(ValueError):
            self.pair.records()
        self.pair.complete(dict(row, i=1, lists=['a', 'other']))
        with self.assertRaisesRegex(ValueError, 'Mismatched deals'):
            self.pair.records()

    def test_point_timing_includes_non_scorers_forfeits_and_terminal_scores(self):
        a = dict(turn=5, winner='corp', reason='flatline', ledger=[[3, 0, 2]], final=[0, 2])
        b = dict(turn=8, winner='corp', reason='points', ledger=[
            [3, 2, 0], [4, 0, 0], [6, 4, 0], [8, 7, 0]], final=[7, 0])
        self.assertEqual(measures(a)['corp_first_positive_turn_capped_9'], 9)
        self.assertEqual(measures(a)['runner_points_at_8'], 2)
        self.assertEqual(measures(b)['corp_points_at_4'], 0)
        self.assertEqual(measures(b)['corp_positive_by_4'], 1)
        result = summary([dict(index=0, fork=None, baseline=a, treatment=a),
                          dict(index=1, fork=dict(step=2), baseline=a, treatment=b)])
        self.assertEqual(result['changed'], 1)
        self.assertEqual(result['means']['corp_points_at_8']['change'], 3.5)
        self.assertEqual(result['means']['corp_win']['change'], 0)
        self.assertEqual(result['means']['corp_flatline']['change'], -.5)
        self.assertEqual(result['means']['corp_points_win_by_8']['change'], .5)
        with self.assertRaisesRegex(ValueError, 'ledger'):
            measures(dict(b, final=[4, 0]))


if __name__ == '__main__':
    unittest.main()
