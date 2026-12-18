"""Receipt tests use synthetic clocks. No training or device access."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import edge_results as reader
import index_replicates as index
from test_index_replicates import CHECKPOINT, log


def rows(slot=1):
    result = log(list(reader.ARMS))
    result[4]['iteration'] = slot
    for row in result[5:-1]:
        row.update(ppo_prefill=True, parameter_sha256='1'*64, optimizer_sha256='2'*64, probe_sha256='3'*64)
        if row['arm'] == 'edges':
            row.update(host_link_rows=3000, server_link_rows=9000, selector_bytes=12000*8,
                       link_elements=12000*48, dense_link_elements=48000*48)
    result[-1] = dict(warm_s=dict(padding=18., edges=12.), speedup=1.5)
    return result


def history(slot):
    evidence = rows(slot)
    return (index.fingerprint([evidence[4], evidence[3]]),
            index.fingerprint([evidence[5]['state_sha256'], evidence[5]['metrics']]))


class ResultsTest(unittest.TestCase):
    def setUp(self):
        pins = patch.object(index, 'MOVES', [history(0), history(1)])
        pins.start()
        self.addCleanup(pins.stop)

    def test_ratios_pair_opposite_orders_and_exclude_cold_runs(self):
        result = reader.benchmark(rows(), 1, CHECKPOINT)
        self.assertEqual(result['paired_speedups'], [2., 16/14])
        self.assertEqual(result['speedup'], 1.5)
        self.assertAlmostEqual(result['time_saved_pct'], 100 / 3)
        edge = result['arms']['edges']
        self.assertEqual((edge['prep_s'], edge['updates_s'], edge['seconds']), (2., 10., 12.))
        self.assertEqual((edge['routed_pct'], edge['selector_bytes']), (25., 96000))

    def test_rejects_drift_even_if_all_warm_trials_agree_or_claim_exactness(self):
        for changes in (dict(ppo_prefill=False), dict(cold=True), dict(arm='padding'),
                        dict(probe_sha256='f'*64), dict(optimizer_sha256='f'*64),
                        dict(parameter_sha256='f'*64), dict(selector_bytes=1), dict(link_elements=1),
                        dict(host_link_rows=999), dict(peak_mib=True)):
            data = rows()
            data[7].update(changes)
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                reader.benchmark(data, 1, CHECKPOINT)
        for position, change in ((3, dict(rollout_sha256='a'*64)), (2, dict(oom=1)), (1, dict(disputed=[8])),
                                 (-1, dict(speedup=2.))):
            data = rows()
            data[position].update(change)
            with self.subTest(change=change), self.assertRaises(ValueError):
                reader.benchmark(data, 1, CHECKPOINT)
        data = rows()
        for row in data[5:-1]:
            row['metrics'][1]['value_mse'] += 1
        with self.assertRaisesRegex(ValueError, 'historical dense'):
            reader.benchmark(data, 1, CHECKPOINT)

    def test_report_requires_both_jobs_and_plain_verified_captures(self):
        prefix = '.neural/time-a-source/bench/neural/'
        files = {prefix + k: '2'*64 for k in ('edge_scatter.py', 'index_bench.py', 'pack_bench.py',
                                               'model.py', 'learning.py', 'resident.py')}
        files.update({index.SOURCE + suffix: CHECKPOINT for suffix in ('.pt', '/0000.pt', '/0000.json', '/0001.json')})
        jobs = [dict(name=f'edges-a-{i}', outputs=[], args=[prefix + 'edge_scatter.py', index.SOURCE,
                     '--exe', '.neural/progress-e116b', '--iteration', str(i), '--device', 'cuda', '--runtime', 'bun',
                     '--audit-workers', '12', '--repeat', '2']) for i in (0, 1)]
        attempt = Path('cloud-edges-e254/attempt-1')
        hashes = {job['name']: str(i)*64 for i, job in enumerate(jobs)}
        with (patch.object(index, 'plan', return_value=(jobs, files, 'f'*64)),
              patch.object(index, 'receipts', return_value=hashes),
              patch.object(index, 'records', side_effect=lambda _, name, digest: rows(int(name[-1])))):
            data = reader.report(attempt, None)['devices']
            self.assertEqual([d['slot'] for d in data], [0, 1])
            jobs[1]['args'].extend(['--games', '4'])
            with self.assertRaises(ValueError):
                reader.report(attempt, None)
            jobs[1] = deepcopy(jobs[0])
            with self.assertRaises(ValueError):
                reader.report(attempt, None)


if __name__ == '__main__':
    unittest.main()
