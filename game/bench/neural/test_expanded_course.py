"""E1243. Deterministic retries, private recurrent state and coverage across rounds."""
import json
import math
import random
import unittest
from unittest.mock import Mock, patch

import torch

import catalog_batch as batch
from expanded_course import rotate


class ExpandedCourse(unittest.TestCase):
    def test_retry_changes_only_both_seats_of_the_capped_game(self):
        keys = [(i, s) for i in range(3) for s in batch.SIDES]
        label = 'expanded-e1243-1243001'
        original = batch.streams(keys, label, None)
        retried = batch.streams(keys, label, 1)
        replay = batch.streams(keys[::-1], label, 1)

        def draws(rng):
            return [rng.getrandbits(24) for _ in range(10)]

        for key in keys:
            prior = draws(random.Random(json.dumps([label, *key])))
            self.assertEqual(draws(original[key]), prior)
            current = draws(retried[key])
            self.assertEqual(current, draws(replay[key]))
            self.assertEqual(current == prior, key[0] != 1)
        for roster, retry in ((keys, True), (keys, 3), (keys[:-1], 2)):
            with self.assertRaisesRegex(ValueError, 'incomplete game'):
                batch.streams(roster, label, retry)

    def test_dispatch_restores_order_and_keeps_memory_private(self):
        a, b = Policy(10), Policy(20)
        policies = [(b, a), (b, a), (a, b)]
        seats = [(0, 'runner'), (1, 'corp'), (2, 'corp')]
        rows = [(3, 2), (4, 2), (5, 1)]
        memory = {(i, s): torch.tensor([float(2*i+j)])
                  for i in range(3) for j, s in enumerate(batch.SIDES)}
        before = {k: h.clone() for k, h in memory.items()}
        rng = {k: Mock(getrandbits=Mock(return_value=d << 20)) for k, d in zip(seats, [2, 4, 15])}
        with patch.object(batch.transfer.model, 'batch_rows', pack):
            results = batch.dispatch(seats, rows, memory, rng, policies, .5)
        # At temperature .5 the first action has probability 1/5.
        self.assertEqual([r[0] for r in results], [0, 1, 0])
        torch.testing.assert_close(torch.tensor([r[1] for r in results]),
                                   torch.log(torch.tensor([.2, .8, 1.])))
        self.assertEqual([r[2] for r in results], [.125, .25, .5])
        self.assertEqual([r[3].item() for r in results], [14, 26, 19])
        for generator in rng.values():
            generator.getrandbits.assert_called_once_with(24)
        for _, _, _, after in results:
            after.zero_()
        self.assertEqual(a.after.tolist(), [[14.], [19.]])
        self.assertEqual(b.after.tolist(), [[26.]])
        for k, h in memory.items():
            torch.testing.assert_close(h, before[k])

    def test_dispatch_rejects_duplicates_and_incomplete_legal_scores(self):
        key = (0, 'runner')
        with self.assertRaisesRegex(ValueError, 'Invalid batch'):
            batch.dispatch([key, key], [(1, 2)]*2, {}, {}, [], 1.)
        net = Policy(0)
        with patch.object(batch.transfer.model, 'batch_rows', return_value=(torch.tensor([[1, 1]]),)):
            with self.assertRaisesRegex(ValueError, 'Bad output'):
                batch.dispatch([key], [(1, 2)], {key: torch.zeros(1)}, {}, [(net, net)], 1.)

    def test_dispatch_rejects_a_truncated_menu_even_when_scores_are_finite(self):
        net = Policy(0)
        key = (0, 'runner')
        with patch.object(batch.transfer.model, 'batch_rows', pack):
            with self.assertRaisesRegex(ValueError, 'Bad output'):
                batch.dispatch([key], [(1, 3)], {key: torch.zeros(1)}, {}, [(net, net)], 1.)

    def test_rotation_preserves_lessons_editions_and_registration_order(self):
        editions = ['historical', 'reboot']*27 + ['historical']*48
        pairs = [{s: dict(identity=f'{s}-{i}', format=edition) for s in batch.SIDES}
                 for i, edition in enumerate(editions)]
        rounds = rotate(pairs)
        self.assertEqual(list(map(len, rounds)), [51, 51])
        ordered = [p for both in zip(*rounds) for p in both]
        self.assertEqual([p['corp'] for p in ordered], [p['corp'] for p in pairs])
        self.assertEqual([p['runner'] for p in ordered[:2]], [p['runner'] for p in pairs[:2]])
        for edition in set(editions):
            expected = [p['runner'] for p in pairs[2:] if p['runner']['format'] == edition]
            actual = [p['runner'] for p in ordered[2:] if p['corp']['format'] == edition]
            self.assertEqual(actual, expected[1:] + expected[:1])
        for i, p in enumerate(ordered):
            self.assertEqual(p['seed'], f'expanded-e1243-{i%2}/{i//2}')
        pairs[2]['runner']['format'] = 'reboot'
        with self.assertRaisesRegex(ValueError, 'edition'):
            rotate(pairs)


def pack(rows, device, spec):
    return (torch.tensor(rows),)


class Policy:
    device, spec = 'cpu', {}

    def __init__(self, offset):
        self.offset = offset

    def __call__(self, rows, h, *, compute_belief):
        logits = torch.tensor([[0., math.log(2.)]]*len(rows))
        logits[rows[:, 1] == 1, 1] = -torch.inf
        self.after = h + self.offset + rows[:, :1]
        return logits, h[:, 0]/8, None, self.after
