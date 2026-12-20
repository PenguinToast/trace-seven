"""Two-step GAE on complete native histories, before PPO batching."""
import copy
from hashlib import sha256
import json
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
from learning import credit
from test_actor_mix import receipt
from test_second_value import games, histories
from two_step_credit import adjust, check


class TwoStepTests(unittest.TestCase):
    def test_two_steps_then_geometric_bootstrap_with_forced_rows_and_both_seat_orders(self):
        inputs = games()
        frozen = copy.deepcopy(inputs)
        base, _, raw, old, n, _ = native._prepare_credit(*inputs)
        seqs, _, rollout, actual, choices, info = native._prepare_credit(*inputs, two_step=True)
        self.assertEqual(raw.digest(), rollout.digest())
        self.assertEqual(choices, n)
        self.assertEqual(check(receipt(actual, choices, info)), old.hexdigest())
        self.assertNotEqual(old.digest(), actual.digest())
        # Expand the return independently at each Corp decision, including
        # one with logged action probability one but a nontrivial legal menu.
        np.testing.assert_array_equal(seqs[0].advantages[[1, 2, 4, 5, 6]], np.array([
            .2*.25 + .16*.375 + .128*.125 - .512 - .5,
            .2*.375 + .16*.125 - .64 + .75,
            .2*.125 - .8 - .25, -1-.375, -1-.125], dtype=np.float32))
        # Runner's penultimate voluntary action now targets the true
        # result. Its ordinary .8 credit was negative despite winning.
        self.assertLess(base[1].advantages[1], 0.)
        self.assertAlmostEqual(seqs[1].advantages[1], 1.-.63)
        self.assertEqual(seqs[1].advantages[3], base[1].advantages[3])
        np.testing.assert_array_equal(seqs[2].advantages, base[2].advantages)  # forced throughout
        np.testing.assert_array_equal(seqs[3].advantages, base[3].advantages)  # one decision
        digest = sha256()
        for prior, after in zip(base, seqs, strict=True):
            forced = np.array([row[1] == 1 for row in prior.rows])
            self.assertEqual(after.advantages[forced].tobytes(), prior.advantages[forced].tobytes())
            self.assertEqual(after.returns.tobytes(), prior.returns.tobytes())
            digest.update(len(after.rows).to_bytes(4, 'little'))
            for x in (*zip(*after.behavior, strict=True), after.returns, after.advantages):
                digest.update(np.asarray(x, dtype='<f4', order='C'))
        self.assertEqual(digest.digest(), actual.digest())
        np.testing.assert_equal(inputs, frozen)
        evidence = info['two_step_credit']
        self.assertEqual(evidence['corp']['voluntary'], 6)
        self.assertEqual(evidence['corp']['changed'], 4)
        self.assertEqual(evidence['runner']['active_games'], 1)
        self.assertEqual(evidence['runner']['flips'], 1)
        self.assertAlmostEqual(evidence['runner']['delta_squared'], (.2*1.9)**2)

    def test_runner_only_preserves_every_corp_byte_in_both_seat_orders(self):
        normal, _, raw, old, n, _ = native._prepare_credit(*games())
        both = native._prepare_credit(*games(), two_step=True)[0]
        runner, _, rollout, actual, choices, info = native._prepare_credit(*games(), two_step='runner')
        self.assertEqual((rollout.digest(), choices), (raw.digest(), n))
        update = receipt(actual, choices, info)
        self.assertEqual(check(update, runner_only=True), old.hexdigest())
        self.assertNotEqual(actual.digest(), old.digest())
        for s, before, after in zip(runner, normal, both, strict=True):
            expected = after if s.rows[0][4] == 1 else before
            self.assertEqual(s.advantages.tobytes(), expected.advantages.tobytes())
            self.assertEqual(s.returns.tobytes(), before.returns.tobytes())
        with self.assertRaises(ValueError):
            check(update)
        # A both-seat run relabeled as Runner-only must still fail.
        _, _, _, logits, count, data = native._prepare_credit(*games(), two_step=True)
        data['two_step_credit']['scope'] = 'runner'
        with self.assertRaisesRegex(ValueError, 'Corp actor'):
            check(receipt(logits, count, data), runner_only=True)
        with self.assertRaisesRegex(ValueError, 'scope'):
            native._prepare_credit(*games(), two_step='typo')

    def test_replacing_speculative_trajectories_always_recomputes_complete_credit(self):
        inputs = games()
        discarded = native._prepare_credit(*inputs, two_step=True)
        self.assertEqual(discarded[0][0].result, -1)
        # A repair can replace a complete pair, including its winner.
        results, trajectories = inputs[:2]
        results[0]['winner'] = 'corp'
        for seat in trajectories[:2]:
            seat[-1][0][3] *= -1
        final = native._prepare_credit(*inputs, two_step=True)
        self.assertEqual(final[0][0].result, 1)
        self.assertNotEqual(discarded[3].digest(), final[3].digest())
        self.assertAlmostEqual(final[0][0].advantages[5], 1.-.375)
        self.assertAlmostEqual(final[0][1].advantages[1], -1.-.63)
        for j in (2, 3):
            np.testing.assert_array_equal(discarded[0][j].advantages, final[0][j].advantages)

    def test_wrong_trace_or_incomplete_pair_does_not_mutate_any_seat(self):
        for actor, value in ((.865, .95), (.8, .98)):
            seqs = histories()
            credit(seqs[0], actor, value)
            with self.assertRaisesRegex(ValueError, 'ordinary'):
                adjust(seqs, 2, results=games()[0])
        seqs = histories()
        orig = [s.advantages for s in seqs]
        results = games()[0]
        results[-1]['i'] = 0
        with self.assertRaisesRegex(ValueError, 'order'):
            adjust(seqs, 2, results=results)
        self.assertTrue(all(s.advantages is a for s, a in zip(seqs, orig, strict=True)))
        with self.assertRaisesRegex(ValueError, 'pair'):
            adjust([seqs[0], seqs[3], seqs[2], seqs[1]], 2, results=games()[0])
        with self.assertRaises(ValueError):
            native._prepare_credit(*games(), two_step=True, robust=True)

    def test_receipt_rejects_missing_or_unapplied_credit(self):
        _, _, _, actual, count, info = native._prepare_credit(*games(), two_step=True)
        update = json.loads(json.dumps(receipt(actual, count, info), allow_nan=False))
        ordinary = check(update)
        for key, value in [('behavior_sha256', ordinary), ('teacher_free', False), ('decisions', count-1),
                           ('robust_actor', {}), ('baseline_behavior_sha256', '')]:
            with self.assertRaises(ValueError):
                check(dict(update, **{key: value}))
        corp = update['two_step_credit']['corp']
        for key, value in [('changed', corp['voluntary']), ('flips', corp['changed']+1),
                           ('delta_squared', 0.), ('shifted_sha256', corp['base_sha256'])]:
            bad = copy.deepcopy(update)
            bad['two_step_credit']['corp'][key] = value
            with self.assertRaises(ValueError):
                check(bad)


if __name__ == '__main__':
    unittest.main()
