"""Exercise the paired development report with synthetic, in-memory deals."""
from copy import deepcopy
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
        self.attempt = Path(tmp.name) / 'attempt-test'
        self.attempt.mkdir()

    def test_terminal_receipts_belong_to_this_attempt_and_plan(self):
        controller = self.attempt.parent / 'controller.log'
        log = (f'dual plan cloud-heads-e117 {heads.LAUNCH}\nattempt ignored\n'
               f'heads-b completed 4 16 stale 10\nattempt {self.attempt}\n'
               f'device 0 heads-b 546\nheads-b completed 2 16 {"a"*64} 9\n'
               f'heads-c completed 3 0 {"b"*64} 12\nattempt next\nheads-b completed 5 16 stale 10\n')
        controller.write_text(log)
        self.assertEqual(heads.receipts(controller, self.attempt), {'heads-b': 'a'*64, 'heads-c': 'b'*64})
        for old, new in [(heads.LAUNCH, 'wrong'), ('2 16', '2 15'), ('device 0', 'device 1'),
                         ('heads-c completed', 'heads-c backed up'), ('attempt-test', 'attempt-stale')]:
            controller.write_text(log.replace(old, new))
            with self.subTest(old=old), self.assertRaises(ValueError):
                heads.receipts(controller, self.attempt)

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

    def test_frozen_plan_rejects_changes_to_seed_or_job_inputs(self):
        jobs = dict(jobs=[dict(name='heads-b', args=['--seed', '71'])], inputs=heads.digest(b'inputs'))
        data = [jobs, [['heads-b']], {'path': 'pinned'}]
        files = [self.attempt / (k + '.json') for k in ('jobs', 'lanes', 'files')]
        for f, value in zip(files, data):
            f.write_bytes(encode(value))
        target = self.attempt / 'inputs.tar.gz'
        target.write_bytes(b'inputs')
        pin = heads.digest(json.dumps(data, sort_keys=True, separators=(',', ':')).encode())
        with patch.object(heads, 'PLAN', pin):
            self.assertEqual(heads.plan(self.attempt), (jobs['jobs'], data[2]))
            target.write_bytes(b'other')
            with self.assertRaisesRegex(ValueError, 'frozen archive'):
                heads.plan(self.attempt)
            files[0].write_bytes(encode(jobs).replace(b'71', b'89'))
            with self.assertRaisesRegex(ValueError, 'plan'):
                heads.plan(self.attempt)


class ComparisonTest(unittest.TestCase):
    def panel(self, key, improved=False):
        rows = list(fixtures(12, heads.FINAL, cached=True))
        for row in rows:
            row.update(reference=heads.REFERENCE, seed=17, deals='heads-b-dev', manual=True,
                       binary=True, headless=True, runtime='bun', temperature=.6, max_steps=6000,
                       workers=12, parallel=144, deterministic=True, profiles={'net': heads.PROFILE},
                       checkpoint=key*64)
            if improved and row['index'] == 0 and row['runner'] == 'net' and row['corp'] in heads.TRANSFER:
                row['outcome']['winner'] = 'runner'
        data = {'after/report.json': encode(heads.evaluate(rows, games=12, details=True))}
        for opponent in heads.FINAL:
            data[f'after/{opponent}.jsonl'] = b'\n'.join(
                encode(r) for r in rows
                if next((r[k] for k in heads.SIDES if r[k] not in ('net', 'hard')), 'hard') == opponent)
        with patch.object(heads, 'GAMES', 12):
            return heads.panel(data, 'after', key*64, '3'*64, 'heads-b-dev')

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
        panels['direct'][-1] = panels['direct'][0]
        with self.assertRaisesRegex(ValueError, 'opening'):
            heads.efficiency(panels, training, 'runner', 'transfer')

    def test_summary_preserves_replicates_and_rejects_reused_openings(self):
        a = dict(workload='a', opening='one', checkpoints={'direct': 'start'}, registrations='plan',
                 controls=dict.fromkeys(heads.FINAL, 'b'),
                 rows=[dict(seat='runner', opponent='hard', pp=4.)])
        b = dict(a, workload='b', opening='two', controls=dict.fromkeys(heads.FINAL, 'c'),
                 rows=[dict(seat='runner', opponent='hard', pp=-2.)])
        with (patch.object(heads, 'plan', return_value=([dict(name=n) for n in heads.SEEDS], {})),
              patch.object(heads, 'receipts', return_value=heads.SEEDS), patch.object(heads, 'trial') as trial):
            trial.side_effect = [a, b, a, dict(b, opening='one'), a, dict(b, registrations='other')]
            result = heads.report(Path('attempt'), None)
            self.assertEqual(result['repeats'], [a, b])
            self.assertEqual(result['summary'], [dict(seat='runner', opponent='hard',
                                                      mean_pp=1., range_pp=[-2., 4.])])
            for _ in range(2):
                with self.assertRaisesRegex(ValueError, 'independent'):
                    heads.report(Path('attempt'), None)


