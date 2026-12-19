"""Exercise paired readback without deserializing worker checkpoints."""
from copy import deepcopy
import io
import json
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dual_pair_report as reader


def encode(obj):
    return json.dumps(obj).encode()


def write_tar(path, files, prefix=''):
    with tarfile.open(path, 'w:gz') as tar:
        for key, value in files.items():
            data = value if isinstance(value, bytes) else encode(value)
            entry = tarfile.TarInfo(prefix + key)
            entry.size = len(data)
            tar.addfile(entry, io.BytesIO(data))
    return reader.digest(path.read_bytes())


def checkpoint(pad, j, moment=b'adam'):
    data = io.BytesIO()
    with zipfile.ZipFile(data, 'w') as z:
        z.writestr('archive/data.pkl', b'not pickle ' + bytes([pad]))
        z.writestr('archive/byteorder', b'little')
        for i, value in enumerate((b'weight', moment, b'rng' + bytes([j]))):
            z.writestr(f'archive/data/{i}', value)
    return data.getvalue()


class DualPairTest(unittest.TestCase):
    def setUp(self):
        directory = TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.attempt = self.root / 'attempt-matched'
        self.attempt.mkdir()
        self.log = self.root / 'after7.log'
        self.work = '.neural/padding-d-source/workload.json'
        self.rounds = [dict(seed=f'padding-d/{j}/0', parallel=128, games=432,
                            pairs=[[dict(cards=dict(alpha=1, omega=2)), dict(identity=d)] for d in range(432)])
                       for j in range(4)]
        inputs = {self.work: encode(dict(rounds=self.rounds)), 'initial.pt': b'weights', 'exe': b'sim'}
        self.pins = {k: reader.digest(data) for k, data in inputs.items()}
        sha = write_tar(self.root / 'inputs.tar.gz', inputs)
        (self.root / 'files.json').write_bytes(encode(self.pins))
        names = ['padding-d-scratch', 'padding-e-scratch']
        (self.root / 'lanes.json').write_bytes(encode([['unrelated', names[0]], [names[1]]]))
        jobs = []
        for name, order in zip(names, ('dense-first', 'padding-first')):
            output = '.neural/' + name
            args = ['src/submission_bench.py', self.work, output, '--lane', 'scratch', '--catalogue-padding',
                    '--parallel', '384', '--exe', 'exe', '--checkpoint', 'initial.pt', '--transfer',
                    '--seed', '53', '--pair', order]
            jobs.append(dict(name=name, args=args, outputs=[output]))
        (self.root / 'jobs.json').write_bytes(encode(dict(jobs=jobs, inputs=sha)))
        self.names = names

    def pack(self, mutate=None):
        lines = ['attempt ignored', 'padding-d-scratch completed 1 0 stale 1', 'attempt ' + str(self.attempt)]
        for slot, name in enumerate(self.names):
            output = '.neural/' + name
            result = dict(lane='scratch', device='cuda', pair=('dense-first', 'padding-first')[slot],
                          parent=self.pins['initial.pt'], workload=self.pins[self.work], simulator=self.pins['exe'],
                          seed=53, iterations=4, games_per_run=1728, runs=[], checkpoints=[])
            files = {'comparison.json': result}
            for i, pad in enumerate((bool(slot), not slot)):
                config = dict(checkpoint='initial.pt', exe='exe', workload=self.work, output=f'{output}/{i}',
                              workload_sha256=result['workload'], initial_sha256=result['parent'],
                              checkpoint_sha256=result['parent'], seed=53, iterations=4, start_iteration=0,
                              device='cuda', parallel=384, epochs=2, profile='manual-compact-6-pass',
                              resumable=True, stream_audit=True, persistent_audit=True, repair_mismatches=True,
                              transfer=True)
                if pad:
                    config['catalogue_padding'] = True
                files[f'{i}/args.json'] = config
                records, hashes = [], []
                elapsed = 0
                for j, spec in enumerate(deepcopy(self.rounds)):
                    key = f'{i}/{j:04d}'
                    files[key + '.json'] = dict(spec, parallel=384, forced_passes=True, live_ice=True,
                                                subroutines=True, captions=True, run_history=True,
                                                mode='policy', warmup=0)
                    files[key + '.choices.json'] = [[j, 2] for _ in range(432)]
                    verified = dict(streamed=True, replayed=[1], disputed=[1])
                    files[key + '.audit.json'] = dict(verified, checked=[
                        dict(deal=d, digest='a'*64, winner='runner', steps=3, passes=1) for d in range(432)])
                    files[key + '.pt'] = checkpoint(pad, j)
                    hashes.append(reader.digest(files[key + '.pt']))
                    seconds = (40 if not j else j*5) + slot + (0 if pad else 2)
                    elapsed += seconds
                    records.extend([dict(verified, verified=432),
                                    dict(iteration=j, teacher_free=True, games=432, decisions=432,
                                         rollout_sha256='a'*64, behavior_sha256='b'*64, forced_passes=432,
                                         corp_wins=0), *[dict(ppo=dict(steps=864, choices=432))]*2,
                                    dict(total_s=seconds, staging_s=1, epochs_s=[1, 1])])
                files[f'{i}.log'] = b'\n'.join(map(encode, records))
                result['checkpoints'].append(hashes)
                result['runs'].append(dict(games=1728, steps=5184, decisions=1728, catalogue_padding=pad,
                                           queued=False, replayed=4, disputed=4, iterations_s=elapsed,
                                           wall_s=elapsed+1, staging_s=4, ppo_s=8))
            dense, padded = sorted(result['runs'], key=lambda r: r['catalogue_padding'])
            result['baseline_over_padding'] = {k: dense[k]/padded[k] for k in ('iterations_s', 'wall_s', 'ppo_s')}
            if slot and mutate:
                mutate(files)
            sha = write_tar(self.attempt / f'{name}.tar.gz', files, output + '/')
            lines.extend([f'device {slot} {name} 1', f'{name} completed 1 0 {sha} 3'])
        lines.extend(['attempt another', 'padding-e-scratch completed 1 0 ignored 2'])
        self.log.write_text('\n'.join(lines), encoding='utf-8')

    def test_verified_pairs_and_warm_throughput_use_elapsed_time(self):
        self.pack()
        report = reader.report(self.attempt, self.log)
        first, second = report['devices']
        self.assertEqual(first['arms'][0]['mode'], 'dense')
        self.assertEqual(second['arms'][0]['mode'], 'padding')
        self.assertEqual(first['arms'][1]['cold']['seconds'], 40)
        self.assertEqual(first['arms'][1]['warm']['games_h'], 3600 * 1296 / 30)
        self.assertEqual(first['arms'][1]['process']['seconds'], 71)
        self.assertEqual(second['dense_over_padding']['warm'], 39 / 33)
        self.assertIn('Launch overlap is unknown', reader.render(report))

    def test_menu_comparison_requires_a_single_unambiguous_learner_treatment(self):
        import menu_pointer
        args = ['--menu-order', 'no-prefill-first']
        self.assertIs(reader.learner_bench(args), menu_pointer)
        for flag in ('--segment-order', '--combined-order', '--prefill-order', '--menu-order', '--socket-order'):
            with self.subTest(flag=flag), self.assertRaisesRegex(ValueError, 'Mixed learner'):
                reader.learner_bench(args + [flag, 'menu-first'])

    def test_consistent_drift_in_all_arms_still_fails_the_frozen_workload(self):
        from index_replicates import fingerprint
        self.pack()
        report = reader.report(self.attempt, self.log)
        reference = fingerprint([report[k] for k in ('pins', 'seed', 'games', 'rounds')])
        with patch.object(reader, 'LEARNER_REFERENCE', reference):
            reader.check_learner_reference(report)
            for field in ('seed', 'actions', 'storage'):
                changed = deepcopy(report)
                changed['rounds'][-1][field] = 'changed'
                with self.subTest(field=field), self.assertRaisesRegex(ValueError, 'Changed E269'):
                    reader.check_learner_reference(changed)

    def test_credit_charges_speculative_work_once_and_discards_it_on_repair(self):
        partial = dict(rollout_s=6., credit_s=2., staging_s=1., epochs_s=[3., 3.], save_s=1.,
                       total_s=16., peak_MiB=5000)
        first = dict(partial, early_credit_s=1., reused_credit=True)
        retry = dict(partial, early_credit_s=.5, reused_credit=False)
        accepted = dict(native_s=4., audit_s=.5, recovery_s=0., replayed=[], disputed=[])
        repaired = dict(accepted, recovery_s=1., replayed=[37], disputed=[37])
        summary = dict(overlap_credit=True, early_credit_s=1.5, reused_rounds=1, rollout_s=12.,
                       credit_s=4., save_s=2., native_s=8., audit_s=1., recovery_s=1., peak_MiB=5000)
        phases = reader.credit_times('overlap', summary, [first, retry], [accepted, repaired])
        self.assertEqual(phases['rollout_and_credit_s'], 16.)
        self.assertEqual(phases['early_credit_s'], 1.5)
        with self.assertRaisesRegex(ValueError, 'Reused credit'):
            reader.credit_times('overlap', summary, [first, first], [accepted, repaired])
        with self.assertRaisesRegex(ValueError, 'retirement'):
            reader.credit_times('overlap', summary, [first, retry], [accepted, dict(repaired, disputed=[])])
        serial = dict(summary, overlap_credit=False, early_credit_s=0., reused_rounds=0)
        reader.credit_times('serial', serial, [partial, partial], [accepted, repaired])
        with self.assertRaisesRegex(ValueError, 'Invalid early'):
            reader.credit_times('serial', serial, [partial, retry], [accepted, repaired])
        with self.assertRaisesRegex(ValueError, 'phase totals'):
            reader.credit_times('overlap', dict(summary, credit_s=5.5), [first, retry], [accepted, repaired])

    def test_ignore_receipts_for_other_attempts_and_reject_tampering(self):
        self.pack()
        path = self.attempt / f'{self.names[0]}.tar.gz'
        path.write_bytes(path.read_bytes() + b'extra')
        with self.assertRaisesRegex(ValueError, 'receipt digest'):
            reader.report(self.attempt, self.log)
        self.log.write_text(self.log.read_text().replace(self.attempt.name, 'unrelated'))
        with self.assertRaisesRegex(ValueError, 'Missing terminal'):
            reader.report(self.attempt, self.log)

    def test_late_round_must_match_across_devices_even_with_consistent_receipt(self):
        for message, mutate in [
                ('changed ordered inputs', lambda f: f['1/0003.json']['pairs'][-1][0].update(cards=dict(omega=2, alpha=1))),
                ('incomplete audit', lambda f: f['0/0002.audit.json']['checked'].pop()),
                ('changed actions', lambda f: f['0/0003.choices.json'][-1].reverse()),
                ('checkpoint digest mismatch', lambda f: f['comparison.json']['checkpoints'][1].reverse()),
                ('unexpected settings', lambda f: f['0/args.json'].update(seed=17))]:
            with self.subTest(reason=message), self.assertRaisesRegex(ValueError, message):
                self.pack(mutate)
                reader.report(self.attempt, self.log)

    def test_detect_changed_optimizer_storage_even_if_checkpoint_hash_updated(self):
        def change(files):
            files['1/0003.pt'] = checkpoint(False, 3, b'different moment')
            files['comparison.json']['checkpoints'][1][3] = reader.digest(files['1/0003.pt'])
        self.pack(change)
        with self.assertRaisesRegex(ValueError, 'round 3 changed storage'):
            reader.report(self.attempt, self.log)
