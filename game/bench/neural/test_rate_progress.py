import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rate_progress as progress


class RateProgress(unittest.TestCase):
    def test_replay_only_stages_the_accepted_prefix(self):
        files = {f'higher/{i:04d}{suffix}': f'{i}{suffix}'.encode()
                 for i in range(3) for suffix in ('.json', '.audit.json', '.choices.json',
                                                 '.provisional.json', '.disputed.json', '.pt')}
        files['control/0000.choices.json'] = b'other arm'
        with TemporaryDirectory() as tmp:
            root = Path(tmp) / 'rate-d' / 'higher'
            progress.write_rounds(root, 'higher', 2, files)
            self.assertEqual({p.name: p.read_bytes() for p in root.iterdir()},
                             {f'{i:04d}{suffix}': f'{i}{suffix}'.encode()
                              for i in range(2) for suffix in ('.json', '.audit.json', '.choices.json')})

    def test_replay_checks_policy_rows_and_refuses_changed_simulator(self):
        arm = dict(updates=1, games=2, steps=5, policy_rows=4, replayed=1)
        data = dict(trials={name: dict(arms={'control': arm}) for name in ['rate-d', 'rate-e']}, awaiting=[])
        result = dict(games=2, complete=2, steps=5, rows=4, recovered=1,
                      mismatched=[], unsupported=[], regressions=[])
        with TemporaryDirectory() as tmp, patch.object(progress, 'report', return_value=data), \
                patch('concurrent.futures.ProcessPoolExecutor') as executor:
            exe = Path(tmp) / 'sim'
            exe.write_bytes(b'v1')
            pool = executor.return_value.__enter__.return_value
            pool.map.return_value = [result, result]
            replay = progress.with_replay(None, None, exe, 2)['replay']
            self.assertEqual((replay['games'], replay['rows'], replay['recovered']), (4, 8, 2))
            pool.map.return_value = [result, dict(result, rows=3)]
            with self.assertRaisesRegex(ValueError, 'rows'):
                progress.with_replay(None, None, exe, 2)
            def replace_during_replay(*_):
                exe.write_bytes(b'v2')
                return [result, result]

            pool.map.side_effect = replace_during_replay
            with self.assertRaisesRegex(ValueError, 'simulator changed'):
                progress.with_replay(None, None, exe, 2)

    def test_long_study_requires_its_own_launch_and_all_32_control_rounds(self):
        study = progress.heads.RATE_LONG
        attempt = Path(study.root) / ('attempt-' + 'a'*32)
        lines = [f'dual plan {study.root} {study.launch}', 'attempt ' + str(attempt),
                 'device 1 rate-e 1', 'rate-e backed up 1 33 ' + 'c'*64 + ' 2']
        with patch.object(progress, 'launches', return_value=lines):
            latest = progress.receipts(None, attempt)
            self.assertEqual(latest['rate-e']['count'], 33)
            lines[0] = f'dual plan {study.root} {progress.RATE.launch}'
            with self.assertRaisesRegex(ValueError, 'launch'):
                progress.receipts(None, attempt)
        marks = {f'control/{i:04d}.ready.json' for i in range(32)} | {'higher/0000.ready.json'}
        self.assertEqual(progress.committed(marks, 33, protocol=study), {'control': 32, 'higher': 1})
        with self.assertRaisesRegex(ValueError, 'prefix'):
            progress.committed(marks, 33)
        with self.assertRaisesRegex(ValueError, 'prefix'):
            progress.committed(marks - {'control/0031.ready.json'}, 32, protocol=study)

    def test_long_reader_binds_schedule_before_consuming_any_markers(self):
        job = dict(name='rate-d', args=['trial', '--rate-halves'])
        with patch.object(progress.heads, 'read_archive', return_value=({}, {'workload.json': 'a'*64})):
            with self.assertRaisesRegex(ValueError, 'extended workload'):
                progress.trial(None, job, {}, {'sha256': 'b'*64}, protocol=progress.heads.RATE_LONG)

    def test_only_this_launch_and_newest_monotone_backups(self):
        attempt = Path(progress.RATE.root) / ('attempt-' + 'a'*32)
        plan = f'dual plan {progress.RATE.root} {progress.RATE.launch}'
        lines = [plan, 'attempt attempt-' + 'b'*32, 'rate-c backed up 1 1 ' + 'c'*64 + ' 1',
                 'attempt ' + str(attempt), 'device 0 rate-b 2']
        def read():
            with patch.object(progress, 'launches', return_value=lines):
                return progress.receipts(None, attempt)
        self.assertEqual(read(), {})
        lines.extend(['rate-b backed up 1 4 ' + 'd'*64 + ' 3', 'rate-b backed up 2 8 ' + 'e'*64 + ' 4'])
        self.assertEqual(read(), {'rate-b': dict(step=2, count=8, sha256='e'*64, terminal=False)})
        lines.append('rate-b backed up 3 7 ' + 'f'*64 + ' 5')
        with self.assertRaisesRegex(ValueError, 'receipt'):
            read()
        lines[0] = plan[:-1]
        with self.assertRaisesRegex(ValueError, 'launch'):
            read()

    def test_critic_second_seed_starts_with_treatment_and_keeps_original_order(self):
        protocol = progress.critic.FOCUS
        second = ['focused', 'control']
        keys = {f'focused/{i:04d}.ready.json' for i in range(16)}
        self.assertEqual(progress.committed(keys, 16, protocol=protocol, order=second), {'focused': 16})
        keys.add('control/0000.ready.json')
        self.assertEqual(progress.committed(keys, 17, protocol=protocol, order=second),
                         {'focused': 16, 'control': 1})
        with self.assertRaisesRegex(ValueError, 'prefix'):
            progress.committed(keys, 17, protocol=protocol)
        with self.assertRaisesRegex(ValueError, 'arms'):
            progress.committed(keys, 17, protocol=protocol, order=['focused', 'focused'])

    def test_only_approved_focus_pair_and_initial_raw_behavior_match(self):
        protocol = progress.critic.FOCUS
        attempt = Path(protocol.root) / ('attempt-' + 'a'*32)
        job = dict(name='focus-b', args=['trial'])
        marks = {'focus-b': dict(count=1, sha256='d'*64)}
        inputs = (dict(), dict(training_seed=359), ['focused', 'control'])
        hashes = {'scratch.pt': 's'*64, 'focused/0000.ready.json': 'm'*64}
        with (patch.object(progress.heads, 'plan', return_value=([job], {})),
              patch.object(progress, 'receipts', return_value=marks),
              patch.object(progress.heads, 'read_archive', return_value=({'workload.json': b'{}'}, hashes)),
              patch.object(progress.critic, 'training_inputs', return_value=inputs),
              patch.object(progress.heads, 'workload', return_value=[dict(pairs=[[1, 2]])]*16),
              patch.object(progress.critic, 'REGISTRATIONS', progress.digest(json.dumps([[[1,2]]]*16,
                                                                                       separators=(',', ':')).encode())),
              patch.object(progress, 'prefix', return_value=dict(opening='raw')) as read):
            result = progress.report(attempt, None)
            self.assertEqual(result['awaiting'], ['focus-a'])
            self.assertEqual(list(result['trials']['focus-b']['arms']), ['focused'])
            self.assertEqual(read.call_args.args[3:5], ('focused', 359))
            hashes.update({f'focused/{i:04d}.ready.json': 'm'*64 for i in range(1, 16)})
            hashes['control/0000.ready.json'] = 'n'*64
            marks['focus-b']['count'] = 17
            read.side_effect = [dict(opening='raw'), dict(opening='wrong')]
            with self.assertRaisesRegex(ValueError, 'unmatched first rollout'):
                progress.report(attempt, None)

    def test_higher_requires_all_control_rounds(self):
        marks = {f'control/{i:04d}.ready.json' for i in range(16)} | {'higher/0000.ready.json'}
        self.assertEqual(progress.committed(marks, 17), {'control': 16, 'higher': 1})
        with self.assertRaisesRegex(ValueError, 'prefix'):
            progress.committed(marks, 16)
        with self.assertRaisesRegex(ValueError, 'prefix'):
            progress.committed(marks - {'control/0002.ready.json'}, 16)

    def test_prefix_validates_both_passes_and_excludes_uncommitted_log_tail(self):
        queue = dict(args=['.neural/rate-b'], worker='worker', torch='2.9')
        hashes = {'experiment.json': 'exp', 'scratch.pt': 'anchor', 'workload.json': 'workload'}
        identity, settings = progress.worker(queue, hashes, 'control', 211)
        key = 'control/0000'
        spec = dict(seed='rate-b/0/0', games=432)
        check = dict(streamed=True, replayed=[], disputed=[], native_s=3., audit_s=.25, recovery_s=0.)
        audit = dict(check, checked=[dict(deal=i, winner='runner', steps=3, passes=1, digest='c'*64)
                                     for i in range(432)])
        def raw(obj):
            return json.dumps(obj).encode()
        files = {'control/args.json': raw(settings), key+'.json': raw(spec), key+'.choices.json': raw([[0, 2]]*432),
                 key+'.audit.json': raw(audit), 'control.log': b'{"next":'}
        hashes.update({k: progress.digest(v) for k, v in files.items()})
        hashes[key+'.pt'] = 'a'*64
        epoch = dict(choices=765, steps=864, clip_fraction=.002, behavior_kl=.01, entropy=.1, value_mse=.3,
                     policy_loss=-.001, change_loss=.02)
        log = [dict(check, verified=432),
               dict(iteration=0, teacher_free=True, games=432, corp_wins=0, decisions=765, forced_passes=432,
                    rollout_sha256='b'*64, behavior_sha256='d'*64),
               dict(ppo=epoch), dict(ppo=epoch.copy()),
               dict(total_s=10., rollout_s=4., credit_s=1., early_credit_s=.9, reused_credit=True,
                    staging_s=1., epochs_s=[1., 2.], save_s=1.)]
        marker = dict(identity=identity, segment=1., wall_s=12., cpu=[1], cuda=[2], log=log,
                      shuffle=dict(bit_generator='PCG64', state=dict(inc=1, state=1), has_uint32=0, uinteger=0),
                      files=dict(progress.check_handoff._files(hashes, key),
                                 **{'args.json': hashes['control/args.json']}))
        def read():
            files[key+'.ready.json'] = raw(marker)
            return progress.prefix(files, hashes, queue, 'control', 211, [spec])
        report = read()
        self.assertEqual(report['games_per_hour'], 432*3600/12)
        self.assertEqual(report['decisions'], 765)
        self.assertEqual(report['seconds']['epochs_s'], 3.)
        self.assertEqual(report['seconds']['outside_iterations_s'], 2.)
        log[3]['ppo']['steps'] = 765
        with self.assertRaisesRegex(ValueError, 'training evidence'):
            read()
        log[3]['ppo']['steps'] = 864
        marker['wall_s'] = 9.
        with self.assertRaisesRegex(ValueError, 'metrics'):
            read()
        marker['wall_s'] = 12.
        hashes[key+'.pt'] = 'changed'
        with self.assertRaisesRegex(ValueError, 'commit mismatch'):
            read()


if __name__ == '__main__':
    unittest.main()
