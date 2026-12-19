"""E520 offline acceptance tests using synthetic gate clocks and CUDA records."""
from copy import deepcopy
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mps_plan as plan
import mps_results as results
from test_duplex_clock import fixture
from test_guard_results import update


GPUS = ['GPU-abcdef12-3456-789a-bcde-f0123456789'+i for i in 'ab']
START = 1_800_000_000


def proof(slot, enabled, uuid):
    pid = 100 + 20*slot + 5*int(enabled)
    children = [dict(slot=i, pid=pid+i, mps=int(enabled), sms=128, driver=12080, uuid=uuid) for i in (0, 1)]
    return dict(uuid=uuid, enabled=enabled, children=children, clients=[pid, pid+1] if enabled else [],
                daemon=pid+2 if enabled else None, server=pid+3 if enabled else None, closed=True)


def sample(i, marker, cpu):
    row = update(None, i)
    routes = row['routes']
    del routes['host_guard']
    row['timing'].update(segment=marker['segment'], wall_s=marker['wall_s'], **marker['log'][0])
    if not cpu:
        row['timing']['peak_MiB'] = 2048
        row['match'].update(games=432, steps=16384, decisions=14000)
        for epoch in row['match']['ppo']:
            epoch.update(steps=16384, choices=14000,
                         padding={k: dict(live=n, allocated=n) for k, n in
                                  [('steps', 16384), ('board', 49152), ('actions', 32768)]})
        routes['ordered_ppo'].update(observations=16384,
                                     passes=[dict(forward=16, backward=16, board=49152, actions=32768)]*2)
        for p in routes['ordered_submit']['passes']:
            p.update(gathers=16, norm_groups=[16])
        routes['graphs'] = dict(oom=0, replays=64*(i+1), dynamic=0)
        routes['ordered_actor'] = dict(ordered=[16384, 14000], wide=[0, 0], dynamic=[0, 0],
                                       guard_s=.01, before=[64*i, 0, 0], frames=[64, 0, 0], discarded=[0, 0])
    return row


def phases(slot, offsets=(0, 100), *, cpu=False, uuid=None):
    mode = 'submit' if cpu else 'both'
    records = []
    for arm, offset in zip(results.trial.order(slot), offsets, strict=True):
        clock, files, _ = fixture()
        clock['unix_start'] += offset
        clock['unix_end'] += offset
        extra = 3 if arm == 'mps' else 1
        session = dict(start=clock['unix_start']-1, end=clock['unix_end']+extra,
                       seconds=clock['seconds']+1+extra,
                       proof=None if cpu else proof(slot, arm == 'mps', uuid or GPUS[slot]))
        lanes = []
        for j in (0, 1):
            updates = [sample(i, json.loads(files[f'lane{j}/{i:04d}.ready.json']), cpu)
                       for i in range(2 if cpu else 4)]
            lanes.append(dict(slot=j, mode=mode, updates=updates))
        records.append(dict(slot=slot, mode=mode, scheduling=arm, session=session, clock=clock, lanes=lanes))
    return records


def report(devices, ids=GPUS, ticks=None):
    """Mock only external inputs. Execute the real clock, telemetry, pairing and summary checks."""
    header = dict(devices=ids, start_unix=START, interval=2)
    if ticks is None:
        values = dict.fromkeys(results.activity.gpu_load.METRICS, 60)
        ticks = [dict(t=t, gpu=dict.fromkeys(ids, values), container={}) for t in range(-2, 502, 2)]
    jobs = [job['name'] for job in plan.jobs()[0]]
    reference = results.shared.comparable(phases(0)[0])
    with (patch.object(plan, 'build', return_value=dict(launch=plan.LAUNCH)),
          patch.object(results.index, 'receipts', return_value=dict.fromkeys(jobs, 'e'*64)),
          patch.object(results.index, 'records', side_effect=devices),
          patch.object(results.base, 'references', return_value={}),
          patch.object(results.shared, 'baseline', return_value=reference),
          patch.object(results.activity, 'read_trace', return_value=(header, ticks))):
        return results.report(plan.TARGET/'attempt')


