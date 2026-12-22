"""Candidate-only input changes, paired histories and evidence binding."""
from copy import deepcopy
import unittest

import torch

import list_play as study


class ListPlay(unittest.TestCase):
    def test_only_access_to_card_rows_changes_in_both_seats(self):
        state = torch.zeros(10, 48, dtype=torch.int32)
        state[5:, 0] = 1
        board = torch.zeros(10, 8, 32, dtype=torch.int32)
        board[:, :7, 0] = torch.arange(1, 8)
        board[:, :7, 1] = torch.tensor([1, 1, 2, 3, 4, 16, 22])
        board[:, :3, 4] = torch.tensor([3, 1, 2])
        board[:, 5, 20] = 4
        actions = torch.zeros(10, 1, 36, dtype=torch.int32)
        actions[:, 0, :4] = torch.tensor([4, 7, 4, 6])
        original = board.clone()
        modes = torch.arange(5).repeat(2).reshape(10, 1)
        result = study.mask(state, board, actions, modes)
        self.assertTrue(torch.equal(board, original))
        for i in range(10):
            expect = board[i].clone()
            for j in range(3):
                side = 0 if j < 2 else 1
                own = side == i//5
                arm = study.ARMS[i % 5]
                if arm == 'anonymous':
                    expect[j, 0] = 0
                elif arm == 'neither' or (arm == 'own' and not own) or (arm == 'opposing' and own):
                    expect[j] = 0
            self.assertTrue(torch.equal(expect, result[i]))
        for target in (actions[:, :, 2], board[:, :, 21]):
            target[0, 0] = 2
            self.assertRaisesRegex(ValueError, 'Link', study.mask, state, board, actions, modes)
            target[0, 0] = 0

    def test_reject_unpaired_first_choice_and_opponent_change(self):
        prior = ('past', 'first', 1, b'p', 0)
        a = ('net', 'later', 2, b'q', 1)
        b = (*a[:-1], 0)
        self.assertEqual(study.difference([prior, a], [prior, b]), dict(at=1, phase='later', turn=2))
        self.assertIsNone(study.difference([prior, a], [prior, a]))
        for change in [[prior], [prior, (*a[:3], b'x', 0)], [(*prior[:-1], 1), b]]:
            self.assertRaises(ValueError, study.difference, [prior, a], change)

    def test_readback_rejects_reassigned_trials_even_with_new_hash(self):
        valid = dict(winner='corp', steps=9, phases={'first': 1}, first=None)
        rows, keys = [], []
        for i in range(study.WIDTH):
            names = ('dev-corp-1-a', 'dev-runner-1-b')
            keys.append((tuple(n[:-2] for n in names), (('c', 'r'), ('x', str(i)))))
            for seat in study.SIDES:
                rows.append(dict(index=i, seat=seat, lineup=['c', 'r', ['x', str(i)], names],
                                 arms={a: dict(valid) for a in study.ARMS}))
        batch = dict(spec='test', rival='medium', start=0, rows=rows, seconds=10)
        def check(body):
            record = dict(batch=body, sha256=study.evidence(body))
            study.check(record, 'test', keys, 'medium', 0)
        check(batch)
        for field, value in [('index', 1), ('seat', 'runner'), ('arms', {})]:
            changed = deepcopy(batch)
            changed['rows'][0][field] = value
            self.assertRaises(ValueError, check, changed)
        rows[-1]['arms']['anonymous']['winner'] = 'runner'
        self.assertRaisesRegex(ValueError, 'Unexplained', check, batch)


if __name__ == '__main__':
    unittest.main()
