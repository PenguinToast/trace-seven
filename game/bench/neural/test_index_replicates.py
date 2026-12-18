"""Synthetic CPU-only receipt, replay, paired timing and drift checks."""
import io
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import index_replicates as reader


ARMS = ['dense', 'padding', 'links', 'links-padding']
PREFILL = ['dense', 'padding', 'padding-no-prefill']
CHECKPOINT = 'a' * 64


def log(variants=ARMS):
    # Large cold values, unequal warm denominators and reversed first warm
    # order separate the median time ratio from a mean of the two ratios.
    header = [
        dict(arena=dict(games=432, parallel=384, steps=18000, neural_steps=10000)),
        dict(verified=432, streamed=True, disputed=[], replayed=[]), dict(oom=0),
        dict(iteration=0, games=432, teacher_free=True, decisions=8000, corp_wins=200,
             rollout_sha256='b' * 64, behavior_sha256='c' * 64, forced_passes=8000),
        dict(checkpoint=CHECKPOINT, profile='manual-compact-6-pass', iteration=1, batch=1024,
             games=432, epochs=2, device='cuda', bf16=True, seed=17, length=16, lr=3e-6,
             initial_state='d' * 64)]
    for i, arms in enumerate([variants, variants[::-1], variants]):
        for a in arms:
            t = [90, 20, 16][i] if a != variants[-1] else [100, 10, 14][i]
            metrics = [dict(steps=10000, choices=8000, policy_loss=-.01, value_mse=.02, entropy=.6,
                            change_loss=.03, behavior_kl=.0001, clip_fraction=.002,
                            padding={k: dict(live=10000, allocated=12000, multiple=1.2)
                                     for k in ('steps', 'board', 'actions')}) for _ in range(2)]
            r = dict(arm=a, cold=i == 0, seconds=t, prep_s=2, epochs_s=[(t-2)/2]*2,
                     rows_s=20000/t, choices_s=16000/t, peak_mib=1200, metrics=metrics,
                     max_abs_delta=dict(parameter=0, optimizer=0, probe=0), state_sha256='e'*64, exact=True)
            if a.startswith('links') or a == 'incidence-padding':
                r.update(host_link_rows=3000, server_link_rows=9000,
                         dense_link_elements=48000*16, link_elements=12000*16)
            header.append(r)
    elapsed = dict.fromkeys(variants, 18)
    elapsed[variants[-1]] = 12
    header.append(dict(warm_seconds=elapsed, warm_prep_s=dict.fromkeys(variants, 2),
                       warm_updates_s={a: n-2 for a, n in elapsed.items()}, exact=dict.fromkeys(variants, True),
                       speedup={a: 18/n for a, n in elapsed.items()}))
    return header


def check(rows):
    return reader.benchmark(rows, 1, CHECKPOINT, ARMS)


def prefill_log():
    rows = log(PREFILL)
    for r in rows[5:-1]:
        r.update(ppo_prefill=r['arm'] != 'padding-no-prefill',
                 parameter_sha256='1' * 64, optimizer_sha256='2' * 64, probe_sha256='3' * 64)
    return rows


