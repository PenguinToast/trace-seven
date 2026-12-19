"""E548 CPU checks against ordinary native PPO and the independent E531 screen."""
from hashlib import sha256
import json
from pathlib import Path
import random
import sys
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bootstrap_alignment as screen
from learning import credit
import native
import second_value as second
from test_actor_mix import FROZEN, inputs, receipt


def games():
    results, trajectories, *args = inputs()
    # The Runner has three intervening forced prompts, then a separate
    # all-forced second game. Give Corp a longer, mixed voluntary history.
    rows = [(1, .125), (3, .5), (2, -.75), (1, .875), (2, .25), (4, .375), (2, .125), (1, -.5)]
    trajectories[0] = [(np.array([1, n, n-1, -1 if i == len(rows)-1 else 0, 0], '<i2'),
                        0. if n == 1 or i == 2 else -.7, v, np.array([0, i], '<f4'))
                       for i, (n, v) in enumerate(rows)]
    return results, trajectories, *args


def histories():
    return native._prepare_credit(*games())[0]


def expected(seq):
    """E531's independent voluntary-only chronology and credit projection."""
    rows = np.zeros((len(seq.rows), len(screen.FIELDS)))
    rows[:, 1] = seq.rows[0][4]
    rows[:, 2] = [r[1] for r in seq.rows]
    rows[:, 4] = seq.result
    rows[:, 5] = [s[1] for s in seq.behavior]
    rows[:, 8] = .001  # Undo the screen's factor of 1,000.
    use = rows[:, 2] > 1
    result = seq.advantages.copy()
    if use.any():
        projected = screen.credit(screen.series(rows, seq.rows[0][4]))
        np.testing.assert_array_equal(result[use], projected['current'].astype(np.float32))
        result[use] = projected['shifted']
    return result


