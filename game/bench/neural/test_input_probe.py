"""Choice diagnostics must hold history fixed and keep pointers in their own layout."""
from io import BytesIO
from pathlib import Path
import struct
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch

from input_probe import hidden_states, parts, replay, restore, subroutine_audit
from model import batch_rows
from test_belief_loss import learner, seat


class ProbeTests(unittest.TestCase):
    def test_replay_keeps_seats_split_and_selects_student_independently_of_archive(self):
        frames = bytearray()
        for side in (1, 0, 1):
            row = seat(side, labels=False).rows[0]
            row[2] = -1
            compact = row.copy()
            parts(compact)[1][0, 12] = 3
            frames.extend(struct.pack('<3I', 0, len(row), len(compact)) + row.tobytes() + compact.tobytes())
        for flags in ([], ['--forced-passes'], ['--live-ice'], ['--forced-passes', '--live-ice'],
                      ['--subroutines'], ['--captions'], ['--forced-passes', '--live-ice', '--subroutines', '--captions']):
            args = SimpleNamespace(runtime='node', trace=Path('archive'), games=1,
                                   **{flag[2:].replace('-', '_'): True for flag in flags})
            with patch('input_probe.subprocess.Popen') as launch:
                child = launch.return_value.__enter__.return_value
                child.stdout = BytesIO(frames)
                child.wait.return_value = 0
                seats = replay(args)
                self.assertEqual(launch.call_args.args[0][-3-len(flags):],
                                 [args.trace/'0000.json', args.trace/'0000.choices.json', '1', *flags])
            self.assertEqual({k: len(v) for k,v in seats.items()}, {(0, 1): 2, (0, 0): 1})
            for full, small in seats[0, 1]:
                self.assertEqual(parts(small)[1][0, 12], 3)
                self.assertEqual(parts(full)[1][0, 12], 0)

    def test_subroutine_audit_aligns_missing_rows_by_ice_and_ordinal(self):
        row = seat(0, labels=False).rows[0]
        _, board, actions = parts(row)
        board[2, 2] = 1
        board[3, :4] = [1, 15, 1, 1]
        board[3, 16] = 1
        facts = np.zeros((2, 32), dtype=np.int16)
        facts[:, :3] = [1, 24, 1]
        facts[:, 3] = [1, 2]
        facts[0, 4] = facts[1, 7] = 1
        facts[:, 16:18] = [1, 1]
        facts[:, 20:22] = [4, 3]

        def frame(subs):
            n = len(board) + len(subs)
            raw = np.concatenate((row[:52], board.ravel(), subs.ravel(), actions.ravel(), -np.ones(n, np.int16)))
            raw[0] = n
            return raw

        full = frame(facts)
        last = facts[1:].copy()
        last[0, 7] = 0
        def audit(other):
            with patch('input_probe.paired_rows', return_value=[((0, 0), full, other)]):
                return subroutine_audit(None)['corp_decision']
        exact = audit(full.copy())
        self.assertEqual((exact['current_rows'], exact['with_effect'], exact['different_prompts']), (2, 1, 0))
        self.assertEqual(exact['nonzero']['broken'], 1)
        self.assertEqual(audit(frame(facts[::-1]))['reordered_prompts'], 1)
        delta = audit(frame(last))
        self.assertEqual((delta['missing_rows'], delta['changed_rows'], delta['changed_end']), (1, 1, 1))
        last[0, 20] = 3
        with self.assertRaisesRegex(ValueError, 'public ice'):
            audit(frame(last))
        last[0, 20] = 9
        with self.assertRaisesRegex(ValueError, 'Dangling'):
            audit(frame(last))

    @torch.inference_mode()
    def test_history_is_before_the_move_even_across_chunks(self):
        torch.set_num_threads(1)
        net, _ = learner()
        net.eval()
        rows = seat(1).rows * 26
        states = hidden_states(net, rows)
        self.assertEqual(tuple(states.shape), (130, net.width))
        current = torch.zeros(1, net.width)
        for i, row in enumerate(rows):
            torch.testing.assert_close(states[i], current[0], atol=1e-5, rtol=1e-5)
            current = net(*batch_rows([row], net.device, net.spec), hidden=current)[3]

    def test_cross_layout_restoration_requires_consistent_actions_and_links(self):
        row = seat(0).rows[0]
        raw = row.copy()
        small = row.copy()
        parts(small)[2][0, 2] = 1
        parts(small)[2][0, 22] = 3
        parts(small)[1][0, 8] = 17
        rich = np.concatenate([row[:180], np.zeros(32, np.int16), row[180:], [-1]]).astype(np.int16)
        rich[0] += 1
        parts(rich)[1][-1, 1] = 18
        parts(rich)[2][0, 2] = 5
        for kind in ('caption','state','faces','preview','prompt','previous'):
            state, board, choices = parts(restore(rich, small, kind))
            self.assertEqual(choices[0, 2], 1)
            self.assertEqual(len(board), 4)
            self.assertEqual(choices[0, 22], 0 if kind == 'caption' else 3)
        _, board, choices = parts(restore(rich, small, 'board_links'))
        self.assertEqual(choices[0, 2], 5)
        self.assertEqual(len(board), 5)
        self.assertEqual(choices[0, 22], 3)
        np.testing.assert_equal(row, raw)
        parts(small)[2][0, 1] += 1
        self.assertRaises(ValueError, restore, rich, small, 'caption')
