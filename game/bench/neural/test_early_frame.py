"""CPU checks for early actor submission with a locally compiled frame_pack library."""
from io import BytesIO
import os
from pathlib import Path
import sys
from time import perf_counter
from types import SimpleNamespace
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from early_frame import EarlyFrame
from native import Driver, POLICY_MAGIC
from native_forward import Forward
from model import Policy
from test_frame_pack import frame
from test_native_forward import SPEC, request


LIBRARY = os.environ.get('FRAME_PACK_LIBRARY')


def magic(version):
    return POLICY_MAGIC + 4 * (version - 2) + 3  # shadow, forced passes


def policy(version):
    with torch.random.fork_rng(devices=[]):
        torch.manual_seed(360)
        return Policy(dict(SPEC, profile=f'manual-compact-{version}-pass'), width=16, depth=1).eval()


@unittest.skipUnless(LIBRARY, 'Set FRAME_PACK_LIBRARY to the compiled frame_pack library')
class EarlyFrameTest(unittest.TestCase):
    def test_submit_before_decode_and_consume_once_across_seats_and_terminal_prefixes(self):
        cases = [
            ([request(0, 'corp', 7, 1), request(1, 'runner', 2, 5), request(2, 'corp', 4, 2)], []),
            ([request(2, 'corp', 3, 7), request(1, 'corp', 11, 2), request(3, 'runner', 6, 4)],
             [(0, 2, 3, 2)]),
            ([request(3, 'corp', 2, 1), request(1, 'runner', 3, 2)], [(2, 0, 3, 1)]),
        ]
        for version in (6, 9):
            with self.subTest(version=version):
                net = policy(version)
                ordinary = Forward(net, None, 4, optimized=True)
                early = EarlyFrame(net, None, 4, LIBRARY, False)
                jobs = [dict(index=i, corp='net', runner='net') for i in range(4)]
                pipes = SimpleNamespace(stdin=BytesIO(), stdout=None)
                driver = Driver(pipes, jobs, 3, forced_passes=True, shadow=True,
                                live_ice=True, subroutines=True, captions=True, run_history=True,
                                access_links=version == 9, current_links=version == 9)
                driver.on_frame = early.start
                calls = []
                handle = net.register_forward_hook(lambda *_: calls.append(True))
                self.addCleanup(handle.remove)
                for turn, (rows, done) in enumerate(cases):
                    header, payload = frame(rows, done=done, magic=magic(version))
                    pipes.stdout = BytesIO(header + payload)
                    batch = driver.receive(0)['batch']
                    self.assertEqual(len(calls), 2*turn + 1)
                    before = perf_counter()
                    logits, values, prior, ready = early.step(batch, bf16=False)
                    self.assertLessEqual(before, ready)
                    self.assertLessEqual(ready, perf_counter())
                    self.assertEqual(len(calls), 2*turn + 1)
                    expected = ordinary.step(batch, bf16=False)
                    for got, want in zip((logits, values, prior), expected[:3], strict=True):
                        torch.testing.assert_close(got, want, rtol=0, atol=0)
                    self.assertTrue(torch.equal(early._history, ordinary._history))
                    self.assertEqual(early.upload_bytes, ordinary.upload_bytes)
                    self.assertEqual(early.shape, ordinary.shape)
                    if turn == 1:
                        self.assertTrue(prior[0].any())  # same Corp, reordered
                        self.assertFalse(prior[1:].any())  # new seat and new deal
                    if turn == 2:
                        self.assertTrue(prior[1].any())  # dormant Runner returns
                    driver.send(0, logits.argmax(dim=1).tolist())

    def test_no_second_submission_or_reuse_of_an_answer(self):
        net = policy(6)
        rows = [dict(request(0, 'runner', 4, 2), pilot='net')]
        wire = frame(rows, magic=magic(6))
        actor = EarlyFrame(net, None, 2, LIBRARY, False)
        with self.assertRaises(ValueError):
            actor.step(rows, bf16=False)
        actor.start(*wire)
        with self.assertRaises(ValueError):
            actor.start(*wire)
        actor = EarlyFrame(net, None, 2, LIBRARY, False)
        actor.start(*wire)
        actor.step(rows, bf16=False)
        with self.assertRaises(ValueError):
            actor.step(rows, bf16=False)

    def test_no_prediction_for_mismatched_decoded_frame(self):
        net = policy(9)
        a = dict(request(0, 'runner', 4, 2), pilot='net')
        b = dict(request(1, 'corp', 4, 2), pilot='net')
        wire = frame([a, b], magic=magic(9))
        # Same lengths and seat, different visible state in only the last row.
        stale = request(2, 'corp', 4, 2)['row']
        for error, batch in [
            ('short', [a]), ('order', [b, a]), ('slot', [a, dict(b, i=2)]),
            ('side', [a, dict(b, side='runner')]), ('bytes', [a, dict(b, row=stale)]),
            ('mutable', [a, dict(b, row=bytearray(b['row']))]),
            ('pilot', [a, dict(b, pilot='past')]), ('precision', [a, b]),
        ]:
            with self.subTest(error=error):
                actor = EarlyFrame(net, None, 3, LIBRARY, False)
                actor.start(*wire)
                with self.assertRaises(ValueError):
                    actor.step(batch, bf16=error == 'precision')

    def test_invalid_frame_cannot_advance_history(self):
        net = policy(9)
        row = request(0, 'runner', 4, 2)
        header, body = frame([row], magic=magic(9))
        for wire in [
            (header, body[:-1]), (header, body[:-2] + bytes(2)),  # leaked private label
            frame([row], magic=magic(9)-2), frame([row], magic=magic(6)),
            frame([row, row], magic=magic(9)), frame([], done=[(1, 0, 1, 0)], magic=magic(9)),
        ]:
            actor = EarlyFrame(net, None, 2, LIBRARY, False)
            with self.assertRaises(ValueError):
                actor.start(*wire)
            self.assertFalse(actor._history.any())


if __name__ == '__main__':
    unittest.main()
