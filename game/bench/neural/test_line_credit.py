"""Compare the packed actor intervention with the complete per-seat timeline."""
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fork_history
from fork_surrogate import target
import line_credit as line
from plan_features import main_menu
from test_unroll_memory import paired_histories


def reference(sequences, arm, learner, update):
    expected = np.concatenate([s.advantages for s in sequences])
    roots = later = following = terminals = offset = 0
    for i, s in enumerate(sequences):
        if i % 2:
            first = fork_history.target(learner, update, i//2)
            mains = [j for j, row in enumerate(s.rows)
                     if row[1] > 1 and row[6] >= first and main_menu(row[4:52])]
            if mains:
                k = mains[0]
                end = target(s, k)
                turn = int(s.rows[k][6])
                active = [j for j in mains if s.rows[j][6] < turn+2]
                terminals += int(len(active) == len(mains))
                roots += 1
                later += len(active)-1
                for j in active:
                    following += int(s.rows[j][6] > turn)
                    if arm == 'line' or (arm == 'opening' and j == k):
                        expected[offset+j] = end-s.behavior[j][1]
        offset += len(s.rows)
    return expected, dict(roots=roots, later=later, following=following, terminals=terminals)


class Credit(unittest.TestCase):
    def test_sampled_round_skip_forced_reaction_early_terminal_and_boundaries(self):
        seen = set()
        for update in range(32):
            seen.add(fork_history.target(2089, update, 0))
            proofs = []
            for arm in line.ARMS:
                cache = paired_histories(False)
                # Distinguish each forecast from its predecessor and the result.
                runner = cache.sequences[1]
                for j, (logp, _, memory) in enumerate(runner.behavior):
                    runner.behavior[j] = (logp, j/100, memory)
                before = cache.targets.clone()
                expected, counts = reference(cache.sequences, arm, 2089, update)
                proof = line.labels(cache, arm, 2089, update)
                proofs.append(proof)
                self.assertEqual(counts, {k: proof[k] for k in counts})
                self.assertEqual(proof['applied_sha256'], proof[arm+'_sha256'])
                np.testing.assert_array_equal(cache.targets[:, 3].numpy(), expected)
                self.assertTrue(torch.equal(cache.targets[:, :3], before[:, :3]))
                if arm == 'ordinary':
                    self.assertTrue(torch.equal(cache.targets, before))
                else:
                    with self.assertRaisesRegex(ValueError, 'repeated'):
                        line.labels(cache, arm, 2089, update)
            for name in line.ARMS:
                self.assertEqual(len({p[name+'_sha256'] for p in proofs}), 1)
        self.assertEqual(seen, set(range(2, 8)))

    def test_no_root_cannot_borrow_from_next_game(self):
        cache = paired_histories(True)
        expected, counts = reference(cache.sequences, 'line', 2113, 7)
        proof = line.labels(cache, 'line', 2113, 7)
        self.assertEqual(counts['roots'], 4)
        self.assertEqual(proof['roots'], 4)
        np.testing.assert_array_equal(cache.targets[:, 3], expected)
        cache = paired_histories(False)
        cache.states[:, 24] = 1
        before = cache.targets.clone()
        proof = line.labels(cache, 'line', 2113, 7)
        self.assertEqual(proof['roots'], 0)
        self.assertTrue(torch.equal(cache.targets, before))

    def test_invalid_forecast_order_seat_and_assignment_fail_before_mutation(self):
        for error in ('forecast', 'order', 'seat', 'arm'):
            cache = paired_histories(False)
            before = cache.targets.clone()
            if error == 'forecast':
                cache.sequences[-1].behavior[0] = (0., float('nan'), None)
            elif error == 'order':
                cache.states[3+67, 2] = 1
            elif error == 'seat':
                cache.sequences[0].result = 1
            with self.assertRaises(ValueError):
                line.labels(cache, 'wrong' if error == 'arm' else 'line', 2113, 7)
            self.assertTrue(torch.equal(before, cache.targets))


if __name__ == '__main__':
    unittest.main()
