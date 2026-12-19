"""E513 CPU checks against the independent screen and E428 credit hook."""
from hashlib import sha256
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import credit
import native
from response_clock import Game, actor
import runner_trace as trace
from test_actor_mix import FROZEN, inputs, receipt


def histories():
    return native._prepare_credit(*inputs())[0]


class RunnerTrace(unittest.TestCase):
    def test_both_arms_measure_same_trace_only_enabled_runner_uses_it(self):
        self.assertIsNone(trace.ENABLED)
        self.assertEqual((trace.RATE, trace.GAIN), (.865, .847))
        # Three forced prompts surround two choices. The second game
        # includes a Runner history with no voluntary choice at all.
        game = Game(np.array([.63, -.9]), 1, np.ones(2), np.array([1, 0]), np.array([False, False]))
        expected = actor(game, (.865, .865), .847)
        evidence = []
        for enabled in (False, True):
            seqs = histories()
            before = [s.advantages.copy() for s in seqs]
            targets = [s.returns.copy() for s in seqs]
            original, info = trace.adjust(seqs, 2, enabled)
            self.assertIs(info.pop('enabled'), enabled)
            evidence.append(info)
            self.assertEqual((info['runner_rows'], info['voluntary'], info['active_games']), (6, 2, 1))
            self.assertEqual((info['changed'], info['flips']), (2, 1))
            self.assertAlmostEqual(info['base_squared'], .01**2 + 1.9**2, places=6)
            self.assertAlmostEqual(info['trace_squared'], expected.astype(float) @ expected)
            for s, old, initial, y in zip(seqs, original, before, targets, strict=True):
                np.testing.assert_array_equal(initial, old)
                np.testing.assert_array_equal(s.returns, y)
                if enabled and s is seqs[1]:
                    self.assertFalse(np.shares_memory(s.advantages, old))
                    initial[[1, 3]] = expected
                np.testing.assert_array_equal(s.advantages, initial)
        self.assertEqual(*evidence)

    def test_reject_wrong_actor_or_critic_before_any_mutation(self):
        for side, actor_rate, critic_rate in [(1, .865, .95), (1, .8, .98), (3, .7, .95)]:
            seqs = histories()
            credit(seqs[side], actor_rate, critic_rate)
            initial = [s.advantages for s in seqs]
            with self.assertRaisesRegex(ValueError, 'ordinary'):
                trace.adjust(seqs, 2, True)
            self.assertTrue(all(s.advantages is a for s, a in zip(seqs, initial)))
        seqs = histories()
        seqs[1].advantages[0] += .1  # Only a forced prompt differs.
        with self.assertRaisesRegex(ValueError, 'ordinary'):
            trace.adjust(seqs, 2, False)

    def test_require_complete_opposite_seats_and_explicit_arm(self):
        with self.assertRaisesRegex(ValueError, 'Changed E428'):
            trace.inject(b'unrelated')
        for flag in (None, 'control', 0, 1, np.bool_(True)):
            with self.assertRaisesRegex(ValueError, 'Missing arm'):
                trace.adjust(histories(), 2, flag)
        seqs = histories()
        with self.assertRaisesRegex(ValueError, 'coverage'):
            trace.adjust([seqs[0], seqs[3], seqs[1], seqs[2]], 2, True)
        seqs[1].rows[0][4] = 0
        with self.assertRaisesRegex(ValueError, 'Mixed seat'):
            trace.adjust(seqs, 2, False)

    @unittest.skipUnless(FROZEN.is_file(), 'Optional local E428 source from the E455 pilot')
    def test_injection_preserves_rollout_and_binds_both_actor_inputs(self):
        raw = FROZEN.read_bytes()
        injected = trace.inject(raw)

        def prepare(source):
            # Execute only the credit helper from the authenticated source.
            code = source[source.index(b'def _prepare_credit('):source.index(b'def _check_robust_actor(')]
            namespace = vars(native).copy()
            exec(compile(code, 'native.py', 'exec'), namespace)
            return namespace['_prepare_credit']

        _, _, rollout, baseline, _, _ = prepare(raw)(*inputs())
        run = prepare(injected)
        with self.assertRaisesRegex(ValueError, 'Missing arm'):
            run(*inputs())
        for enabled in (True, False):
            with patch.object(trace, 'ENABLED', enabled):
                seqs, _, actual, behavior, decisions, info = run(*inputs())
                with self.assertRaisesRegex(ValueError, 'unmodified'):
                    run(*inputs(), gru_width=1)
            self.assertEqual(actual.digest(), rollout.digest())
            update = receipt(behavior, decisions, info)
            self.assertEqual(trace.check(update, enabled), baseline.hexdigest())
            expected = sha256()
            for seq in seqs:
                expected.update(len(seq.rows).to_bytes(4, 'little'))
                for array in (*zip(*seq.behavior), seq.returns, seq.advantages):
                    expected.update(np.asarray(array, '<f4', order='C'))
            self.assertEqual(behavior.digest(), expected.digest())

    def test_receipts_bind_resume_to_treatment_and_actual_coverage(self):
        seqs, _, _, digest, decisions, _ = native._prepare_credit(*inputs())
        _, info = trace.adjust(seqs, 2, False)
        row = receipt(digest, decisions, dict(runner_trace=info, baseline_behavior_sha256=digest.hexdigest()))
        self.assertEqual(trace.check(json.loads(json.dumps(row)), False), digest.hexdigest())
        for changes in [dict(teacher_free=False), dict(actor_mix={}), dict(decisions=1),
                        dict(behavior_sha256='1'*64), dict(baseline_behavior_sha256='x'*64)]:
            with self.assertRaises(ValueError):
                trace.check(row | changes, False)
        for changes in [dict(enabled=0), dict(gain=.905), dict(rate=.8), dict(voluntary=True),
                        dict(changed=0), dict(flips=3), dict(trace_squared=float('inf'))]:
            with self.assertRaises(ValueError):
                trace.check(row | dict(runner_trace=info | changes), False)
        with self.assertRaisesRegex(ValueError, 'digest'):
            trace.check(row | dict(runner_trace=info | dict(enabled=True)), True)


if __name__ == '__main__':
    unittest.main()