class TrainingTest(unittest.TestCase):
    def test_validated_epochs_and_repairs_count_accepted_deals_once(self):
        root = '.neural/heads-b'
        queue = dict(args=[root], torch='test', worker='worker')
        args = ('--runtime bun --exe .neural/progress-e116b --captions --forced-passes --stream-audit '
                '--repair-mismatches --audit-workers 12 --parallel 384 --iterations 1 --lr 3e-06 '
                '--kl-penalty 0.2 --entropy 0.003 --length 16 --batch 1024 --seed 71 --epochs 2 '
                '--resident --device cuda --persistent-audit --defer-hashes --packed-rollout '
                '--run-history --bf16 --cuda-graphs --compact-graphs').split()
        argv = [root + '/workload.json', root + '/control', '--checkpoint', root + '/scratch.pt', *args]
        config = dict(output=argv[1], workload=argv[0], checkpoint=argv[3], checkpoint_sha256='a',
                      workload_sha256='b', lr=3e-6, epochs=2, seed=71, iterations=1, parallel=384,
                      profile=heads.PROFILE, stream_audit=True, persistent_audit=True, repair_mismatches=True,
                      resident=True)
        spec = dict(seed='heads-b/0/0', games=432)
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
        key = 'control/0000'
        files = {'control/args.json': encode(config), key + '.json': encode(spec),
                 key + '.choices.json': encode([[1, 2]] * 432), key + '.audit.json': encode(audit)}
        hashes = {k: heads.digest(v) for k, v in files.items()}
        hashes.update({'scratch.pt': 'a', 'workload.json': 'b', 'experiment.json': 'c', key + '.pt': 'd'})
        identity = dict(args=argv, worker='worker', torch='test', initial='a', workload='b', experiment='c')
        receipt = dict(identity=identity, log=log, segment=1., cpu=[1], cuda=[2],
                       shuffle=dict(bit_generator='PCG64', state=dict(inc=1, state=1), has_uint32=0, uinteger=0),
                       files=dict(heads.check_handoff._files(hashes, key), **{'args.json': hashes['control/args.json']}))

        def check(marker):
            files[key + '.ready.json'] = encode(marker)
            files['control.log'] = b'\n'.join(map(encode, [dict(arena={}), *marker['log']]))
            with patch.object(heads, 'ROUNDS', 1):
                return heads.training(files, hashes, queue, 'control', perf, [spec], 71)[0]

        stats = check(receipt)
        self.assertEqual(stats['games_per_hour'], 432 * 3600 / 12)
        self.assertEqual(stats['decisions'], 800)
        self.assertEqual(stats['replayed'], 1)
        changed = deepcopy(receipt)
        changed['log'][2]['ppo']['choices'] -= 1
        with self.assertRaisesRegex(ValueError, 'training evidence'):
            check(changed)
        hashes[key + '.pt'] = 'tampered'
        with self.assertRaisesRegex(ValueError, 'commit mismatch'):
            check(receipt)