class SecondValue(unittest.TestCase):
    def test_both_seats_match_screen_and_measure_identical_alternative(self):
        evidence = []
        for enabled in (False, True):
            seqs = histories()
            before = [s.advantages for s in seqs]
            targets = [s.returns.tobytes() for s in seqs]
            frozen = [s.advantages.tobytes() for s in seqs]
            shifted = [expected(s) for s in seqs]
            rng = random.getstate(), np.random.get_state(), torch.get_rng_state()
            original, info = second.adjust(seqs, 2, enabled)
            self.assertEqual(random.getstate(), rng[0])
            np.testing.assert_equal(np.random.get_state(), rng[1])
            self.assertTrue(torch.equal(torch.get_rng_state(), rng[2]))
            self.assertIs(info.pop('enabled'), enabled)
            evidence.append(info)
            for i, seq in enumerate(seqs):
                self.assertIs(before[i], original[i])
                self.assertEqual(original[i].tobytes(), frozen[i])
                self.assertEqual(seq.returns.tobytes(), targets[i])
                if not enabled:
                    self.assertIs(original[i], seq.advantages)
                actual = seq.advantages.tobytes()
                self.assertEqual(actual, shifted[i].tobytes() if enabled else frozen[i])
            corp, runner = info['corp'], info['runner']
            self.assertEqual((corp['rows'], corp['voluntary'], corp['terminal'], corp['changed']), (10, 6, 3, 4))
            self.assertEqual((runner['rows'], runner['voluntary'], runner['terminal'], runner['changed']), (6, 2, 2, 1))
            self.assertEqual((runner['flips'], runner['active_games']), (1, 1))
            self.assertAlmostEqual(runner['delta_squared'], (.2*(1+.9))**2, places=6)
            # The final ordinary step remains z-v0 in each game. No
            # newly shifted term is propagated back through the recursion.
            self.assertAlmostEqual(shifted[0][1], .36*.25 + .128*.375 + .1024*.125 - .4096 - .5, places=6)
            self.assertAlmostEqual(shifted[1][1], 1-.63, places=6)
            self.assertEqual(shifted[1][3], before[1][3])
        self.assertEqual(*evidence)

    def test_first_term_is_local_to_one_game_even_with_near_certain_samples(self):
        reference, changed = histories(), histories()
        # Both are mandatory rows. Change the terminal forced estimate
        # and an interleaved one. Keep a voluntary move with logp zero.
        for i in (3, 7):
            changed[0].behavior[i] = (0., -.875, None)
        credit(changed[0], .8, .95)
        changed[1].behavior[1] = (-.5, -.125, None)
        credit(changed[1], .8, .95)
        changed[3].behavior[-1] = (0., -.75, None)
        credit(changed[3], .8, .95)
        for seqs in (reference, changed):
            second.adjust(seqs, 2, True)
        np.testing.assert_array_equal(reference[0].advantages[[1, 2, 4, 5, 6]],
                                      changed[0].advantages[[1, 2, 4, 5, 6]])
        self.assertNotEqual(reference[1].advantages[1], changed[1].advantages[1])

    def test_wrong_credit_or_late_bad_game_cannot_change_earlier_rows(self):
        for rates in ((.865, .95), (.8, .98)):
            seqs = histories()
            credit(seqs[1], *rates)
            with self.assertRaisesRegex(ValueError, 'ordinary'):
                second.adjust(seqs, 2, True)
        for field, bad in ((1, 0), (2, 1), (2, -1), (3, -1), (4, 1)):
            seqs = histories()
            before = [s.advantages for s in seqs]
            seqs[-1].rows[0][field] = bad
            with self.assertRaisesRegex(ValueError, 'seat|action|game'):
                second.adjust(seqs, 2, True)
            self.assertTrue(all(a is s.advantages for a, s in zip(before, seqs, strict=True)))
        seqs = histories()
        with self.assertRaisesRegex(ValueError, 'pair'):
            second.adjust([seqs[0], seqs[2], seqs[1], seqs[3]], 2, True)
        with self.assertRaisesRegex(ValueError, 'order'):
            second.adjust(seqs, 2, True, results=list(reversed(games()[0])))
        seqs[2].advantages[0] += .125  # forced-only game
        with self.assertRaisesRegex(ValueError, 'ordinary'):
            second.adjust(seqs, 2, False)
        for arm in (None, 1, 'false', np.bool_(True)):
            with self.assertRaisesRegex(ValueError, 'Missing arm'):
                second.adjust(histories(), 2, arm)
        with self.assertRaisesRegex(ValueError, 'Changed E428'):
            second.inject(b'not a pinned native learner')

    @unittest.skipUnless(FROZEN.is_file(), 'Optional local E428 source from the E455 pilot')
    def test_in_memory_e428_injection_keeps_original_rollout_and_both_ppo_digests(self):
        raw = FROZEN.read_bytes()
        injected = second.inject(raw)

        def helper(source):
            # Only the credit helper of the locally authenticated E428 package.
            code = source[source.index(b'def _prepare_credit('):source.index(b'def _check_robust_actor(')]
            namespace = vars(native).copy()
            exec(compile(code, 'native.py', 'exec'), namespace)
            return namespace['_prepare_credit']

        _, _, rollout, baseline, _, _ = helper(raw)(*games())
        run = helper(injected)
        with self.assertRaisesRegex(ValueError, 'Missing arm'):
            run(*games())
        for enabled in (False, True):
            with patch.object(second, 'ENABLED', enabled):
                seqs, _, actual, behavior, decisions, info = run(*games())
                with self.assertRaisesRegex(ValueError, 'unmodified'):
                    run(*games(), gru_width=1)
            self.assertEqual(actual.digest(), rollout.digest())
            update = json.loads(json.dumps(receipt(behavior, decisions, info)))
            self.assertEqual(second.check(update, enabled), baseline.hexdigest())
            self.assertEqual(behavior.digest() != baseline.digest(), enabled)
            reconstructed = sha256()
            for seq in seqs:
                reconstructed.update(len(seq.rows).to_bytes(4, 'little'))
                for array in (*zip(*seq.behavior), seq.returns, seq.advantages):
                    reconstructed.update(np.asarray(array, '<f4', order='C'))
            self.assertEqual(behavior.digest(), reconstructed.digest())

    def test_zero_shift_is_valid_and_receipts_reject_changed_coverage_or_treatment(self):
        source = inputs()
        runner = source[1][1]
        row, logp, _, hidden = runner[3]
        runner[3] = row, logp, 1., hidden  # v1 = v2 = terminal result
        seqs, _, _, behavior, decisions, _ = native._prepare_credit(*source)
        _, info = second.adjust(seqs, 2, True)
        row = receipt(behavior, decisions, dict(second_value=info, baseline_behavior_sha256=behavior.hexdigest()))
        self.assertEqual(second.check(row, True), behavior.hexdigest())
        for change in (dict(teacher_free=False), dict(runner_trace={}), dict(decisions=1),
                       dict(behavior_sha256='1'*64), dict(baseline_behavior_sha256=None)):
            with self.assertRaises(ValueError):
                second.check(row | change, True)
        for change in (dict(enabled=False), dict(mass=.21), dict(runner=None), dict(games=True)):
            with self.assertRaises(ValueError):
                second.check(row | dict(second_value=info | change), True)
        for change in (dict(flips=1), dict(active_games=0), dict(rows=True), dict(terminal=0),
                       dict(delta_squared=float('nan')), dict(shifted_sha256='1'*64)):
            with self.assertRaises(ValueError):
                second.check(row | dict(second_value=info | dict(corp=info['corp'] | change)), True)


if __name__ == '__main__':
    unittest.main()
