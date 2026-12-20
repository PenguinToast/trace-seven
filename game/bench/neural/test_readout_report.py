"""Verify refill order, warm benchmark pairing, attribution and rejection of drift."""
from copy import deepcopy
from hashlib import sha256
from pathlib import Path
from struct import pack
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import readout_report as report


def expected(tag):
    return dict(audit=dict(games=432, complete=432, steps=350000, rows=180000, recovered=0,
                           unsupported=[], mismatched=[], regressions=[]),
                layout=dict(frames=1300, observations=180000, slots=30000000, dynamic=400,
                            ordered=179600, ordered_slots=29921000, wide=0),
                evidence=dict(answers=sha256(tag.encode()).hexdigest(), upload=2000000000, dynamic=3),
                coverage=dict(total=10000000, computed=1500000, packed=800, overflow=3), decisions=150000)


def examples():
    header = dict(devices=['gpu-a', 'gpu-b'], start_unix=10000.)
    ticks = [dict(t=t, gpu={device: dict(util_pct=0, power_w=40., memory_mib=100.)
                            for device in header['devices']}) for t in range(0, 520, 2)]
    records = {0: [], 1: []}
    for slot, letter in enumerate('ab'):
        for i in (0, 1):
            tag = letter+str(i)
            source = expected(tag)
            proof = dict(audit=dict(source['audit'], seconds=2., workload=tag+'-0000.json'),
                         layout=dict(source['layout'], guard_s=1., peak=17, sends=1000))
            evidence = dict(source['evidence'], behavior=sha256(('policy'+tag).encode()).hexdigest())
            start = 100.+260*i
            cursor = start+10
            passes = []
            # Make the cold pass favor the opposite actor. Change the baseline
            # on one device so averaging individual speedups would mislead.
            warm = [10.+2*slot, 8.]
            times = [[15., 20.]]+[warm]*4
            for pair, row in enumerate(times):
                for member in (0, 1):
                    arm = (slot+pair+member) % 2
                    wall = row[arm]
                    passes.append(dict(start=cursor, end=cursor+wall+1, arm=arm, wall_s=wall,
                                       evidence=evidence.copy()))
                    if pair:
                        for tick in ticks:
                            if cursor+2 <= tick['t']+100 < cursor+wall-1:
                                reading = tick['gpu'][header['devices'][slot]]
                                reading.update(util_pct=30+slot+20*arm, power_w=150., memory_mib=900.)
                    cursor += wall+3
            trial = dict(tag=tag, gpu=True, simulator=report.queue_streams.SIM, device=report.RUNTIME[0],
                         torch=report.RUNTIME[1], cuda=report.RUNTIME[2], peak_bytes=2**30, frames=1300,
                         proof=proof, evidence=evidence, coverage=source['coverage'], passes=passes,
                         seconds=times, ratio=warm[0]/warm[1])
            records[slot].append(dict(slot=slot, start=start, end=start+258., unix_start=9900.+start,
                                      unix_end=9900.+start+258., trial=trial))
    return records, header, ticks


class ReadoutReport(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.object(report, '_expected', expected))

    def test_dispatch_refills_lowest_empty_slot_and_omits_finished_games(self):
        tapes = [[1], [2, 3], [4], [5], [6, 7, 8], [9]]
        # Slots 0 and 2 refill together. After frame two, slot 0 takes the
        # last deal while slot 1 empties and slot 2 continues.
        self.assertEqual(report._draws(tapes, 3),
                         (sha256(pack('<9I', 1, 2, 4, 5, 3, 6, 9, 7, 8)).hexdigest(), 4))

    def test_only_warm_actor_windows_affect_ratio_and_device_samples(self):
        records, header, ticks = examples()
        before = deepcopy(records)
        result = report.analyze(records, header, ticks)
        self.assertEqual(records, before)
        combined = result['combined']
        self.assertEqual(combined['games'], 1728)
        self.assertEqual(combined['ratio'], 176/128)
        self.assertEqual(combined['packed']['decisions_s'], 4*600000/128)
        for slot, device in enumerate(result['devices']):
            for arm, level in zip(report.ARMS, [30, 50], strict=True):
                self.assertEqual(device['combined'][arm]['activity_pct'], level+slot)
                self.assertEqual(device['combined'][arm]['watts'], 150.)

    def test_reject_wrong_tape_partial_evidence_or_drift(self):
        for change in (lambda x: x.update(tag='b0'),
                       lambda x: x.update(simulator='1'*64),
                       lambda x: x['proof']['audit'].update(complete=431),
                       lambda x: x['proof']['layout'].update(wide=1),
                       lambda x: x['coverage'].update(overflow=2),
                       lambda x: x['evidence'].update(answers='2'*64),
                       lambda x: x['passes'][3]['evidence'].update(behavior='3'*64),
                       lambda x: x['passes'][4].update(arm=1),
                       lambda x: x['passes'][5].update(start=1.),
                       lambda x: x['passes'].pop(),
                       lambda x: x.update(ratio=1.)):
            records, header, ticks = examples()
            change(records[0][0]['trial'])
            with self.assertRaises(ValueError):
                report.analyze(records, header, ticks)

    def test_reject_wrong_device_missing_tape_and_absent_monitor(self):
        for change in (lambda r: r[1].pop(), lambda r: r[0][0].update(slot=1),
                       lambda r: r[0][1].update(unix_end=11111.)):
            records, header, ticks = examples()
            change(records)
            with self.assertRaises(ValueError):
                report.analyze(records, header, ticks)
        records, header, ticks = examples()
        with self.assertRaisesRegex(ValueError, 'Missing warm'):
            report.analyze(records, header, [ticks[0], ticks[-1]])


if __name__ == '__main__':
    unittest.main()
