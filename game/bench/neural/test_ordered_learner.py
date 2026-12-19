"""CPU guards for E428's staging, ordered reductions and per-marker evidence."""
from copy import deepcopy
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from benchmark_prefill import prefill
import link_reduce
from model import Policy
import ordered_learner as ordered
from test_belief_loss import SPEC
from test_link_trial import table


def marker():
    # A partial final block and a partial last batch. The two shuffles change
    # the padding widths but never the number of live rows or steps.
    record = dict(observations=1152, maxima=[115, 40], peaks=[4, 16], fallback='none', passes=[])
    log = [dict(verified=2), dict(iteration=9, decisions=1010)]
    for board, actions in ((134880, 45600), (136000, 46080)):
        record['passes'].append(dict(forward=2, backward=2, board=board, actions=actions))
        padding = dict(steps=dict(live=1152, allocated=1184), board=dict(live=100314, allocated=board),
                       actions=dict(live=6038, allocated=actions))
        log.append(dict(ppo=dict(steps=1152, choices=1010, padding=padding)))
    return log + [dict(total_s=3., ppo_no_prefill=True, ordered_ppo=record)]


class OrderedLearnerTest(unittest.TestCase):
    def test_reject_incorrect_layout_even_if_wide(self):
        board, info = table([32, 2])
        board[1:32, 20] = 32  # plus the destination's own null send
        self.assertEqual(ordered.inspect_links(board, info), [32, 1])
        bad = np.ndarray(board.shape, dtype=np.int16, buffer=bytearray(board.nbytes+1), offset=1)
        for b, s in [(bad, info), (board[:-1], info), (board, info[:, :4]), (board[::-1], info)]:
            with self.assertRaises(ValueError):
                ordered.inspect_links(b, s)
        board[33, 21] = 3
        with self.assertRaisesRegex(ValueError, 'outside'):
            ordered.inspect_links(board, info)
        for name in ordered.ORIGINAL:
            with self.assertRaises(ValueError):
                ordered.inject(name, b'wrong release')

    def test_ordered_and_both_fallbacks_keep_stock_outputs_and_gradients(self):
        with torch.random.fork_rng(devices=[]):
            torch.manual_seed(428)
            net = Policy(SPEC, width=192, depth=1).train()
        net.configure_indexing('padding')
        for width, fan_in, mode in [(32, 31, 'none'), (32, 32, 'links'), (257, 3, 'dense')]:
            packed, info = table([width])
            packed[1:, 1] = 1
            packed[1:fan_in, 20] = width
            packed[1:3, 21] = 1
            peaks = ordered.inspect_links(packed, info)
            self.assertEqual(ordered._fallback(peaks, [width, 3]), mode)
            board = torch.from_numpy(packed[1:]).int().unsqueeze(0)
            actions = torch.zeros(1, 3, 36, dtype=torch.int32)
            actions[0, :, 1] = 1
            actions[0, :, 2] = width

            def compute():
                net.zero_grad(set_to_none=True)
                logits, value, _, _ = net(torch.zeros(1, 48, dtype=torch.int32), board, actions,
                                          torch.zeros(1, 192), compute_belief=False)
                (logits.sum()+value.sum()).backward()
                return (logits, value, {k: v.grad for k, v in net.named_parameters() if v.grad is not None})

            expected = compute()
            with (patch.object(link_reduce, '_cpu', wraps=link_reduce._cpu) as launch,
                  ordered._links(net, mode) as counts):
                got = compute()
            torch.testing.assert_close(got, expected, rtol=0, atol=0)
            self.assertEqual(launch.call_count, int(mode == 'none'))
            self.assertEqual(counts, dict(forward=1, backward=1, board=width, actions=3))
            self.assertNotIn('_members', vars(net))
            self.assertFalse(net.send._forward_hooks)

    def test_epoch_failure_cannot_leave_actor_hooks_or_finish(self):
        args = SimpleNamespace(stream_audit=True, audit_workers=2, epochs=2, length=16, batch=1024,
                               profile=True, bucket=True, current_links=True, forced_passes=True,
                               belief_mode='none', ppo_no_prefill=True, catalogue_padding=True)
        resident = SimpleNamespace(length=16, share_board=False, bound_links=False, labels=None, _counts=None,
                                   ordered_peaks=[1, 1], bpos=[0], apos=[0], info=[0], sequences=[])
        with torch.random.fork_rng(devices=[]):
            net = Policy(dict(SPEC, profile='manual-compact-9-pass'), width=192, depth=1)
        net.configure_indexing('padding')
        attempt = ordered.Ordered(args, resident, True)

        def fail(module, *a, **kw):
            self.assertTrue(hasattr(module, '_menu_pair') and hasattr(module, '_catalogue_bags'))
            self.assertIn('_members', vars(module))
            raise RuntimeError('PPO failed')

        before = torch.are_deterministic_algorithms_enabled()
        warn = torch.is_deterministic_algorithms_warn_only_enabled()
        try:
            torch.use_deterministic_algorithms(True)
            with prefill(False), self.assertRaisesRegex(RuntimeError, 'PPO failed'):
                attempt.run(fail, net, object(), resident.sequences, args, None, rl=True, resident=resident)
        finally:
            torch.use_deterministic_algorithms(before, warn_only=warn)
        self.assertFalse(any(k in vars(net) for k in ('_members', '_menu_pair', '_catalogue_bags')))
        self.assertFalse(net._forward_pre_hooks)
        with self.assertRaisesRegex(ValueError, 'missing pass'):
            attempt.finish()

    def test_check_recovered_marker_rejects_partial_work_or_changed_route(self):
        log = marker()
        proof = ordered.verify(log)
        self.assertEqual(proof['observations'], 1152)
        log.insert(1, dict(graphs=2))
        self.assertEqual(ordered.verify(log), proof)
        for obj, change in [
            (proof['passes'][1], dict(backward=1)),
            (proof['passes'][0], dict(forward=1, backward=1)),
            (proof['passes'][0], dict(actions=45584)),
            (proof, dict(peaks=[32, 2])),
            (proof, dict(maxima=[115, 257])),
            (proof, dict(passes=proof['passes'][:1])),
            (log[-2]['ppo']['padding']['board'], dict(live=100315)),
            (log[-4], dict(ordered_ppo=deepcopy(proof))),
        ]:
            with self.subTest(change=change), patch.dict(obj, change), self.assertRaises(ValueError):
                ordered.verify(log)
        proof.update(peaks=[32, 2], fallback='links')
        self.assertEqual(ordered.verify(log)['fallback'], 'links')


if __name__ == '__main__':
    torch.set_num_threads(1)
    unittest.main()
