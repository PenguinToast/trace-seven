"""Cross-check synchronization, speedup and telemetry on the trusted operator."""
from copy import deepcopy
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import eval_results as study
from eval_results import panels, plan, worker
from test_paired_panels import fixture, schedule


def arm(slot, order):
    job = worker.JOBS[slot]
    files, expected = fixture()
    with patch.dict(panels.ROWS, {job: expected}):
        rows = panels.verify_rows(job, files.__getitem__)
    output, phases, summaries = {}, [], {}
    for i, mode in enumerate(worker.ORDERS[order]):
        t = 5 + i*60
        clock = schedule(mode)
        for key in ('start', 'end'):
            clock[key] += t
        for key, interval in clock['children'].items():
            clock['children'][key] = [x+t for x in interval]
            output[mode+'/'+key+'/clock.json'] = json.dumps(clock['children'][key][1:3])
        summaries[mode] = panels.verify_clock(clock, mode)
        output[mode+'/panel-clock.json'] = json.dumps(clock)
        output.update({mode+'/'+key: value for key, value in files.items()})
        finish = clock['end']+1+slot
        phases.append(dict(mode=mode, arrived=t-3, start=t-1, unix_start=999+t, end=finish, unix_end=1000+finish))
    speed = summaries['serial']['seconds']/summaries['paired']['seconds']
    result = dict(version=1, slot=slot, job=job, device=worker.DEVICES[slot],
                  worker=plan.SCRIPTS['queue_eval.py'], adapter=plan.SCRIPTS['paired_panels.py'],
                  order=order, token=plan.ORDERS[order][1], weights=dict(zip(panels.PATHS.values(), panels.WEIGHTS[job])),
                  comparison=dict(job=job, **summaries, speedup=speed, **rows), phases=phases)
    output['report.json'] = json.dumps(result)
    return output, expected


def samples():
    ids = worker.DEVICES
    rows = [dict(devices=list(ids), start_unix=1000, interval=2), dict(identity={d: dict(uuid=d) for d in ids})]
    for t in range(0, 125, 2):
        gpu = {d: dict.fromkeys(study.gpu_load.METRICS, 55) for d in ids}
        rows.append(dict(t=t, busy=[True, True], gpu=gpu, container=dict(usage_usec=t*8e6, throttled_usec=0)))
    return rows


class DeviceReplay(unittest.TestCase):
    def test_verified_wall_includes_startup_and_the_later_exit_in_both_orders(self):
        for order in worker.ORDERS:
            clocks = []
            for slot, job in enumerate(worker.JOBS):
                files, expected = arm(slot, order)
                with patch.dict(panels.ROWS, {job: expected}):
                    clocks.append(study.verify(files, slot, order))
            report = study.paired(clocks, order, samples())
            self.assertEqual(report['speedup'], 51/32)
            self.assertEqual(report['paired']['warm_cpu_cores'], 8)
            self.assertEqual(report['serial']['devices'][1]['warm_activity_pct'], 55)
            incomplete = samples()
            for sample in incomplete[2:]:
                sample['busy'][0] = False
            with self.assertRaisesRegex(ValueError, 'telemetry'):
                study.paired(clocks, order, incomplete)
            first, second = worker.ORDERS[order]
            early = deepcopy(clocks)
            early[0][second]['arrived'] = early[0][first]['end'] + .25
            self.assertLess(early[0][second]['arrived'], early[1][first]['end'])
            self.assertEqual(study.paired(early, order, samples()), report)
            for lane, arrival in ((0, early[0][first]['end']-.1), (1, early[0][second]['start']+.1)):
                bad = deepcopy(early)
                bad[lane][second]['arrived'] = arrival
                with self.assertRaisesRegex(ValueError, 'barrier'):
                    study.paired(bad, order, samples())
            changed = deepcopy(clocks)
            changed[1][worker.ORDERS[order][1]]['arrived'] = 0.
            with self.assertRaisesRegex(ValueError, 'barrier'):
                study.paired(changed, order, samples())

    def test_worker_cannot_substitute_another_clock_or_speedup(self):
        files, expected = arm(0, 'serial-first')
        proof = json.loads(files['report.json'])
        proof['comparison']['speedup'] *= 2
        with patch.dict(panels.ROWS, {worker.JOBS[0]: expected}):
            for change in ({'report.json': json.dumps(proof)}, {'serial/direct/clock.json': '[0,1]'},
                           {'paired/cache/unknown.json': '{}'}):
                with self.assertRaises(ValueError):
                    study.verify(files | change, 0, 'serial-first')


if __name__ == '__main__':
    unittest.main()
