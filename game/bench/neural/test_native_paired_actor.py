"""Exercise post-audit credit with mixed prompt order and a subset-local replay."""
from contextlib import contextmanager, redirect_stdout, redirect_stderr
from io import BytesIO, StringIO
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
import paired_actor
import test_native_resume as fixture
from test_belief_loss import SPEC, seat


ORDER = (0, 0, 1, 0, 1, 1, 1, 0, 0, 1)


@contextmanager
def simulator(self, command, config, jobs, pool):
    # Retire the second deal. Its TS replay has local ID 0 but global
    # index 1, starts with the Runner, and has two consecutive Corp rows
    # after a forced Runner prompt. Three skipped passes supply no rows.
    n = len(jobs)
    magic = native.POLICY_MAGIC + 29 + 2*self.shadow
    frames = BytesIO()
    seats = [[iter(seat(side, False).rows) for side in (0, 1)] for _ in jobs]
    for side in ORDER:
        data = bytearray()
        for i, job in enumerate(jobs):
            row = next(seats[i][side ^ job['index']])
            row[2] = -1
            data.extend(native.ROW.pack(i, len(row)))
            data.extend(row.tobytes())
        frames.write(native.HEADER.pack(magic, len(data), n, 0) + data)
    ends = b''.join(native.END.pack(i, 2 if i and self.shadow else 0, 13) + (3).to_bytes(4, 'little')
                    for i in range(n))
    frames.write(native.HEADER.pack(magic, len(ends), 0, n) + ends)
    frames.seek(0)
    driver = native.Driver(SimpleNamespace(stdout=frames, stdin=BytesIO()), jobs, n, True,
                           shadow=self.shadow, audit=self.reference, live_ice=True, subroutines=True,
                           captions=True, run_history=True, access_links=True, current_links=True)
    yield driver
    self.trace = driver.trace
    self.digests = [h.hexdigest() for h in driver.hashes]


class Paired(unittest.TestCase):
    setUp = fixture.NativeResumeTest.setUp
    assert_identical = fixture.NativeResumeTest.assert_identical

    def args(self, name, *extra):
        return fixture.NativeResumeTest.args(self, name, '--current-links', '--packed-rollout', *extra)

    def simulate(self, args, reject=False):
        log = StringIO()
        verified = []
        apply = paired_actor.adjust

        def audit(path, runtime, workers, results, trace, digests):
            if reject:
                raise ValueError('Rejected TS replay')
            self.assertEqual([r['winner'] for r in results], ['corp', 'corp'])
            self.assertEqual(list(map(len, trace)), [10, 10])
            verified.append((trace, digests))
            return [dict(deal=i, winner='corp', steps=13, passes=3, digest=d)
                    for i, d in enumerate(digests)]

        def adjust(seqs, paths, trace, digests, mode):
            self.assertEqual(verified.pop(), (trace, digests))
            self.assertEqual(mode, args.paired_actor)
            self.assertEqual([p.job for p in paths], [0, 0, 0, 0])
            for i, trajectory in enumerate(paths):
                side = i % 2
                order = [s ^ (i//2) for s in ORDER]
                expected = [order[:j].count(1-side) for j, s in enumerate(order) if s == side]
                self.assertEqual(trajectory.prior_counts, expected)
            return apply(seqs, paths, trace, digests, mode)

        with (patch.object(native, 'manual_schema', return_value=dict(SPEC, profile='manual-compact-9-pass')),
              patch.object(native.Manual, '__call__', simulator),
              patch.object(native, 'audit_games', side_effect=audit),
              patch.object(paired_actor, 'adjust', adjust), redirect_stdout(log)):
            native.run(args)
        if hasattr(args, 'paired_actor'):
            self.assertFalse(verified)
        return [json.loads(line) for line in log.getvalue().splitlines() if '"iteration"' in line]

    def test_control_is_ordinary_joint_changes_only_credit_and_restarts_exactly(self):
        ordinary = self.args('ordinary', '--resumable')
        self.assertFalse(hasattr(ordinary, 'paired_actor'))
        base = self.simulate(ordinary)
        control = self.args('control', '--resumable', '--paired-actor', 'control')
        plain = self.simulate(control)
        joint = self.args('joint', '--resumable', '--paired-actor', 'joint')
        changed = self.simulate(joint)
        for a, b in zip(base, plain, strict=True):
            self.assertEqual(b['paired_actor']['mode'], 'control')
            for name in ('corp', 'runner'):
                self.assertEqual(b['paired_actor'][name], dict(rows=10, decisions=8, prior=6, changed=0, flips=0))
            self.assertNotIn('baseline_behavior_sha256', b)
            for k in ('rollout_sha256', 'behavior_sha256', 'decisions'):
                self.assertEqual(a[k], b[k])
        self.assertEqual(changed[0]['paired_actor']['mode'], 'joint')
        self.assertEqual(changed[0]['paired_actor']['runner']['changed'], 8)
        self.assertEqual(base[0]['rollout_sha256'], changed[0]['rollout_sha256'])
        self.assertEqual(base[0]['behavior_sha256'], changed[0]['baseline_behavior_sha256'])
        self.assertNotEqual(base[0]['behavior_sha256'], changed[0]['behavior_sha256'])
        final = [torch.load(a.output / '0002.pt', weights_only=True) for a in (ordinary, control, joint)]
        for k in ('model', 'optimizer'):
            self.assert_identical(final[0][k], final[1][k])
        for mode, state in zip(('control', 'joint'), final[1:], strict=True):
            self.assertEqual(state['metadata']['paired_actor'], mode)
            self.assertEqual(state['metadata']['resume']['config']['paired_actor'], mode)
        checkpoint = joint.output / '0000.pt'
        resume = ['--resume', checkpoint, '--resume-sha256', fixture.digest(checkpoint)]
        for flag in ([], ['--paired-actor', 'control']):
            with self.assertRaisesRegex(ValueError, 'recipe'):
                self.simulate(self.args('changed', *resume, *flag))
        restored = self.args('restored', *resume, '--paired-actor', 'joint')
        self.simulate(restored)
        self.assert_identical(final[2], torch.load(restored.output / '0002.pt', weights_only=True))

    def test_reject_before_credit_or_update(self):
        for mode in ('control', 'joint'):
            args = self.args(mode, '--paired-actor', mode)
            with patch.object(native, '_prepare_credit') as credit, self.assertRaisesRegex(ValueError, 'Rejected TS'):
                self.simulate(args, reject=True)
            credit.assert_not_called()
            self.assertFalse(list(args.output.glob('*.pt')))
        parent = self.folder / 'imitation.pt'
        net = native.Policy(SPEC, width=16, depth=2, mechanics=True)
        native.save(parent, net, native.native_optimizer(net, .001), 1, teacher_free=False)
        wrong = self.args('wrong', '--transfer', '--checkpoint', parent, '--paired-actor', 'control')
        with self.assertRaisesRegex(ValueError, 'teacher-free'):
            self.simulate(wrong)
        self.assertFalse(wrong.output.exists())

    def test_settings_require_audited_standard_post_verification_credit(self):
        for flags in (['--epochs', '1'], ['--audit-workers', '0'], ['--stream-audit', '--overlap-credit'],
                      ['--robust-actor'], ['--decision-critic'], ['--pump-gae'], ['--uncertainty-gae'],
                      ['--recent-seed', '17'], ['--action-attention-lr', '0.0001']):
            with self.subTest(flags=flags), redirect_stderr(StringIO()), self.assertRaises(SystemExit):
                self.args('bad', '--paired-actor', 'control', *flags)


if __name__ == '__main__':
    unittest.main()
