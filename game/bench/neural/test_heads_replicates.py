"""Exercise the paired development report with synthetic, in-memory deals."""
from copy import deepcopy
from dataclasses import replace
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import heads_replicates as heads
from test_dual_pair_report import encode, write_tar
from test_scorecard import fixtures


class EvidenceTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.attempt = Path(tmp.name) / heads.HEADS.root / 'attempt-test'
        self.attempt.mkdir(parents=True)

    def test_linux_score_retry_requires_exact_report_and_explicit_distribution(self):
        windows = {'wins': 103, 'paired95': [-.25, -.1352216187180594]}
        linux = dict(windows, paired95=[-.25, -.13522161871805938])
        with patch.object(heads, 'evaluate', return_value=windows), patch.object(sys, 'platform', 'win32'), \
                patch('subprocess.run') as run, patch.dict('os.environ', TRACE7_SCORE_WSL='') as env:
            run.return_value.stdout = json.dumps(linux).encode()
            self.assertFalse(heads.exact_report([], linux))
            env['TRACE7_SCORE_WSL'] = 'Ubuntu-24.04'
            self.assertTrue(heads.exact_report([], windows))
            run.assert_not_called()
            self.assertTrue(heads.exact_report([], linux))
            self.assertFalse(heads.exact_report([], dict(linux, wins=104)))
            self.assertFalse(heads.exact_report([], dict(linux, paired95=[-.25, -.1352216187180593])))

    def test_terminal_receipts_belong_to_this_attempt_and_plan(self):
        controller = self.attempt.parent / 'controller.log'
        log = (f'dual plan cloud-heads-e117 {heads.HEADS.launch}\nattempt ignored\n'
               f'heads-b completed 4 16 stale 10\nattempt {self.attempt}\n'
               f'device 0 heads-b 546\nheads-b completed 2 16 {"a"*64} 9\n'
               f'heads-c completed 3 0 {"b"*64} 12\nattempt next\nheads-b completed 5 16 stale 10\n')
        controller.write_text(log)
        self.assertEqual(heads.receipts(controller, self.attempt), {'heads-b': 'a'*64, 'heads-c': 'b'*64})
        for old, new in [(heads.HEADS.launch, 'wrong'), ('2 16', '2 15'), ('device 0', 'device 1'),
                         ('heads-c completed', 'heads-c backed up'), ('attempt-test', 'attempt-stale')]:
            controller.write_text(log.replace(old, new))
            with self.subTest(old=old), self.assertRaises(ValueError):
                heads.receipts(controller, self.attempt)

    def test_rate_needs_the_final_queue_launch_and_all_32_rounds_or_a_restored_terminal(self):
        controller = self.attempt.parent / 'controller.log'
        attempt = self.attempt.parent.parent / 'cloud-rate-e173c' / self.attempt.name
        log = (f'dual plan cloud-rate-e173c {heads.RATE.launch}\nattempt {attempt}\n'
               f'device 0 rate-b 1.2device 1 rate-c 1.2\nrate-b completed 5 32 {"c"*64} 9\n'
               f'rate-c completed 5 0 {"d"*64} 10\n')
        controller.write_text(log)
        self.assertEqual(heads.receipts(controller, attempt), {'rate-b': 'c'*64, 'rate-c': 'd'*64})
        for old, new in [(heads.RATE.launch, heads.HEADS.launch), ('e173c', 'e173b'), ('5 32', '5 16'),
                         ('device 1', 'device 0'), ('rate-c completed', 'heads-c completed')]:
            controller.write_text(log.replace(old, new))
            with self.subTest(old=old), self.assertRaises(ValueError):
                heads.receipts(controller, attempt)

    def test_archive_keeps_only_model_hashes_and_refuses_tampering(self):
        path = self.attempt / 'heads-b.tar.gz'
        job = dict(name='heads-b', outputs=['.neural/heads-b', '.neural/heads-b-controls'])
        contents = {'reports/heads-b.log': b'completed', '.neural/heads-b/study.json': {},
                    '.neural/heads-b/control/0000.pt': b'opaque checkpoint'}
        sha = write_tar(path, contents)
        files, hashes = heads.read_archive(path, job, sha)
        self.assertEqual(files, {'study.json': b'{}'})
        self.assertEqual(hashes['control/0000.pt'], heads.digest(b'opaque checkpoint'))
        with self.assertRaisesRegex(ValueError, 'digest'):
            heads.read_archive(path, job, '0'*64)
        contents['.neural/heads-b/../junk.pt'] = b'x'
        with self.assertRaisesRegex(ValueError, 'output'):
            heads.read_archive(path, job, write_tar(path, contents))

    def test_only_the_extended_workload_can_use_the_larger_member_limit(self):
        path = self.attempt / 'rate-d.tar.gz'
        job = dict(name='rate-d', outputs=['.neural/rate-d', '.neural/rate-d-controls'])
        large = b'x' * ((8 << 20) + 1)
        files = {'reports/rate-d.log': b'done', '.neural/rate-d/workload.json': large}
        sha = write_tar(path, files)
        with self.assertRaisesRegex(ValueError, 'Oversized metrics'):
            heads.read_archive(path, job, sha)
        self.assertEqual(heads.read_archive(path, job, sha, extended=True)[0]['workload.json'], large)
        files['.neural/rate-d/extra.json'] = large
        with self.assertRaisesRegex(ValueError, 'Oversized metrics'):
            heads.read_archive(path, job, write_tar(path, files), extended=True)

    def test_frozen_plan_rejects_changes_to_seed_or_job_inputs(self):
        jobs = dict(jobs=[dict(name='heads-b', args=['--seed', '71'])], inputs=heads.digest(b'inputs'))
        data = [jobs, [['heads-b']], {'path': 'pinned'}]
        root = self.attempt.parent
        files = [root / (k + '.json') for k in ('jobs', 'lanes', 'files')]
        for f, value in zip(files, data):
            f.write_bytes(encode(value))
        target = root / 'inputs.tar.gz'
        target.write_bytes(b'inputs')
        pin = heads.digest(json.dumps(data, sort_keys=True, separators=(',', ':')).encode())
        with patch.dict(heads.STUDIES, {root.name: replace(heads.HEADS, manifest=pin)}):
            self.assertEqual(heads.plan(root), (jobs['jobs'], data[2]))
            target.write_bytes(b'other')
            with self.assertRaisesRegex(ValueError, 'frozen archive'):
                heads.plan(root)
            files[0].write_bytes(encode(jobs).replace(b'71', b'89'))
            with self.assertRaisesRegex(ValueError, 'plan'):
                heads.plan(root)


