"""E683. Exercise the binary Driver and sampled packed policy on CPU."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arena
from model import Policy
from native import Driver
from test_native_forward import SPEC, manual


# Retire deal 1 with both seats pending. Deal 2 refills its slot, then
# continues alone so the last batches reuse only part of the host buffer.
FRAMES = [
    ([(0, 'corp', 3, 1), (1, 'runner', 8, 4)], []),
    ([(1, 'corp', 3, 7), (0, 'runner', 4, 2)], []),
    ([(0, 'corp', 7, 4), (2, 'runner', 6, 5)], [(1, 2, 2)]),
    ([(2, 'corp', 2, 3)], [(0, 0, 3)]),
    ([(2, 'runner', 3, 2)], []),
    ([], [(2, 1, 3)]),
]


class DispatchRecordTest(unittest.TestCase):
    def setUp(self):
        torch.set_num_threads(1)
        torch.manual_seed(683)
        self.net = Policy(dict(SPEC, profile='manual-compact-9-pass'), width=16, depth=1)

    def play(self, enabled, *, menus=False, defer=True, frames=False):
        def play(config, *args, **kwargs):
            return arena.play(dict(config, profile=True), *args, **kwargs,
                              dispatch_before_record=enabled, record_order=True, frame_storage=frames)

        with patch('test_native_forward.play', play), patch('arena.print') as logged:
            results, kept, sim = manual(self.net, True, FRAMES, record_menu=menus,
                                        pinned_readback=True, defer_hashes=defer)
        stats = json.loads(logged.call_args.args[0])['arena']
        self.assertEqual([t.job for t in kept], [0, 0, 2, 2])
        samples = [(t.job, t.prior_counts, [(row.tobytes(), logp, value, state.tobytes(),
                                            menu[0].tobytes() if menu else None)
                                           for row, logp, value, state, *menu in t]) for t in kept]
        return stats, (sim.trace, sim.digests, results, samples)

    def test_frame_views_match_record_order_digest_behavior_and_survive_retirement(self):
        for menus in (True, False):
            stock, expected = self.play(False, menus=menus)
            shared, actual = self.play(False, menus=menus, frames=True)
            self.assertEqual(actual, expected)
            self.assertNotIn('frame_storage_rows', stock)
            self.assertEqual(shared['frame_storage_rows'], stock['neural_steps'])

    def test_send_then_record_matches_original_hashes_rewards_and_behavior(self):
        events = []
        send, receive, record = Driver.send, Driver.receive, arena._record

        def sent(driver, w, answers):
            send(driver, w, answers)
            answers.clear()  # The wire slice cannot alias the retained moves.
            events.append('sent')

        def received(driver, w):
            events.append('receive')
            return receive(driver, w)

        def recorded(*args):
            record(*args)
            events.append('record')

        for menus, defer in [(False, True), (True, False)]:
            events.clear()
            old, expected = self.play(False, menus=menus, defer=defer)
            with patch.object(Driver, 'send', sent), patch.object(Driver, 'receive', received), \
                    patch('arena._record', recorded):
                new, actual = self.play(True, menus=menus, defer=defer)
            self.assertEqual(events, ['receive', 'sent', 'record'] * (len(FRAMES)-1) + ['receive'])
            self.assertEqual(actual, expected)
            self.assertNotIn('post_dispatch_batches', old)
            self.assertEqual(new['post_dispatch_batches'], old['batches'])
            self.assertLessEqual(new['post_dispatch_record_s'], new['sample_record_s'])
            self.assertEqual(old['readback_bytes'], new['readback_bytes'])

    def test_invalid_move_never_recorded_and_record_failure_stops_next_receive(self):
        with patch('arena._sample', return_value=[1, 0]), patch('arena._record') as record:
            with self.assertRaisesRegex(ValueError, 'Illegal menu index'):
                self.play(True)
            record.assert_not_called()
        with patch('arena._record', side_effect=ValueError('bad trajectory')), \
                patch.object(Driver, 'receive', autospec=True, side_effect=Driver.receive) as receive, \
                patch.object(Driver, 'send', autospec=True, side_effect=Driver.send) as send:
            with self.assertRaisesRegex(ValueError, 'bad trajectory'):
                self.play(True)
            self.assertEqual(receive.call_count, 1)
            self.assertEqual(send.call_count, 1)
        self.assertTrue(self.net.training)

    def test_requires_single_pinned_shadow(self):
        for retry, pinned in [(True, True), (False, False)]:
            with patch('test_native_forward.play',
                       lambda *a, **kw: arena.play(*a, **kw, dispatch_before_record=True)):
                with self.assertRaisesRegex(ValueError, 'single pinned shadow'):
                    manual(self.net, True, [], retry=retry, pinned_readback=pinned)
