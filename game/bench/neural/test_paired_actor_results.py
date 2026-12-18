"""Offline E280 progress and endpoint evidence from synthetic, inert receipts."""
from pathlib import Path
import json
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates as report
import rate_progress as progress
import test_bounded_replicates as fixtures


def update(mode):
    row = fixtures.update('control')
    side = dict(rows=432, decisions=400, prior=280, changed=0, flips=0)
    if mode == 'joint':
        # The own-value term applies even on a seat's first decision.
        side.update(changed=399, flips=15)
        row.update(baseline_behavior_sha256=row['behavior_sha256'], behavior_sha256='c'*64)
    row['paired_actor'] = dict(mode=mode, corp=side, runner=dict(side, prior=400))
    return row


def arm_receipt(mode, record, **timing):
    queue = dict(args=['.neural/paired-b'], torch='test', worker='worker')
    key = mode + '/0000'
    hashes = {'scratch.pt': 'initial', 'workload.json': 'schedule', 'experiment.json': 'exp', key+'.pt': 'final'}
    identity, config = report.worker(queue, hashes, mode, 383, protocol=report.PAIRED)
    spec = dict(seed='paired-b/0/0', games=432)
    verified = dict(streamed=True, replayed=[], disputed=[], native_s=1., audit_s=.5, recovery_s=0.)
    checked = [dict(deal=i, winner='corp', steps=3, passes=1, digest='a'*64) for i in range(432)]
    epoch = dict(behavior_kl=.01, clip_fraction=.005, entropy=.45, choices=800)
    ppo = dict(epoch, steps=864, value_mse=.1, change_loss=.04, policy_loss=.02)
    perf = dict(steps=1296, games=432, decisions=800, wall_s=12., iterations_s=10.,
                timing_segments=1, epoch2=[dict(epoch, iteration=0)], games_s=36., decisions_s=800/12,
                native_s=1., audit_s=.5, recovery_s=0., replayed=0, disputed=0)
    log = [dict(verified, verified=432), record, dict(ppo=ppo), dict(ppo=ppo),
           dict(total_s=10., credit_s=1., rollout_s=4., epochs_s=[1., 2.], save_s=1., staging_s=1., **timing)]
    files = {mode+'/args.json': json.dumps(config), key+'.json': json.dumps(spec),
             key+'.audit.json': json.dumps(dict(verified, checked=checked)), key+'.choices.json': json.dumps([[0, 1]]*432),
             mode+'.log': '\n'.join(map(json.dumps, log))}
    files = {k: v.encode() for k, v in files.items()}
    hashes.update({k: report.digest(v) for k, v in files.items()})
    expected = dict(report.check_handoff._files(hashes, key), **{'args.json': hashes[mode+'/args.json']})
    files[key+'.ready.json'] = json.dumps(dict(
        identity=identity, files=expected, log=log, cpu=[1], cuda=[2], segment=1., wall_s=11.,
        shuffle=dict(bit_generator='PCG64', has_uint32=0, uinteger=0, state=dict(inc=1, state=1))))
    return dict(files=files, hashes=hashes, queue=queue, arm=mode, rounds=[spec], seed=383, protocol=report.PAIRED), perf