@patch.object(results.base, 'expected', return_value=dict(workload='b'*64, inputs=['b'*64]*4))
class SchedulingResults(unittest.TestCase):
    def test_both_orders_and_setup_costs(self, _):
        data = report([phases(0), phases(1)])
        self.assertTrue(data['exact'])
        self.assertEqual(data['concurrent_span_s'], 184)
        self.assertEqual(data['comparisons']['seconds']['by_gpu'], [1., 1.])
        self.assertEqual(data['comparisons']['session_s']['ratio'], 94/96)
        self.assertEqual([d['order'] for d in data['devices']], [('ordinary', 'mps'), ('mps', 'ordinary')])

    def test_membership_and_device_identity(self, _):
        for invalid in (dict(clients=[]), dict(server=None), dict(closed=False), dict(enabled=False)):
            rows = phases(1)
            rows[0]['session']['proof'].update(invalid)
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                results.membership(1, rows, False, GPUS[1])
        with self.assertRaises(ValueError):
            results.membership(0, phases(0), False, GPUS[1])
        for key in ('driver', 'sms'):
            rows = phases(1)
            for child in rows[0]['session']['proof']['children']:
                child[key] -= 1
            with self.assertRaisesRegex(ValueError, 'capacity'):
                results.membership(1, rows, False, GPUS[1])
            for child in rows[1]['session']['proof']['children']:
                child[key] -= 1
            with self.assertRaisesRegex(ValueError, 'driver'):
                report([phases(0), rows])
        alias = GPUS[0].upper()
        with self.assertRaisesRegex(ValueError, 'distinct'):
            report([phases(0), phases(1, uuid=alias)], [GPUS[0], alias])

    def test_both_actual_training_intersections_need_samples(self, _):
        # Both B arms fall entirely into the gap between A arms. The
        # second case has a real first intersection but misses the second.
        for offsets in ((100, 200), (0, 200)):
            with self.assertRaisesRegex(ValueError, 'sampled training overlap'):
                report([phases(0, (0, 350)), phases(1, offsets)])
        # A fraction of a second of overlap falls between 2-second ticks.
        with self.assertRaisesRegex(ValueError, 'sampled training overlap'):
            report([phases(0, (0, 100)), phases(1, (0, 191.5))])

    def test_out_of_order_proof_and_clock_drift(self, _):
        rows = phases(1)
        for changed in (rows[::-1], rows[:1], phases(1, (0, 95))):
            with self.assertRaises(ValueError):
                results.membership(1, changed, False, GPUS[1])
        for key in ('start', 'seconds', 'end'):
            changed = deepcopy(rows)
            changed[0]['session'][key] += 2.
            with self.assertRaisesRegex(ValueError, 'timing'):
                results.membership(1, changed, False, GPUS[1])
        rows[1]['lanes'][0]['updates'][2]['routes']['replayed'] = [1]
        with self.assertRaisesRegex(ValueError, 'no repairs'):
            report([phases(0), rows])

    def test_common_drift_from_e470_and_one_arm_drift_cancel_every_speedup(self, _):
        for affected in ((0,), (1,), (0, 1)):
            rows = phases(1)
            for i in affected:
                rows[i]['lanes'][1]['updates'][3]['match']['tensors'] = 'f'*64
            data = report([phases(0), rows])
            self.assertFalse(data['exact'])
            self.assertEqual(bool(data['devices'][1]['drift']), len(affected) == 1)
            for comparison in data['comparisons'].values():
                self.assertEqual(comparison, dict(ratio=None, by_gpu=None))

    def test_cpu_smoke_checks_parity_without_claiming_gpu_membership(self, _):
        for slot in (0, 1):
            rows = phases(slot, cpu=True)
            checked = results.verify(slot, rows, cpu=True)
            self.assertEqual(checked['drift'], [])
            self.assertEqual(checked['vs_e470'], {})
            self.assertEqual(checked['metrics']['ordinary']['games'], 8)
            rows[0]['session']['proof'] = proof(slot, bool(slot), GPUS[slot])
            with self.assertRaisesRegex(ValueError, 'CPU'):
                results.verify(slot, rows, cpu=True)


if __name__ == '__main__':
    unittest.main()
