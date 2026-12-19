"""CPU checks for the E465 credit transform and its native receipt."""
from hashlib import sha256
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import actor_mix as mix
import actor_mix_probe as probe
import native
import queue_mix

FROZEN = HERE.parents[1]/'.neural/pilot-e455-xa/full/.neural/bounded-ab-source/bench/neural/native.py'


def inputs():
    def seat(side, result, *steps):
        return [(np.array([1, n, 0, result if i == len(steps)-1 else 0, side], '<i2'),
                 -.6 if n > 1 else 0., v, np.array([side, i], '<f4'))
                for i, (n, v) in enumerate(steps)]
    # First Runner decision has slightly negative ordinary credit despite
    # winning. Its three forced prompts must not advance the actor clock.
    trajectories = [seat(0, -1, (2, .1)),
                    seat(1, 1, (1, .8), (3, .63), (1, -.2), (2, -.9), (1, -.1)),
                    seat(1, -1, (1, .5)), seat(0, 1, (1, .5), (2, .4))]
    return [dict(winner='runner'), dict(winner='corp')], trajectories, 2, False, None


def receipt(behavior, decisions, info):
    return dict(info, teacher_free=True, games=2, decisions=decisions, behavior_sha256=behavior.hexdigest())


class ActorMixTests(unittest.TestCase):
    def test_probe_parity_with_forced_rows_and_control(self):
        self.assertEqual((mix.MASS, mix.GAIN), (probe.MASS, .905))
        probe_rows = [(np.array([.63, -.9]), 1, np.ones(2))]*2
        expected = probe.sample(probe_rows).mix(probe.MASS, .905)[:2]
        evidence = []
        for enabled in (False, True):
            sequences, _, _, _, _, _ = native._prepare_credit(*inputs())
            old = [s.advantages.copy() for s in sequences]
            targets = [s.returns.copy() for s in sequences]
            original, info = mix.adjust(sequences, 2, enabled)
            self.assertIs(info.pop('enabled'), enabled)
            evidence.append(info)
            for seq, baseline, a, y in zip(sequences, original, old, targets, strict=True):
                np.testing.assert_array_equal(seq.returns, y)
                np.testing.assert_array_equal(baseline, a)
                if enabled and seq is sequences[1]:
                    self.assertFalse(np.shares_memory(seq.advantages, baseline))
                    a[[1, 3]] = expected
                np.testing.assert_array_equal(seq.advantages, a)
            self.assertEqual(info['runner_rows'], 6)
            self.assertEqual((info['active_games'], info['voluntary'], info['changed'], info['flips']),
                             (1, 2, 2, 1))
            self.assertAlmostEqual(info['base_squared'], .01**2 + 1.9**2, places=6)
            self.assertAlmostEqual(info['mixed_squared'], expected @ expected)
        self.assertEqual(*evidence)

    @unittest.skipUnless(FROZEN.is_file(), 'Optional local E428 source from the E455 pilot')
    def test_pinned_injection_hashes_original_and_actual_inputs(self):
        raw = FROZEN.read_bytes()
        injected = mix.inject(raw)
        self.assertEqual(sha256(injected).hexdigest(), queue_mix.SCRIPTS['native.py'])
        self.assertEqual(sha256((HERE/'actor_mix.py').read_bytes().replace(b'\r\n', b'\n')).hexdigest(),
                         queue_mix.SCRIPTS['actor_mix.py'])

        def prepare(source):
            # Execute only the pinned credit function, never the worker CLI.
            start = source.index(b'def _prepare_credit(')
            end = source.index(b'def _check_robust_actor(', start)
            namespace = vars(native).copy()
            exec(compile(source[start:end], 'native.py', 'exec'), namespace)
            return namespace['_prepare_credit']

        frozen, treatment = prepare(raw), prepare(injected)
        data = inputs()
        _, _, raw_rollout, raw_behavior, _, _ = frozen(*data)
        with self.assertRaisesRegex(ValueError, 'Missing arm'):
            treatment(*data)
        for enabled in (True, False):
            with patch.object(mix, 'ENABLED', enabled):
                seqs, _, rollout, behavior, decisions, info = treatment(*data)
                with self.assertRaisesRegex(ValueError, 'unmodified'):
                    treatment(*data, gru_width=1)
            self.assertEqual(rollout.digest(), raw_rollout.digest())
            update = receipt(behavior, decisions, info)
            self.assertEqual(mix.check(update, enabled), raw_behavior.hexdigest())
            expected = sha256()
            for seq in seqs:
                expected.update(len(seq.rows).to_bytes(4, 'little'))
                for a in (*zip(*seq.behavior), seq.returns, seq.advantages):
                    expected.update(np.asarray(a, '<f4', order='C'))
            self.assertEqual(behavior.digest(), expected.digest())

    def test_incompatible_inputs_rejected(self):
        with self.assertRaisesRegex(ValueError, 'Changed E428'):
            mix.inject(b'unknown worker')
        for mode in (None, 'control', 0, 1, np.bool_(True)):
            with self.assertRaisesRegex(ValueError, 'Missing arm'):
                mix.adjust(native._prepare_credit(*inputs())[0], 2, mode)
        for key, value in [('value_weights', np.ones(5)), ('advantages', np.ones(5, dtype=float)),
                           ('advantages', np.full(5, np.nan, dtype=np.float32))]:
            sequences = native._prepare_credit(*inputs())[0]
            setattr(sequences[1], key, value)
            with self.assertRaisesRegex(ValueError, 'base trajectory'):
                mix.adjust(sequences, 2, True)
        sequences = native._prepare_credit(*inputs())[0]
        with self.assertRaisesRegex(ValueError, 'coverage'):
            mix.adjust(sequences[:3]+[sequences[2]], 2, False)
        sequences[1].rows[0][4] = 0
        with self.assertRaisesRegex(ValueError, 'Mixed seat'):
            mix.adjust(sequences, 2, True)

    def test_arm_and_resume_evidence(self):
        self.assertEqual(queue_mix.TREATMENT, {'mix-a': 1, 'mix-b': 0})
        seqs, _, _, digest, decisions, _ = native._prepare_credit(*inputs())
        _, info = mix.adjust(seqs, 2, False)
        control = receipt(digest, decisions, dict(actor_mix=info, baseline_behavior_sha256=digest.hexdigest()))
        self.assertEqual(mix.check(json.loads(json.dumps(control)), False), digest.hexdigest())
        for changes in [dict(teacher_free=False), dict(robust_actor={}), dict(decisions=1),
                        dict(behavior_sha256='1'*64), dict(baseline_behavior_sha256='x'*64)]:
            with self.assertRaises(ValueError):
                mix.check(control | changes, False)
        for changes in [dict(enabled=0), dict(gain=1), dict(mass=.1), dict(voluntary=True),
                        dict(changed=0), dict(flips=3), dict(mixed_squared=float('inf'))]:
            with self.assertRaises(ValueError):
                mix.check(control | dict(actor_mix=info | changes), False)
        with self.assertRaisesRegex(ValueError, 'digest'):
            mix.check(control | dict(actor_mix=info | dict(enabled=True)), True)
        with self.assertRaisesRegex(ValueError, 'treatment'):
            mix.check(control, True)


if __name__ == '__main__':
    unittest.main()
