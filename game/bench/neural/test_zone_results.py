"""Offline negative checks for the E274 dense reference and clock replays."""
from copy import deepcopy
import io
import json
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import index_replicates as index
from test_index_replicates import CHECKPOINT, log
import zone_plan
import zone_results as reader


def rows(slot):
    data = log(list(reader.ARMS))[:-1]
    data[4]['iteration'] = slot
    for row in data[5:]:
        row.update(ppo_prefill=True, parameter_sha256='1'*64, optimizer_sha256='2'*64, probe_sha256='3'*64)
    for row in data[-1:-3:-1]:
        data.append(dict(arm=row['arm'], metrics=deepcopy(row['metrics']), exact=True, state_sha256='e'*64,
                         clock='cuda', updates=24, observed_s=2., between_ms=40.,
                         phase_ms=dict.fromkeys(reader.PHASES, 150.)))
    for row in data[5:]:
        if row['arm'] == 'joint':
            row.update(joint=dict(calls=24, reads=48, pairs=24*23744, rows=24000))
    if slot:
        for i in range(5, len(data), 2):
            data[i], data[i+1] = data[i+1], data[i]
    data.append(dict(warm_s=dict(padding=18., joint=12.), speedup=1.5))
    return data


def history(slot):
    evidence = rows(slot)
    return (index.fingerprint([evidence[4], evidence[3]]),
            index.fingerprint([evidence[5]['state_sha256'], evidence[5]['metrics']]))


class Results(unittest.TestCase):
    def setUp(self):
        pin = patch.object(index, 'MOVES', [history(0), history(1)])
        pin.start()
        self.addCleanup(pin.stop)

    def test_opposite_orders_same_ratios_and_no_clock_or_cold_bias(self):
        for slot in (0, 1):
            result = reader.benchmark(rows(slot), slot, CHECKPOINT)
            self.assertEqual(result['paired_speedups'], [2., 16/14])
            self.assertEqual(result['speedup'], 1.5)
            self.assertEqual(result['arms']['padding']['epochs_s'], [8., 8.])
            self.assertEqual(result['arms']['joint']['warm_seconds'], [10, 14])
            self.assertEqual(result['arms']['joint']['clock']['phase_ms']['lookup'], 150.)
            self.assertEqual(result['joint']['pairs'], 24*23744)

    def test_incomplete_order_audit_update_and_clock_must_fail(self):
        for position, change in ((1, dict(verified=431)), (1, dict(replayed=[17])),
                                 (3, dict(behavior_sha256='7'*64)), (5, dict(arm='joint')),
                                 (6, dict(cold=False)), (7, dict(optimizer_sha256='a'*64)),
                                 (8, dict(probe_sha256='a'*64)), (9, dict(ppo_prefill=False)),
                                 (10, dict(exact=False)), (11, dict(updates=23)),
                                 (12, dict(state_sha256='2'*64)), (12, dict(between_ms=4000.)),
                                 (12, dict(clock='cpu')), (-1, dict(speedup=2.))):
            data = rows(0)
            data[position].update(change)
            with self.subTest(position=position, change=change), self.assertRaises(ValueError):
                reader.benchmark(data, 0, CHECKPOINT)
        for i in (6, 7, 10, 11):
            data = rows(0)
            data[i]['joint']['pairs'] -= 1
            with self.assertRaisesRegex(ValueError, 'joint coverage'):
                reader.benchmark(data, 0, CHECKPOINT)
        data = rows(1)
        data[-2]['phase_ms'].pop('lookup')
        with self.assertRaisesRegex(ValueError, 'CUDA intervals'):
            reader.benchmark(data, 1, CHECKPOINT)
        data = rows(1)
        for row in data[5:-1]:
            row['metrics'][1]['value_mse'] += .01
        with self.assertRaisesRegex(ValueError, 'historical dense'):
            reader.benchmark(data, 1, CHECKPOINT)

    def test_two_terminal_receipts_bound_to_distinct_devices_and_archives(self):
        jobs, lanes = zone_plan.jobs()
        self.assertNotIn('--reverse', jobs[0]['args'])
        self.assertEqual(jobs[1]['args'][-1], '--reverse')
        files = {index.SOURCE + k: CHECKPOINT for k in ('.pt', '/0000.pt')}
        with (TemporaryDirectory() as tmp, patch.object(zone_plan, 'verify', return_value={}),
              patch.object(zone_plan, 'read_plan', return_value=(dict(jobs=jobs), lanes, files))):
            attempt = Path(tmp) / zone_plan.TARGET.name / 'attempt-a'
            attempt.mkdir(parents=True)
            journal = [f'dual plan {attempt.parent.name} {zone_plan.LAUNCH}', f'attempt {attempt.as_posix()}']
            for slot, job in enumerate(jobs):
                name = job['name']
                path = attempt / (name + '.tar.gz')
                with tarfile.open(path, 'w:gz') as tar:
                    content = '\n'.join(map(json.dumps, rows(slot))).encode()
                    member = tarfile.TarInfo(f'reports/{name}.log')
                    member.size = len(content)
                    tar.addfile(member, io.BytesIO(content))
                journal.extend([f'device {slot} {name} 1', f'{name} completed 1 0 {index.digest(path.read_bytes())} 9'])
            controller = attempt / 'campaign.log'
            controller.write_text('\n'.join(journal))
            self.assertEqual([d['slot'] for d in reader.report(attempt)['devices']], [0, 1])
            controller.write_text('\n'.join(journal[:-1]))
            with self.assertRaises(ValueError):
                reader.report(attempt)
            controller.write_text('\n'.join(journal))
            path.write_bytes((attempt / (jobs[0]['name'] + '.tar.gz')).read_bytes())
            with self.assertRaises(ValueError):
                reader.report(attempt)


if __name__ == '__main__':
    unittest.main()