class ComparisonTest(unittest.TestCase):
    def panel(self, key, improved=False, *, study=heads.HEADS, name='after', full=False, reference=None):
        deals = next(iter(study.seeds)) + '-dev'
        rows = list(fixtures(12, heads.FINAL, cached=True))
        for row in rows:
            row.update(reference=reference or study.reference, seed=17, deals=deals, manual=True,
                       binary=True, headless=True, runtime='bun', temperature=.6, max_steps=6000,
                       workers=12, parallel=144, deterministic=True, checkpoint=key*64)
            if not full:
                row['profiles'] = {'net': heads.PROFILE}
            if improved and row['index'] == 0 and row['runner'] == 'net' and row['corp'] in heads.TRANSFER:
                row['outcome']['winner'] = 'runner'
        data = {name + '/report.json': encode(heads.evaluate(rows, games=12, details=True))}
        for opponent in heads.FINAL:
            data[f'{name}/{opponent}.jsonl'] = b'\n'.join(
                encode(r) for r in rows
                if next((r[k] for k in heads.SIDES if r[k] not in ('net', 'hard')), 'hard') == opponent)
        with patch.object(heads, 'GAMES', 12):
            return heads.panel(data, name, key*64, '3'*64, deals, study)

    def test_rate_direct_is_the_compact_transfer_not_a_second_full_evaluation(self):
        full = self.panel('a', study=heads.RATE, name='full', full=True)
        direct = self.panel('b', study=heads.RATE, name='direct')
        self.assertTrue(all(row['delta'] == 0 for row in heads.compare(full, direct)))
        for overrides in [dict(full=True), dict(reference=heads.HEADS.reference)]:
            with self.assertRaisesRegex(ValueError, 'development protocol'):
                self.panel('b', study=heads.RATE, name='direct', **overrides)

    def test_long_rate_uses_the_halfway_policy_and_excludes_past_from_the_primary_measure(self):
        old, new = self.panel('a'), self.panel('b', improved=True)
        new[1][0].winners['past', 'net'] = old[1][0].winners['past', 'net']
        panels = {'full': new, 'control-mid': old, 'higher-mid': old, 'control': old, 'higher': new}
        rows = {(pair['before'], pair['after'], row['opponent']): row
                for pair in heads.rate_curve(panels) for row in pair['rows'] if row['seat'] == 'runner'}
        field = rows['higher-mid', 'higher', 'medium+guarded']
        self.assertEqual((field['games'], field['after'] - field['before']), (24, 2))
        self.assertAlmostEqual(field['delta'], 1/12)
        self.assertAlmostEqual(rows['control', 'higher', 'transfer']['delta'], 2/36)
        self.assertEqual(rows['full', 'higher', 'medium+guarded']['delta'], 0)
        self.assertEqual(rows['control-mid', 'higher-mid', 'medium+guarded']['delta'], 0)
        panels['higher-mid'] = (dict(old[0], deals='unmatched'), old[1])
        with self.assertRaisesRegex(ValueError, 'Changed controls'):
            heads.rate_curve(panels)

    def test_transfer_collapses_three_correlated_wins_to_one_deal(self):
        old, new = self.panel('a'), self.panel('b', improved=True)
        rows = {(r['seat'], r['opponent']): r for r in heads.compare(old, new)}
        transfer = rows['runner', 'transfer']
        self.assertEqual((transfer['games'], transfer['after']-transfer['before']), (36, 3))
        self.assertAlmostEqual(transfer['delta'], 1/12)
        self.assertEqual(transfer['paired95'], rows['runner', 'medium']['paired95'])
        self.assertIsNone(rows['runner', 'hard']['paired95'])
        self.assertEqual(rows['corp', 'transfer']['delta'], 0)
        new[1][0].winners['hard', 'past'] = 'corp'
        with self.assertRaisesRegex(ValueError, 'Unmatched'):
            list(heads.compare(old, new))

    def test_learning_starts_after_transfer_and_family_omissions_follow_the_seat(self):
        from scorecard import Deal
        # One entire Corp family wins as Runner's opponent except against
        # attention. Hard controls win on alternating Runner families.
        def grid(arm):
            deals = []
            for corp in range(12):
                for runner in range(12):
                    wins = {}
                    for rival in heads.TRANSFER:
                        wins[rival, 'hard'] = 'runner' if runner % 2 else 'corp'
                        wins[rival, 'net'] = 'runner' if corp < arm else 'corp'
                    deals.append(Deal((), (), (f'c{corp}-a', f'r{runner}-a'), wins))
            return deals

        panels = dict(full=grid(11), direct=grid(2), control=grid(3), attention=grid(4))
        training = dict(control=dict(games=2000, wall_s=3600), attention=dict(games=2000, wall_s=7200))
        result = heads.efficiency(panels, training, 'runner', 'transfer')
        self.assertEqual(result['hard_control'], 216)
        rates = result['since_direct']
        self.assertAlmostEqual(rates['control']['pp_per_1000_games'], 100/24)
        self.assertAlmostEqual(rates['attention']['pp_per_1000_games'], 100/12)
        for v in rates.values():
            self.assertAlmostEqual(v['pp_per_training_hour'], 100/12)
        self.assertEqual(result['families']['opposing']['improved'], 1)
        self.assertEqual(result['families']['own']['improved'], 12)
        self.assertEqual(result['families']['opposing']['leave_one_out'][0], 0)
        higher = dict(control=training['control'], higher=training['attention'])
        rate = heads.efficiency(dict(panels, higher=panels['attention']), higher, 'runner', 'transfer', heads.RATE)
        self.assertEqual(rate['since_direct'], dict(control=rates['control'], higher=rates['attention']))
        self.assertEqual(rate['families'], result['families'])
        panels['direct'][-1] = panels['direct'][0]
        with self.assertRaisesRegex(ValueError, 'opening'):
            heads.efficiency(panels, training, 'runner', 'transfer')

    def test_summary_preserves_replicates_and_rejects_reused_openings(self):
        a = dict(workload='a', opening='one', checkpoints={'direct': 'start'}, registrations='plan',
                 controls=dict.fromkeys(heads.FINAL, 'b'),
                 rows=[dict(seat='runner', opponent='hard', pp=4.)])
        b = dict(a, workload='b', opening='two', controls=dict.fromkeys(heads.FINAL, 'c'),
                 rows=[dict(seat='runner', opponent='hard', pp=-2.)])
        with (patch.object(heads, 'plan', return_value=([dict(name=n) for n in heads.HEADS.seeds], {})),
              patch.object(heads, 'receipts', return_value=heads.HEADS.seeds), patch.object(heads, 'trial') as trial):
            trial.side_effect = [a, b, a, dict(b, opening='one'), a, dict(b, registrations='other')]
            result = heads.report(Path('attempt'), None)
            self.assertEqual(result['repeats'], [a, b])
            self.assertEqual(result['summary'], [dict(seat='runner', opponent='hard',
                                                      mean_pp=1., range_pp=[-2., 4.])])
            for _ in range(2):
                with self.assertRaisesRegex(ValueError, 'independent'):
                    heads.report(Path('attempt'), None)


