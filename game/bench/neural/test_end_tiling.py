"""CPU equivalence and coverage for the alternate second PPO pass."""
import random
from types import SimpleNamespace
import unittest

import numpy as np
import torch

if __name__ == '__main__':
    from pathlib import Path
    import sys
    sys.path.insert(0, str(Path(__file__).resolve().parent))

from benchmark_prefill import prefill
import end_tiling as tiling
from learning import _host_batch, credit, epoch
from model import Policy
from ordered_learner import Ordered
from resident import Resident
from test_belief_loss import SPEC, seat


def history(side, n, width=16):
    seq = seat(side, False)
    seq.rows = [seq.rows[i % 5].copy() for i in range(n)]
    seq.behavior = []
    for i, row in enumerate(seq.rows):
        row[9] = i
        seq.behavior.append((-np.log(row[1]), i/(n+1), np.full(width, side+i/(n+1), dtype=np.float32)))
        if i % 11 == 0:
            # The widest board can change blocks or land in a short prefix.
            seq.rows[i] = np.concatenate([row[:180], np.zeros(32, np.int16), row[180:], row[-1:]])
            seq.rows[i][0] += 1
    credit(seq, .8, .95)
    return seq


class EndTiling(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_every_seat_and_remainder_against_single_row_host_batches(self):
        seqs = [history(i % 2, n) for i, n in enumerate([1, 15, *range(32, 48)])]
        cache = Resident(seqs, SPEC, 16, 'cpu', beliefs=False)
        net = Policy(SPEC, width=16, depth=1, mechanics=True)
        refs = (cache.rows, cache.valid, cache.shapes, cache.hidden)
        records = []
        for enabled in (False, True):
            with tiling.second_pass(cache, enabled) as record:
                records.append(record)
                for seq in reversed(seqs):
                    n = len(seq.rows)
                    # Build the independent reference by slicing from the end.
                    spans = (list(reversed([(max(j-16, 0), j) for j in range(n, 0, -16)]))
                             if enabled else [(i, min(i+16, n)) for i in range(0, n, 16)])
                    for k, (start, stop) in enumerate(spans):
                        batch = cache.gather([(seq, k*16)], 16, False)
                        padded = [(seq, min(i, stop-1)) for i in range(start, start+16)]
                        inputs, states, targets, actions, after, effects, labels = _host_batch(
                            net, padded, 1, True, False)
                        targets[stop-start:] = 0
                        effects[stop-start:] = False
                        expected = (inputs, states[:1], targets, actions, after, effects, labels)
                        torch.testing.assert_close(batch, expected, rtol=0, atol=0)
            for actual, original in zip((cache.rows, cache.valid, cache.shapes, cache.hidden), refs):
                self.assertIs(actual, original)
        a, b = records
        self.assertEqual(a['moved'], 30)
        self.assertEqual(b, dict(a, shifted=True, applied=a['end']))
        for bad in (dict(shifted=False), dict(moved=0), dict(applied=a['base']),
                    dict(observations=1), dict(blocks=1)):
            with self.assertRaises(ValueError):
                tiling.verify(dict(b, **bad), True, len(cache.info))

    def test_multiple_of_length_is_noop_and_failure_restores_original_lookup(self):
        cache = Resident([history(0, 32), history(1, 16)], SPEC, 16, 'cpu', beliefs=False)
        original = cache.rows
        with self.assertRaisesRegex(RuntimeError, 'aborted'):
            with tiling.second_pass(cache, True) as record:
                self.assertEqual(record['moved'], 0)
                self.assertEqual(record['base'], record['applied'])
                self.assertTrue(torch.equal(cache.rows, original))
                raise RuntimeError('aborted')
        self.assertIs(cache.rows, original)

    def test_two_epochs_with_unchanged_live_population(self):
        args = SimpleNamespace(stream_audit=True, audit_workers=2, epochs=2, length=16, batch=1024,
                               profile=True, bucket=True, current_links=True, forced_passes=True,
                               belief_mode='none', ppo_no_prefill=True, catalogue_padding=True,
                               entropy=.003, kl_penalty=.2, resident=True, pack_readout=False,
                               reference=False, repair_mismatches=True, persistent_audit=True, overlap_credit=True)
        seqs = [history(0, 19, 192), history(1, 33, 192)]
        cache = Resident(seqs, SPEC, 16, 'cpu', beliefs=False)
        net = Policy(dict(SPEC, profile='manual-compact-9-pass'), width=192, depth=3, mechanics=True)
        net.configure_indexing('padding')
        optimizer = torch.optim.AdamW(net.parameters(), lr=3e-6)
        rng = random.Random(863)
        # The frozen worker injects the ordered hooks into Resident and
        # Policy. In an ordinary checkout exercise the stock epoch path.
        ordered = Ordered(args, cache, True) if hasattr(cache, 'ordered_peaks') else None

        def run():
            inputs = (net, optimizer, seqs, args, rng)
            if ordered:
                return ordered.run(epoch, *inputs, rl=True, resident=cache)
            return epoch(*inputs, rl=True, resident=cache)

        previous = torch.are_deterministic_algorithms_enabled()
        warn = torch.is_deterministic_algorithms_warn_only_enabled()
        try:
            torch.use_deterministic_algorithms(True)
            with prefill(False):
                a = run()
                with tiling.second_pass(cache, True) as proof:
                    b = run()
        finally:
            torch.use_deterministic_algorithms(previous, warn_only=warn)
        self.assertEqual([a['padding'][k]['live'] for k in ('steps', 'board', 'actions')],
                         [b['padding'][k]['live'] for k in ('steps', 'board', 'actions')])
        self.assertEqual(a['choices'], b['choices'])
        tiling.verify(proof, True, a['steps'])
        self.assertEqual((proof['observations'], proof['blocks'], proof['moved']), (52, 5, 3))
        if ordered:
            report = ordered.finish()
            tiling.verify(proof, True, report['observations'])
            self.assertEqual([p['backward'] for p in report['passes']], [1, 1])
        self.assertEqual(optimizer.state[net.queries]['step'].item(), 2)


if __name__ == '__main__':
    unittest.main()
