"""Voluntary-only actor bounds, matched first update and exact recovery."""
from contextlib import redirect_stderr
from io import StringIO
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
import native_trial
import test_native_resume as fixture
from learning import Sequence
from robust_actor import bound_actor


def sequence(seat, values, forced=()):
    rows = [[0, 1 if i in forced else 2, 0, 0, seat] for i in range(len(values))]
    return Sequence(rows, 1 - 2*seat, returns=np.arange(len(values), dtype=np.float32),
                    advantages=np.array(values, dtype=np.float32))


class BoundTests(unittest.TestCase):
    def test_l1_per_seat_across_deals_only_for_choices(self):
        # Seat order may change in replay recovery. No individual deal has
        # the right denominator, and the forced rows would dominate it.
        a = sequence(1, [-.125, -.75, 1.7], [2])
        b = sequence(0, [1., -1.5, -.125], [1])
        c = sequence(0, [.25, 0])
        d = sequence(1, [-.25, .125])
        batch = [a, b, c, d]
        targets = [s.returns.copy() for s in batch]
        stats = bound_actor(batch)
        corp, runner = 1.375 / .625, 1.25 / .75
        for seq, expected, target in zip(batch, (
                [-.125*runner, -.25*runner, 1.7], [.25*corp, -1.5, -.125*corp],
                [.25*corp, 0], [-.25*runner, .125*runner]), targets, strict=True):
            np.testing.assert_array_equal(seq.advantages, np.array(expected, dtype=np.float32))
            np.testing.assert_array_equal(seq.returns, target)
        for name, scale in (('corp', corp), ('runner', runner)):
            r = stats[name]
            self.assertEqual((r['decisions'], r['clipped'], r['fraction'], r['sign_changes']), (4, 1, .25, 0))
            self.assertEqual(r['scale'], scale)
            self.assertAlmostEqual(r['actor_l1'], r['standard_l1'], places=6)
            self.assertLess(r['actor_rms'], r['standard_rms'])
        json.dumps(stats, allow_nan=False)

    def test_zero_and_forced_only_seats_do_not_invent_credit(self):
        a, b = sequence(0, [0.]), sequence(1, [-1., .5], [0, 1])
        stats = bound_actor([a, b])
        self.assertEqual(stats['corp']['actor_rms'], 0.)
        self.assertIsNone(stats['runner']['actor_rms'])
        self.assertEqual(stats['runner']['decisions'], 0)
        for r in stats.values():
            self.assertEqual((r['scale'], r['actor_l1'], r['clipped']), (1., 0., 0))
        np.testing.assert_array_equal(b.advantages, [-1., .5])
        json.dumps(stats, allow_nan=False)

    def test_invalid_credit_fails_before_clipping(self):
        a, b = sequence(0, [.5, -.125]), sequence(1, [np.inf])
        for bad in (b, sequence(0, [.1]), sequence(2, [.1])):
            with self.assertRaises(ValueError):
                bound_actor([a, bad])
        np.testing.assert_array_equal(a.advantages, [.5, -.125])


class UpdateTests(unittest.TestCase):
    setUp = fixture.NativeResumeTest.setUp
    args = fixture.NativeResumeTest.args
    play = fixture.NativeResumeTest.play
    simulate = fixture.NativeResumeTest.simulate
    assert_identical = fixture.NativeResumeTest.assert_identical

    def arm(self, name, *options):
        args = self.args(name, '--resumable', *options)
        with args.output.with_suffix('.log').open('w') as stream:
            with patch.object(native, 'print', create=True,
                              side_effect=lambda s, **kw: print(s, file=stream)):
                self.simulate(args)
        return args.output

    def test_accepted_inputs_and_resume_lock_with_real_ppo(self):
        control = self.arm('base')
        robust = self.arm('bounded', '--robust-actor')
        native_trial.check_prefix(robust, control, 1, identical_updates=False, standard_credit=True)
        with self.assertRaisesRegex(ValueError, 'PPO input'):
            native_trial.check_prefix(robust, control, 1, identical_updates=False)
        for folder in (control, robust):
            row = next(r for r in native_trial.records(folder) if 'iteration' in r)
            state = torch.load(folder / '0000.pt', map_location='cpu', weights_only=True)
            meta = state['metadata']
            for record in (json.loads((folder / 'args.json').read_bytes()), meta, meta['resume']['config']):
                if folder == robust:
                    self.assertIs(record['robust_actor'], True)
                else:
                    self.assertNotIn('robust_actor', record)
            self.assertEqual(meta['resume']['audit']['behavior_sha256'], row['behavior_sha256'])
            if folder == robust:
                self.assertEqual(sum(r['decisions'] for r in row['robust_actor'].values()), row['decisions'])
                self.assertTrue(all(r['clipped'] for r in row['robust_actor'].values()))
            else:
                self.assertNotIn('baseline_behavior_sha256', row)
                self.assertNotIn('robust_actor', row)

        def resume(folder, *flags):
            path = folder / '0000.pt'
            return self.args('restart', '--resume', path, '--resume-sha256', fixture.digest(path), *flags)

        for invalid in (resume(control, '--robust-actor'), resume(robust)):
            with self.assertRaisesRegex(ValueError, 'Changed recipe'):
                self.simulate(invalid)
        resumed = resume(robust, '--robust-actor')
        self.simulate(resumed)
        self.assert_identical(*(torch.load(d / '0002.pt', map_location='cpu', weights_only=True)
                                for d in (robust, resumed.output)))

    def test_incompatible_credit_and_unaudited_paths_rejected(self):
        for flags in (['--pump-gae'], ['--uncertainty-gae'], ['--epochs', '0'], ['--audit-workers', '0']):
            with self.assertRaises(SystemExit), redirect_stderr(StringIO()):
                self.args('invalid', '--robust-actor', *flags)
        args = self.args('invalid', '--robust-actor')
        args.audit_workers = 0
        with self.assertRaisesRegex(ValueError, 'audited'):
            native.run(args)


if __name__ == '__main__':
    unittest.main()
