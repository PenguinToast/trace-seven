"""Offline E209 and E243 evidence and paired endpoint regressions."""
from copy import deepcopy
from dataclasses import replace
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates as bounded
from scorecard import Deal, TRANSFER


def update(arm):
    u = dict(iteration=0, teacher_free=True, rollout_sha256='a'*64,
             behavior_sha256='b'*64, decisions=800, games=432, corp_wins=432, forced_passes=432)
    if arm == 'bounded':
        # Equal counts at .125 and .5, clipped to .125 and .25 before rescaling.
        side = dict(decisions=400, clipped=200, limit=.25, fraction=.5, sign_changes=0,
                    scale=5/3, standard_l1=125., actor_l1=125.000001,
                    standard_rms=(.265625/2)**.5, actor_rms=(.078125/2)**.5*5/3)
        u.update(baseline_behavior_sha256=u['behavior_sha256'], behavior_sha256='c'*64,
                 robust_actor=dict(corp=side, runner=side.copy()))
    elif arm == 'focused':
        side = dict(rows=432, quiet=108, scale=432 / 351, quiet_brier=.15, other_brier=.24)
        u.update(baseline_behavior_sha256=u['behavior_sha256'], behavior_sha256='c'*64,
                 decision_critic=dict(corp=side, runner=dict(side, quiet=216, scale=432 / 270)))
    return u