class TrainingTest(unittest.TestCase):
    def evidence(self, arm='control', job='heads-b', seed=71, *, protocol=None, profile=heads.PROFILE):
        study = replace(protocol or (heads.RATE if job.startswith('rate-') else heads.HEADS), rounds=1)
        overlap = study.key in ('rate', 'links', 'runs')
        root = '.neural/' + job
        queue = dict(args=[root], torch='test', worker='worker')
        args = ('--runtime bun --exe .neural/progress-e116b --captions --forced-passes --stream-audit '
                '--repair-mismatches --audit-workers 12 --parallel 384 --iterations 1 --lr 3e-06 '
                '--kl-penalty 0.2 --entropy 0.003 --length 16 --batch 1024 --seed 71 --epochs 2 '
                '--resident --device cuda --persistent-audit --defer-hashes --packed-rollout '
                '--run-history --bf16 --cuda-graphs --compact-graphs').split()
        if overlap:
            args[args.index('--exe') + 1] = study.exe
            args[args.index('--seed') + 1] = str(seed)
            args[args.index('--lr') + 1] = '1e-05' if arm == 'higher' else '3e-06'
            i = args.index('--defer-hashes')
            args[i:i] = ['--overlap-credit', '--catalogue-padding']
        initial = 'scratch.pt'
        if study.key in ('links', 'runs'):
            initial = arm + '.pt'
            args.remove('--run-history')
            args.append('--structured-runs' if arm == 'structured' else '--' + arm + '-links')
        argv = [root + '/workload.json', root + '/' + arm, '--checkpoint', root + '/' + initial, *args]
        config = dict(output=argv[1], workload=argv[0], checkpoint=argv[3], checkpoint_sha256='a',
                      workload_sha256='b', lr=1e-5 if arm == 'higher' else 3e-6, epochs=2,
                      seed=seed, iterations=1, parallel=384,
                      profile=profile, stream_audit=True, persistent_audit=True, repair_mismatches=True,
                      resident=True)
        if overlap:
            config.update(overlap_credit=True, catalogue_padding=True, run_history=True, packed_rollout=True,
                          exe=study.exe, runtime='bun', device='cuda', audit_workers=12,
                          entropy=.003, kl_penalty=.2, length=16, batch=1024, belief_mode='none',
                          captions=True, forced_passes=True, defer_hashes=True, bucket=True,
                          cuda_graphs=True, compact_graphs=True, bf16=True)
        spec = dict(seed=job + '/0/0', games=432)
        if study.key in ('links', 'runs'):
            config.update(access_links=True, run_history=False)
            spec.update(access_links=True, run_history=True)
            if arm in ('current', 'structured'):
                config['current_links'] = spec['current_links'] = True
            if arm == 'structured':
                config['structured_runs'] = spec['structured_runs'] = True
        verification = dict(streamed=True, replayed=[1], disputed=[], native_s=1., recovery_s=1., audit_s=1.)
        audit = dict(verification, checked=[dict(deal=i, digest='a'*64, steps=3, passes=1, winner='runner')
                                            for i in range(432)])
        update = dict(games=432, iteration=0, decisions=800, forced_passes=432, corp_wins=0,
                      rollout_sha256='a'*64, behavior_sha256='b'*64, teacher_free=True)
        epoch = dict(choices=800, behavior_kl=.001, clip_fraction=.01, entropy=.6)
        log = [dict(verification, verified=432), update, *[dict(ppo=dict(epoch, steps=864)) for _ in range(2)],
               dict(total_s=10., rollout_s=4., staging_s=1., credit_s=1., save_s=1., epochs_s=[1., 2.])]
        perf = dict(verification, replayed=1, disputed=0, games=432, decisions=800, timing_segments=1,
                    epoch2=[dict(epoch, iteration=0)], steps=1296, iterations_s=10., wall_s=12.)
        if overlap:
            log[-1].update(early_credit_s=0., reused_credit=False)
            perf.update(games_s=432/12, decisions_s=800/12)
        key = arm + '/0000'
        files = {arm + '/args.json': encode(config), key + '.json': encode(spec),
                 key + '.choices.json': encode([[1, 2]] * 432), key + '.audit.json': encode(audit)}
        hashes = {k: heads.digest(v) for k, v in files.items()}
        hashes.update({initial: 'a', 'workload.json': 'b', 'experiment.json': 'c', key + '.pt': 'd'})
        identity = dict(args=argv, worker='worker', torch='test', initial='a', workload='b', experiment='c')
        receipt = dict(identity=identity, log=log, segment=1., cpu=[1], cuda=[2], wall_s=11.,
                       shuffle=dict(bit_generator='PCG64', state=dict(inc=1, state=1), has_uint32=0, uinteger=0),
                       files=dict(heads.check_handoff._files(hashes, key), **{'args.json': hashes[arm + '/args.json']}))

        def check(marker, **settings):
            files[arm + '/args.json'] = encode(dict(config, **settings))
            marker['files']['args.json'] = hashes[arm + '/args.json'] = heads.digest(files[arm + '/args.json'])
            files[key + '.ready.json'] = encode(marker)
            files[arm + '.log'] = b'\n'.join(map(encode, [dict(arena={}), *marker['log']]))
            return heads.training(files, hashes, queue, arm, perf, [spec], seed, study, profile=profile)

        return receipt, hashes, check

    def test_validated_epochs_and_repairs_count_accepted_deals_once(self):
        receipt, hashes, check = self.evidence()
        stats = check(receipt)[0]
        self.assertEqual(stats['games_per_hour'], 432 * 3600 / 12)
        self.assertEqual(stats['decisions'], 800)
        self.assertEqual(stats['replayed'], 1)
        changed = deepcopy(receipt)
        changed['log'][2]['ppo']['choices'] -= 1
        with self.assertRaisesRegex(ValueError, 'training evidence'):
            check(changed)
        hashes['control/0000.pt'] = 'tampered'
        with self.assertRaisesRegex(ValueError, 'commit mismatch'):
            check(receipt)

    def test_rate_compares_the_same_opening_after_validating_both_treatments(self):
        for name, seed in [('rate-b', 211), ('rate-c', 223)]:
            control, _, low = self.evidence('control', name, seed)
            high, _, elevated = self.evidence('higher', name, seed)
            before = low(control)
            after = elevated(high)
            self.assertEqual(before[1:], after[1:])
            self.assertEqual((before[0]['lr'], after[0]['lr']), (3e-6, 1e-5))
            self.assertEqual(after[0]['epoch2'][0]['choices'], 800)
            for settings in [dict(lr=3e-6), dict(overlap_credit=False), dict(catalogue_padding=False),
                             dict(seed=89), dict(profile='manual-compact-8-pass'), dict(epochs=1)]:
                with self.subTest(settings=settings), self.assertRaisesRegex(ValueError, 'Changed'):
                    elevated(high, **settings)
            wrong = deepcopy(high)
            wrong['identity']['args'].remove('--catalogue-padding')
            with self.assertRaisesRegex(ValueError, 'commit mismatch'):
                elevated(wrong)
            # A recovered deal must invalidate all provisional credit.
            high['log'][-1].update(early_credit_s=.5, reused_credit=True)
            with self.assertRaisesRegex(ValueError, 'credit or timing'):
                elevated(high)
            high['log'][-1]['reused_credit'] = False
            repaired = elevated(high)[0]
            self.assertEqual(repaired['early_credit_s'], .5)
            self.assertEqual(repaired['seconds']['credit_s'], 1.)