class IndexTests(unittest.TestCase):
    def test_prefill_keeps_both_controls_and_requires_plain_exact_job(self):
        bench = '.neural/test/bench/neural/'
        files = {bench + f: '3' * 64 for f in ('index_bench.py', 'pack_bench.py', 'model.py', 'learning.py')}
        files.update({reader.SOURCE + s: CHECKPOINT for s in ('.pt', '/0000.pt', '/0000.json', '/0001.json')})
        jobs = [dict(name=name, outputs=[], args=[bench + 'index_bench.py', reader.SOURCE,
                     '--iteration', str(i), '--require-exact', '--arms', *PREFILL[1:]])
                for i, name in enumerate(('a', 'b'))]
        rows = prefill_log()
        rows[7]['peak_mib'] = 1510
        first = prefill_log()
        first[4]['iteration'] = 0
        with patch.object(reader, 'plan', return_value=(jobs, files, 'test')), \
             patch.object(reader, 'receipts', return_value={'a': '5'*64, 'b': '6'*64}), \
             patch.object(reader, 'records', side_effect=lambda _, name, sha: first if name == 'a' else rows):
            devices = reader.report(Path('fixture/attempt'), None)['devices']
            self.assertEqual([r['slot'] for r in devices], [0, 1])
            self.assertEqual(devices[1]['reference'], 'padding')
            arms = devices[1]['arms']
            self.assertEqual([arms[k]['ppo_prefill'] for k in PREFILL], [True, True, False])
            candidate = arms[PREFILL[-1]]
            self.assertEqual(candidate['peak_mib'], 1510)
            self.assertEqual(candidate['paired_speedups'], [2., 16/14])
            self.assertTrue(candidate['exact'])
            self.assertEqual(candidate['vector_hashes'], arms['dense']['vector_hashes'])
            for flag in ('--profile-batches=2', '--nvtx-update'):
                jobs[0]['args'].insert(2, flag)
                with self.assertRaisesRegex(ValueError, 'unprofiled'):
                    reader.report(Path('fixture/attempt'), None)
                jobs[0]['args'].pop(2)
            jobs[0]['args'].remove('--require-exact')
            with self.assertRaisesRegex(ValueError, 'exact'):
                reader.report(Path('fixture/attempt'), None)

    def test_prefill_requires_correct_settings_and_vectors_even_when_cold(self):
        for i, key, value in [(5, 'ppo_prefill', False), (6, 'ppo_prefill', 1), (7, 'ppo_prefill', True),
                              (8, 'ppo_prefill', 0), (11, 'profiled', 1), (12, 'peak_mib', 8.5),
                              (13, 'probe_sha256', '4' * 64)]:
            rows = prefill_log()
            rows[i][key] = value
            with self.subTest(i=i, key=key), self.assertRaises(ValueError):
                reader.benchmark(rows, 1, CHECKPOINT, PREFILL)
        rows = prefill_log()
        del rows[7]['optimizer_sha256']
        with self.assertRaises(ValueError):
            reader.benchmark(rows, 1, CHECKPOINT, PREFILL)
        arms = ['dense', PREFILL[-1]]
        with self.assertRaisesRegex(ValueError, 'controls'):
            reader.benchmark(log(arms), 1, CHECKPOINT, arms)
        rows = prefill_log()
        rows[-1]['exact']['padding'] = 1
        with self.assertRaisesRegex(ValueError, 'summary'):
            reader.benchmark(rows, 1, CHECKPOINT, PREFILL)

    def test_prefill_rejects_repeatable_drift_even_when_disclosed(self):
        rows = prefill_log()
        for r in rows[5:-1]:
            if not r['ppo_prefill']:
                r.update(probe_sha256='4' * 64, exact=False)
                r['max_abs_delta']['probe'] = 1e-9
        rows[-1]['exact'][PREFILL[-1]] = False
        with self.assertRaisesRegex(ValueError, 'drifted'):
            reader.benchmark(rows, 1, CHECKPOINT, PREFILL)

    def test_only_two_warm_passes_include_staging_and_compare_against_padding(self):
        result = check(log())
        self.assertEqual(result['reference'], 'padding')
        r = result['arms']['links-padding']
        self.assertEqual(r['paired_speedups'], [2., 16/14])
        self.assertEqual(r['throughput_gain_pct'], 50.)
        self.assertAlmostEqual(r['time_saved_pct'], 100/3)
        self.assertEqual(r['seconds_saved'], 6)
        self.assertEqual(r['updates_s'], 10)
        self.assertIsNone(r['probe_hash_equal_reference'])

    def test_drift_reported_relative_to_dense_and_not_hidden_by_worker_flag(self):
        rows = log()
        for row in rows:
            if row.get('arm') == 'links':
                row['max_abs_delta']['probe'] = .01
        self.assertEqual(check(rows)['arms']['links']['max_abs_delta_vs_dense']['probe'], .01)
        rows[7]['max_abs_delta']['parameter'] = .01
        with self.assertRaisesRegex(ValueError, 'Conflicting'):
            check(rows)

    def test_link_channels_must_agree_on_width_even_when_repeats_match(self):
        rows = log()
        # The actual Links captures have 48 elements per message, despite
        # the fresh-init width option in the packaged native argument file.
        for row in rows:
            if 'link_elements' in row:
                row['link_elements'] *= 3
                row['dense_link_elements'] *= 3
        self.assertEqual(check(rows)['arms']['links-padding']['link_elements'], 12000 * 48)
        for row in rows:
            if 'link_elements' in row:
                row['link_elements'] += 12000
        with self.assertRaisesRegex(ValueError, 'link counts'):
            check(rows)

    def test_bands_checks_padding_within_its_own_schedule(self):
        arms = ['dense', 'padding', 'pass-six', 'pass-six-padding']
        rows = log(arms)
        for r in rows[5:-1]:
            band = r['arm'].startswith('pass-six')
            r['verified_order'] = 'pass-six' if band else 'dense'
            if band:
                r.update(state_sha256='9'*64, exact=False)
                r['max_abs_delta']['parameter'] = .001
                rows[-1]['exact'][r['arm']] = False
        rows[-1]['padding_speedup'] = {'dense': 1., 'pass-six': 1.5}
        result = reader.benchmark(rows, 1, CHECKPOINT, arms)
        self.assertFalse(result['arms']['pass-six-padding']['state_and_metrics_equal_dense'])
        rows[8]['state_sha256'] = '2'*64
        with self.assertRaisesRegex(ValueError, 'within-schedule'):
            reader.benchmark(rows, 1, CHECKPOINT, arms)

    def test_incidence_reference_is_bounded_and_saves_separate_probe_hash(self):
        arms = ['dense', 'links-padding', 'incidence-padding']
        rows = log(arms)
        for r in rows[5:-1]:
            for k in reader.VECTOR:
                r[k + '_sha256'] = '8'*64
        result = reader.benchmark(rows, 1, CHECKPOINT, arms)
        self.assertEqual(result['reference'], 'links-padding')
        self.assertTrue(result['arms']['incidence-padding']['probe_hash_equal_reference'])
        rows[7]['max_abs_delta']['probe'] = .03
        with self.assertRaisesRegex(ValueError, 'vector hash'):
            reader.benchmark(rows, 1, CHECKPOINT, arms)

    def test_pointer_sweep_checks_coverage_and_reports_probe_only_drift(self):
        arms = ['dense', 'padding', *reader.POINTERS]
        rows = log(arms)
        for r in rows[5:-1]:
            for key in reader.VECTOR:
                r[key + '_sha256'] = '8' * 64
            if r['arm'] in reader.POINTERS:
                r['pointer_reads'] = dict(pointers=0 if r['arm'] == 'padding-prior' else 48000,
                                          prior=0 if r['arm'] == 'padding-pointers' else 24000)
            if r['arm'] == 'padding-both':
                r['probe_sha256'] = '9' * 64
                r['max_abs_delta']['probe'] = 1e-8
                r['exact'] = False
        rows[-1]['exact']['padding-both'] = False
        result = reader.benchmark(rows, 1, CHECKPOINT, arms)
        self.assertEqual(result['reference'], 'padding')
        both = result['arms']['padding-both']
        self.assertFalse(both['exact'])
        self.assertTrue(both['state_and_metrics_equal_reference'])
        self.assertFalse(both['probe_hash_equal_reference'])
        self.assertEqual(both['max_abs_delta_vs_dense']['probe'], 1e-8)
        self.assertEqual(both['paired_speedups'], [2., 16/14])
        for row, key, bad in [(5, 'pointer_reads', {}), (7, 'pointer_reads', dict(pointers=47999, prior=0)),
                              (8, 'optimizer_sha256', 'invalid'), (9, 'exact', True),
                              (10, 'probe_sha256', '1' * 64)]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                reader.benchmark([r if i != row else {**r, key: bad}
                                  for i, r in enumerate(rows)], 1, CHECKPOINT, arms)

    def test_two_board_reads_must_cover_every_sequence_and_source_slot(self):
        arms = ['dense', 'padding', 'pooled-padding']
        rows = log(arms)
        coverage = dict(calls=48, observations=48000, source_rows=96000,
                        dense_macs=2 * 192 * 200 * 96000, pooled_macs=2 * 8 * 192 * 208 * 48000)
        for trial in rows[5:-1]:
            trial.update(parameter_sha256='1' * 64, optimizer_sha256='2' * 64, probe_sha256='3' * 64)
            if trial['arm'] == 'pooled-padding':
                trial['cross_reads'] = coverage.copy()
        result = reader.benchmark(rows, 1, CHECKPOINT, arms)
        self.assertEqual(result['arms']['pooled-padding']['cross_reads'], coverage)
        for i, data in [(5, coverage), (7, dict(coverage, source_rows=0)), (8, dict(coverage, calls=46)),
                        (13, dict(coverage, pooled_macs=0))]:
            with self.assertRaises(ValueError):
                reader.benchmark([dict(r, cross_reads=data) if j == i else r for j, r in enumerate(rows)],
                                 1, CHECKPOINT, arms)

    def test_wrong_population_source_repeat_and_timing_rejected(self):
        for i, field, value in [(1, 'disputed', [27]), (3, 'teacher_free', False),
                                (4, 'iteration', 0), (4, 'checkpoint', 'b'*64),
                                (9, 'arm', 'dense'), (10, 'cold', True),
                                (9, 'prep_s', 4), (14, 'rows_s', 1),
                                (9, 'state_sha256', 'f'*64), (9, 'link_elements', 42)]:
            with self.subTest(field=field):
                rows = log()
                rows[i][field] = value
                with self.assertRaises(ValueError):
                    check(rows)
        rows = log()
        rows[-1]['warm_seconds']['padding'] = 999
        with self.assertRaisesRegex(ValueError, 'summary'):
            check(rows)

    def test_only_exact_terminal_attempt_in_mixed_encoding_log(self):
        with TemporaryDirectory() as tmp:
            file = Path(tmp) / 'controller.log'
            attempt = Path(tmp) / 'queue' / 'attempt-real'
            stale = b'previous \x96 report\ndual plan queue sha\nattempt attempt-old\na completed 1 0 ' + b'1'*64 + b' 9\n'
            launch = b'attempt X:\\queue\\attempt-real\ndevice 0 a 2device 1 b 2\n'
            a, b = ('a'*64, 'b'*64)
            valid = stale + launch + f'a completed 1 0 {a} 3\nb completed 1 0 {b} 4\n'.encode()
            file.write_bytes(valid)
            self.assertEqual(reader.receipts(file, attempt, 'sha', ['a', 'b']), dict(a=a, b=b))
            for bad in (valid.replace(b'device 0 a', b'device 1 a'), valid.replace(b'queue sha', b'queue wrong'),
                        valid.replace(b'a completed 1 0 a', b'dual plan other sha\na completed 1 0 a'),
                        valid.replace(b'b completed', b'a completed')):
                file.write_bytes(bad)
                with self.assertRaises(ValueError):
                    reader.receipts(file, attempt, 'sha', ['a', 'b'])

    def test_check_compressed_bytes_and_only_accept_one_regular_job_log(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            path = folder / 'job.tar.gz'
            for extra in (False, True):
                with tarfile.open(path, 'w:gz') as tar:
                    for _ in range(1 + extra):
                        record = tarfile.TarInfo('reports/job.log')
                        record.size = 3
                        tar.addfile(record, io.BytesIO(b'{}\n'))
                with self.assertRaises(ValueError):
                    reader.records(folder, 'job', '0'*64)
                sha = reader.digest(path.read_bytes())
                if extra:
                    with self.assertRaises(ValueError):
                        reader.records(folder, 'job', sha)
                else:
                    self.assertEqual(reader.records(folder, 'job', sha), [{}])


if __name__ == '__main__':
    unittest.main()