class EvidenceTests(unittest.TestCase):
    def test_focus_restart_pins_previous_panels_and_schedule(self):
        import queue_focus_finish as finish
        schedule = b'matched'
        files = {'focused/0013.json': schedule}
        panels = {}
        for name in ('full', 'direct', 'control-after'):
            panels[name] = {}
            for f in ['plan.json', *(o+'.jsonl' for o in bounded.FINAL)]:
                path = name+'/'+f
                files[path] = path.encode()
                panels[name][f] = bounded.digest(files[path])
        with patch.object(finish, 'SCHEDULE', bounded.digest(schedule)):
            evidence = dict(replay_rejections=True, arm='focused', start=13, failed=finish.FAILED,
                            schedule=finish.SCHEDULE, wrapper=bounded.digest(Path(finish.__file__).read_bytes()
                                                                            .replace(b'\r\n', b'\n')),
                            panels=panels)
            files['rejections.json'] = json.dumps(evidence).encode()
            self.assertEqual(bounded.focus_finish(files), evidence)
            for key in ('focused/0013.json', 'full/plan.json', 'control-after/hard.jsonl', 'direct/past.jsonl'):
                with self.subTest(key=key), self.assertRaisesRegex(ValueError, 'Changed Focus A'):
                    bounded.focus_finish({**files, key: b'changed'})
            with self.assertRaisesRegex(ValueError, 'Changed Focus A'):
                bounded.focus_finish({**files, 'rejections.json': json.dumps(dict(evidence, start=12)).encode()})

    def test_two_receipts_from_one_pinned_attempt_and_correct_device_order(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            attempt = root / bounded.BOUNDED.root / 'attempt-test'
            log = root / 'operator.log'
            records = (f'dual plan {bounded.BOUNDED.root} {bounded.BOUNDED.launch}\nattempt {attempt}\n'
                       f'device 0 bounded-a\ndevice 1 bounded-b\n'
                       f'bounded-b completed 9 0 {"b"*64} 1\nbounded-a completed 12 32 {"a"*64} 2\n')
            log.write_text(records, encoding='utf8')
            self.assertEqual(bounded.heads.receipts(log, attempt, study=bounded.BOUNDED),
                             {'bounded-a': 'a'*64, 'bounded-b': 'b'*64})
            for old, new in [('device 0', 'device 1'), ('12 32', '12 31'),
                             (bounded.BOUNDED.launch, bounded.LINKS.launch),
                             ('bounded-a completed', 'attempt stale\nbounded-a completed')]:
                log.write_text(records.replace(old, new), encoding='utf8')
                with self.assertRaises(ValueError):
                    bounded.heads.receipts(log, attempt, study=bounded.BOUNDED)

    def test_reject_bad_scale_sign_mass_and_incorrect_digest(self):
        row = update('bounded')
        self.assertEqual(bounded.standard_digest(row, 'bounded'), update('control')['behavior_sha256'])
        for patch_fields in [dict(limit=.5), dict(clipped=0), dict(decisions=399), dict(scale=1.01),
                             dict(fraction=.8), dict(actor_l1=126.), dict(sign_changes=1),
                             dict(actor_rms=.001), dict(standard_rms=float('nan'))]:
            changed = deepcopy(row)
            changed['robust_actor']['runner'].update(patch_fields)
            with self.subTest(patch_fields), self.assertRaises(ValueError):
                bounded.standard_digest(changed, 'bounded')
        with self.assertRaisesRegex(ValueError, 'Contaminated'):
            bounded.standard_digest(row, 'control')
        for raw in (row['behavior_sha256'], 'not a hash'):
            with self.assertRaises(ValueError):
                bounded.standard_digest(dict(row, baseline_behavior_sha256=raw), 'bounded')

    def run_arm(self, arm, *, changed=None, recovery=False, reuse=False, protocol=None, bad_audit=False):
        q = dict(args=['.neural/bounded-b'], torch='test', worker='worker')
        key = arm+'/0000'
        hashes = {'scratch.pt': 'initial', 'workload.json': 'work', 'experiment.json': 'exp', key+'.pt': 'final'}
        identity, config = bounded.worker(q, hashes, arm, 293, protocol=protocol)
        self.assertEqual(identity['args'].count('--robust-actor'), int(arm == 'bounded'))
        self.assertEqual(identity['args'].count('--decision-critic'), int(arm == 'focused'))
        if arm == 'focused':
            self.assertEqual(identity['args'][-1], '--decision-critic')
            self.assertIs(config['decision_critic'], True)
        else:
            self.assertNotIn('decision_critic', config)
        self.assertEqual(config['profile'], 'manual-compact-9-pass')
        self.assertIn('--current-links', identity['args'])
        self.assertNotIn('--run-history', identity['args'])
        u = update(arm)
        if changed:
            u.update(changed)
        spec = dict(seed='bounded-b/0/0', games=432)
        verified = dict(streamed=True, replayed=[3] if recovery else [], disputed=[],
                        native_s=1., audit_s=.5, recovery_s=.3)
        rows = [dict(deal=i, winner='corp', steps=3, passes=1, digest='a'*64) for i in range(432)]
        if bad_audit:
            rows[-1] = rows[0]
        audit = dict(verified, checked=rows)
        epoch = dict(behavior_kl=.01, clip_fraction=.005, entropy=.45, choices=800)
        ppo = dict(epoch, steps=864, value_mse=.1, change_loss=.04, policy_loss=.02)
        perf = dict(verified, steps=1296, games=432, decisions=800, wall_s=12., iterations_s=10.,
                    timing_segments=1, epoch2=[dict(epoch, iteration=0)], games_s=36., decisions_s=800/12)
        perf.update(replayed=int(recovery), disputed=0)
        log = [dict(verified, verified=432), u, dict(ppo=ppo), dict(ppo=ppo),
               dict(total_s=10., credit_s=1., rollout_s=4., epochs_s=[1., 2.], save_s=1.,
                    staging_s=1., early_credit_s=.5 if reuse else 0., reused_credit=reuse)]
        files = {arm+'/args.json': json.dumps(config), key+'.json': json.dumps(spec),
                 key+'.audit.json': json.dumps(audit), key+'.choices.json': json.dumps([[0, 1]]*432),
                 arm+'.log': '\n'.join(map(json.dumps, log))}
        files = {k: v.encode() for k, v in files.items()}
        hashes.update({k: bounded.digest(v) for k, v in files.items()})
        expected = bounded.check_handoff._files(hashes, key)
        expected['args.json'] = hashes[arm+'/args.json']
        if recovery:
            expected['.provisional.json'] = hashes[key+'.provisional.json'] = 'provisional'
            expected['0000.retry.json'] = hashes[key+'.retry.json'] = 'retry'
        files[key+'.ready.json'] = json.dumps(dict(
            identity=identity, files=expected, log=log, cpu=[1], cuda=[2], segment=5., wall_s=11.,
            shuffle=dict(bit_generator='PCG64', has_uint32=0, uinteger=0, state=dict(inc=1, state=1))))
        return bounded.training(files, hashes, q, arm, perf, [spec], 293, protocol=protocol)

    def test_critic_raw_behavior_matches_control_with_complete_audits_and_both_seats(self):
        protocol = replace(bounded.FOCUS, rounds=1)
        _, control = self.run_arm('control', protocol=protocol)
        stats, focused = self.run_arm('focused', protocol=protocol)
        self.assertEqual(control, focused)
        self.assertEqual(stats['by_seat']['corp']['quiet_fraction'], .25)
        self.assertEqual(stats['by_seat']['runner']['quiet_fraction'], .5)
        self.assertNotEqual(control, self.run_arm('focused', protocol=protocol,
                                                changed={'baseline_behavior_sha256': 'd'*64})[1])
        with self.assertRaisesRegex(ValueError, 'incomplete audit'):
            self.run_arm('focused', protocol=protocol, bad_audit=True)
        with self.assertRaisesRegex(ValueError, 'Contaminated'):
            self.run_arm('control', protocol=protocol, changed={'decision_critic': {}})

    def test_critic_rejects_bad_population_scale_brier_and_untransformed_digest(self):
        def check(row, steps=864):
            return bounded.focus_digest(row, 'focused', [{'steps': 864}, {'steps': steps}])
        row = update('focused')
        for fields in [dict(rows=431), dict(quiet=432), dict(scale=1.), dict(quiet_brier=True),
                       dict(other_brier=float('nan')), dict(quiet_brier=None), dict(other_brier=1.01)]:
            changed = deepcopy(row)
            changed['decision_critic']['runner'].update(fields)
            with self.subTest(fields=fields), self.assertRaises(ValueError):
                check(changed)
        with self.assertRaisesRegex(ValueError, 'baseline'):
            check(dict(row, baseline_behavior_sha256=row['behavior_sha256']))
        with self.assertRaisesRegex(ValueError, 'coverage'):
            check(row, 863)
        with self.assertRaisesRegex(ValueError, 'coverage'):
            check(dict(row, decisions=500))  # 540 rows have non-quiet menus.
        corp = row['decision_critic']['corp']
        corp.update(quiet=0, scale=1., quiet_brier=None)
        self.assertEqual(check(row), row['baseline_behavior_sha256'])
        pooled = bounded.critic_summary([corp, row['decision_critic']['runner']])
        self.assertAlmostEqual(pooled['quiet_brier'], .15)
        self.assertAlmostEqual(pooled['other_brier'], .24)
        self.assertIsNone(bounded.critic_summary([corp])['quiet_brier'])

    def test_match_raw_credit_including_repairs_and_reject_stale_speculation(self):
        with patch.object(bounded, 'BOUNDED', replace(bounded.BOUNDED, rounds=1)):
            _, a = self.run_arm('control', reuse=True)
            stats, b = self.run_arm('bounded', reuse=True)
            self.assertEqual(a, b)
            self.assertEqual(stats['actor'][0]['runner']['clipped'], 200)
            self.assertNotEqual(a, self.run_arm('bounded', changed={'baseline_behavior_sha256': 'f'*64})[1])
            recovered = self.run_arm('bounded', recovery=True)[1]
            self.assertNotEqual(a, recovered)
            self.assertEqual(recovered, self.run_arm('control', recovery=True)[1])
            with self.assertRaisesRegex(ValueError, 'inconsistent credit'):
                self.run_arm('bounded', recovery=True, reuse=True)


class PanelTests(unittest.TestCase):
    def test_bounded_first_still_subtracts_control_and_clusters_transfer(self):
        self.check_panel(bounded.BOUNDED, ['bounded', 'control'])

    def test_both_orders_keep_the_same_focused_minus_control_contrast(self):
        first = self.check_panel(bounded.FOCUS, ['control', 'focused'])
        other = self.check_panel(bounded.FOCUS, ['focused', 'control'])
        self.assertEqual(first, other)

    def check_panel(self, protocol, order):
        treatment = protocol.treatment
        def grid(arm):
            rows = []
            for i in range(144):
                wins = {}
                for rival in (*TRANSFER, 'hard'):
                    wins[rival, 'hard'] = wins['hard', rival] = 'corp'
                    wins[rival, 'net'] = 'runner' if arm == treatment and i == 0 and rival in TRANSFER else 'corp'
                    wins['net', rival] = 'corp'
                rows.append(Deal((), (), (f'c{i//12}-a', f'r{i%12}-a'), wins))
            return {}, rows

        evaluated = {k: grid(k) for k in ('full', 'direct', *order)}
        runs = {arm: dict(games=6912, wall_s=3600) for arm in protocol.arms}
        pairs = [('full', 'direct'), ('full', order[0]), ('direct', order[0]),
                 ('full', order[1]), ('direct', order[1]), ('control', treatment)]
        changes = [dict(before=a, treatment=b, rows=list(bounded.heads.compare(evaluated[a], evaluated[b])))
                   for a, b in pairs]
        result = {(r['seat'], r['opponent']): r for r in
                  bounded.results(evaluated, runs, order, changes, protocol=protocol)}
        group = result['runner', 'transfer']
        self.assertEqual((group['games'], group['control'], group[treatment]), (432, 0, 3))
        self.assertAlmostEqual(group['pp'], 100/144)
        self.assertEqual(group['paired95_pp'], result['runner', 'medium']['paired95_pp'])
        self.assertEqual(result['runner', 'hard']['pp'], 0.)
        self.assertEqual(result['corp', 'transfer']['pp'], 0.)
        with self.assertRaisesRegex(ValueError, 'contrasts'):
            list(bounded.results(evaluated, runs, order[::-1], changes, protocol=protocol))
        return result


if __name__ == '__main__':
    unittest.main()
