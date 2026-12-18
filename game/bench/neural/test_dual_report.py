"""Exercise E115 readback without GPUs, deserializing checkpoints or contacting storage."""
import hashlib
import io
import json
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dual_report as report


def encode(obj):
    return json.dumps(obj).encode()


class DualReportTest(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.attempt = self.root / 'attempt-good'
        self.attempt.mkdir()
        self.log = self.root / 'dual1.log'
        self.names = ['padding-b-scratch', 'padding-c-scratch']
        self.work = '.neural/submit-b-source/workload.json'
        workload = self.root / 'overlay' / self.work
        workload.parent.mkdir(parents=True)
        self.round = dict(seed='deals/0', games=2, parallel=1, pairs=[[1, 2], [3, 4]])
        workload.write_bytes(encode(dict(rounds=[self.round])))
        self.pins = {self.work: hashlib.sha256(workload.read_bytes()).hexdigest(),
                     'initial.pt': 'b'*64, 'exe': 'c'*64}
        (self.root / 'files.json').write_bytes(encode(self.pins))
        (self.root / 'lanes.json').write_bytes(encode([[name, 'next'] for name in self.names]))
        jobs = []
        for name in self.names:
            output = '.neural/' + name
            args = ['src/submission_bench.py', self.work, output, '--lane', 'scratch', '--catalogue-padding',
                    '--parallel', '2', '--exe', 'exe', '--checkpoint', 'initial.pt']
            jobs.append(dict(name=name, args=args, outputs=[output]))
        (self.root / 'jobs.json').write_bytes(encode(dict(jobs=jobs)))

    def pack(self, change=None):
        lines = ['attempt /other/attempt-old', 'attempt ' + str(self.attempt)]
        for slot, name in enumerate(self.names):
            output = '.neural/' + name
            evidence = dict(lane='scratch', device='cuda', workload=self.pins[self.work],
                            parent=self.pins['initial.pt'], simulator=self.pins['exe'], games_per_run=2, runs=[])
            payload = {'comparison.json': evidence}
            for i, pad in enumerate((False, True, True, False)):
                config = dict(workload=self.work, workload_sha256=self.pins[self.work], output=f'{output}/{i}',
                              checkpoint='initial.pt', checkpoint_sha256=self.pins['initial.pt'], exe='exe',
                              parallel=2, iterations=1, seed=17)
                if pad:
                    config['catalogue_padding'] = True
                payload[f'{i}/args.json'] = config
                payload[f'{i}/0000.json'] = dict(self.round, parallel=2)
                payload[f'{i}/0000.choices.json'] = [[1, 0, 1], [2]]
                payload[f'{i}/0000.audit.json'] = dict(streamed=True, replayed=[], disputed=[], checked=[
                    dict(deal=0, steps=5, passes=2, winner='corp'),
                    dict(deal=1, steps=2, passes=1, winner='runner')])
                payload[f'{i}/0000.pt'] = b'padding' if pad else b'dense'
                elapsed = 2 + slot + i
                stats = dict(games=2, decisions=3, steps=7, catalogue_padding=pad, queued=False, wall_s=elapsed + 1,
                             iterations_s=elapsed, ppo_s=1, staging_s=.1)
                evidence['runs'].append(stats)
                records = [dict(iteration=0, games=2, teacher_free=True, decisions=3, rollout_sha256='a'*64,
                                behavior_sha256='b'*64), dict(ppo=dict(choices=3)), dict(ppo=dict(choices=3)),
                           dict(total_s=elapsed, staging_s=.1, epochs_s=[.4, .6])]
                payload[f'{i}.log'] = b'\n'.join(map(encode, records))
            if slot and change:
                change(payload)
            archive = self.attempt / (name + '.tar.gz')
            with tarfile.open(archive, 'w:gz') as tar:
                for key, value in payload.items():
                    member = tarfile.TarInfo(output + '/' + key)
                    data = value if isinstance(value, bytes) else encode(value)
                    member.size = len(data)
                    tar.addfile(member, io.BytesIO(data))
            lines += [f'device {slot} {name} 100', f'{name} completed 1 0 {hashlib.sha256(archive.read_bytes()).hexdigest()} 110']
        self.log.write_text('\n'.join(lines))

    def test_process_vs_iteration_denominators_and_optional_overlap(self):
        self.pack()
        result = report.report(self.attempt, self.log)
        self.assertEqual(result['differences'], [])
        self.assertIsNone(result['telemetry'])
        self.assertEqual(result['games'], 2)
        self.assertIn('no additional independent', report.render(result))
        rows = result['devices'][0]['replicas']
        self.assertEqual([r['mode'] for r in rows], ['dense', 'padding', 'padding', 'dense'])
        self.assertEqual(rows[0]['iteration_games_h'], 3600)
        self.assertEqual(rows[0]['process_games_h'], 2400)
        self.assertEqual(rows[0]['iteration_voluntary_s'], 1.5)
        self.assertEqual(rows[0]['process_voluntary_s'], 1)
        self.assertEqual(result['devices'][0]['dense_over_padding']['iteration_s'], 1.)
        devices = {d: dict(name='RTX') for d in ('GPU-Z', 'GPU-A')}
        overlap = dict(samples=5, sampled_s=8, gpu={d: dict(util_pct=dict(mean=77)) for d in devices})
        (self.attempt / 'load-summary.json').write_bytes(encode(
            dict(samples=20, errors=1, devices=devices, overlap=overlap)))
        result = report.report(self.attempt, self.log)
        self.assertIn('5/20 polls', report.render(result))
        self.assertEqual(result['telemetry']['overlap'], overlap)

    def test_both_device_assignments_survive_a_shared_launch_line(self):
        self.pack()
        lines = self.log.read_text().splitlines()
        launches = [r for r in lines if r.startswith('device ')]
        rest = [r for r in lines if not r.startswith('device ')]
        self.log.write_text('\n'.join(rest + [''.join(reversed(launches))]))
        data = report.report(self.attempt, self.log)
        self.assertTrue(all(d['started_here'] for d in data['devices']))
        self.log.write_text(self.log.read_text().replace('100device 0', '100device 1'))
        with self.assertRaisesRegex(ValueError, 'Device lane mismatch'):
            report.report(self.attempt, self.log)

    def test_must_match_both_terminal_receipts_in_this_attempt(self):
        self.pack()
        lines = self.log.read_text()
        self.log.write_text(lines.replace('attempt-good', 'attempt-old'))
        with self.assertRaisesRegex(ValueError, 'Missing terminal'):
            report.report(self.attempt, self.log)
        self.log.write_text(lines.replace('completed', 'backed up', 1))
        with self.assertRaisesRegex(ValueError, 'Missing terminal'):
            report.report(self.attempt, self.log)
        self.log.write_text(lines)
        with (self.attempt / (self.names[1] + '.tar.gz')).open('ab') as tar:
            tar.write(b'corruption')
        with self.assertRaisesRegex(ValueError, 'digest mismatch'):
            report.report(self.attempt, self.log)

    def test_rejects_wrong_seed_unmatched_replica_truncation_and_unpinned_parent(self):
        for change in (lambda p: p['1/args.json'].update(seed=22),
                       lambda p: p['0/0000.json'].update(seed='other'),
                       lambda p: p['2/0000.choices.json'][0].pop(),
                       lambda p: p.update({'3/0000.choices.json': [[0, 0, 1], [2]]}),
                       lambda p: p['comparison.json'].update(parent='d'*64)):
            with self.subTest(change=change), self.assertRaises(ValueError):
                self.pack(change)
                report.report(self.attempt, self.log)

    def test_different_actions_across_devices_preserve_timing_but_report_first_difference(self):
        def change(payload):
            for i in range(4):
                payload[f'{i}/0000.choices.json'][0][1] = 2
        self.pack(change)
        data = report.report(self.attempt, self.log)
        self.assertEqual(data['differences'], ['actions'])
        self.assertEqual(data['first_action_difference'], dict(deal=0, choice=1, ordinals=[0, 2]))
        self.assertEqual(len(data['devices'][1]['replicas']), 4)

    def test_followed_lane_is_not_a_new_run_and_serialized_updates_must_match(self):
        self.pack(lambda p: p.update({'1/0000.pt': b'other', '2/0000.pt': b'other'}))
        self.log.write_text(self.log.read_text().replace('padding-c-scratch completed',
            'following padding-c-scratch restored markers 0 101\npadding-c-scratch completed'))
        data = report.report(self.attempt, self.log)
        self.assertEqual([d['started_here'] for d in data['devices']], [True, False])
        self.assertEqual(data['differences'], ['checkpoint_bytes'])
        self.assertEqual(data['devices'][1]['checkpoint_sha256'][1], report.digest(b'other'))