class PairedActorEvidence(unittest.TestCase):
    def compare(self, mode, **timing):
        args, perf = arm_receipt(mode, update(mode), **timing)
        marker = json.loads(args['files'][mode+'/0000.ready.json'])
        cmd = marker['identity']['args']
        self.assertEqual(cmd[-2:], ['--paired-actor', mode])
        self.assertNotIn('--overlap-credit', cmd)
        cfg = json.loads(args['files'][mode+'/args.json'])
        self.assertNotIn('overlap_credit', cfg)
        self.assertEqual(cfg['profile'], 'manual-compact-9-pass')
        terminal, proof = report.training(**args, perf=perf)
        partial = progress.prefix(**args)
        self.assertEqual(partial['by_seat'], terminal['by_seat'])
        self.assertEqual(partial['opening'], report.digest(json.dumps(proof, sort_keys=True).encode()))
        self.assertEqual(partial['reuse'], 0)
        self.assertEqual(partial['rounds'][0]['paired_actor'], terminal['paired_actor'][0])
        self.assertEqual('baseline_behavior' in partial['rounds'][0], mode == 'joint')
        return proof

    def test_both_readers_bind_opening_and_raw_credit_without_speculation(self):
        control = self.compare('control')
        self.assertEqual(control, self.compare('joint'))
        self.assertEqual(control['behavior'], 'b'*64)
        self.assertEqual(control['population']['corp']['prior'], 280)
        with self.assertRaisesRegex(ValueError, 'inconsistent credit'):
            self.compare('joint', early_credit_s=0., reused_credit=False)
        changed = update('joint')
        changed['paired_actor']['corp']['prior'] -= 1
        args, perf = arm_receipt('joint', changed)
        self.assertNotEqual(report.training(**args, perf=perf)[1], control)
        with self.assertRaisesRegex(ValueError, 'worker settings'):
            args['files']['joint/args.json'] = '{}'
            progress.prefix(**args)

    def test_corrupt_credit_and_wrong_mode_fail_closed(self):
        epochs = [dict(steps=864, choices=800)]*2
        for mode, fields in [('control', dict(baseline_behavior_sha256='a'*64)),
                             ('control', dict(robust_actor={})), ('joint', dict(decision_critic={})),
                             ('joint', dict(baseline_behavior_sha256='c'*64)),
                             ('joint', dict(baseline_behavior_sha256=None)),
                             ('joint', dict(paired_actor=update('control')['paired_actor']))]:
            with self.subTest(mode, fields=fields), self.assertRaises(ValueError):
                report.paired_digest(dict(update(mode), **fields), mode, epochs)
        for mode, fields in [('control', dict(changed=1)), ('control', dict(flips=1)), ('joint', dict(prior=401)),
                             ('joint', dict(rows=431)), ('joint', dict(decisions=401)), ('joint', dict(changed=401)),
                             ('joint', dict(flips=400)), ('joint', dict(prior=True)), ('joint', dict(extra=1))]:
            bad = update(mode)
            bad['paired_actor']['corp'].update(fields)
            with self.subTest(mode, fields=fields), self.assertRaises(ValueError):
                report.paired_digest(bad, mode, epochs)
        with self.assertRaisesRegex(ValueError, 'coverage'):
            report.paired_digest(update('joint'), 'joint', [epochs[0], dict(steps=863, choices=800)])
        with self.assertRaises(ValueError):
            report.focus_digest(update('control'), 'control', epochs)

    def test_joint_first_progress_requires_the_full_first_arm(self):
        protocol = report.PAIRED
        attempt = Path(protocol.root) / ('attempt-'+'a'*32)
        lines = [f'dual plan {protocol.root} {protocol.launch}', f'attempt {attempt}',
                 'device 1 paired-b 1', 'paired-b backed up 3 17 ' + 'd'*64 + ' 2']
        with patch.object(progress, 'launches', return_value=lines):
            marks = progress.receipts(None, attempt)
        keys = {f'joint/{i:04d}.ready.json' for i in range(16)} | {'control/0000.ready.json'}
        order = ['joint', 'control']
        self.assertEqual(progress.committed(keys, marks['paired-b']['count'], protocol=protocol, order=order),
                         dict(joint=16, control=1))
        with self.assertRaisesRegex(ValueError, 'prefix'):
            progress.committed(keys, 17, protocol=protocol)
        for reader in (progress.report, report.report):
            with self.assertRaisesRegex(ValueError, 'registered'):
                reader(Path('unknown')/attempt.name, None)

    def test_validate_workload_and_launch_order_before_reading_any_rounds(self):
        pins = dict(parent='p', past='f', sim='s')
        for name, wrong_order in [('paired-b', 'control-first'), ('paired-a', 'joint-first')]:
            args = ['native_trial.py', name, '--scratch', 'parent', '--past', 'past', '--exe', 'sim',
                    '--paired-actor-order', wrong_order]
            job = dict(name=name, args=args)
            docs = {'experiment.json': '{}', 'queue.json': '{}'}
            hashes = {'scratch.pt': 'anchor', 'workload.json': report.PAIRED_WORKLOADS[name]}
            with self.assertRaisesRegex(ValueError, 'paired order'):
                report.training_inputs(job, pins, docs, hashes, report.PAIRED)
            args[-1] = 'control-first' if name == 'paired-a' else 'joint-first'
            args.append('--overlap-credit')
            with self.assertRaisesRegex(ValueError, 'paired order'):
                report.training_inputs(job, pins, docs, hashes, report.PAIRED)
            args.pop()
            hashes['workload.json'] = 'stale'
            with self.assertRaisesRegex(ValueError, 'schedule'):
                report.training_inputs(job, pins, docs, hashes, report.PAIRED)

    def test_joint_minus_control_is_always_paired_by_opening(self):
        grid = fixtures.PanelTests()
        a = grid.check_panel(report.PAIRED, ['control', 'joint'])
        b = grid.check_panel(report.PAIRED, ['joint', 'control'])
        self.assertEqual(a, b)


if __name__ == '__main__':
    unittest.main()
