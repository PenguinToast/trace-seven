"""Exercise paired runs with actual CPU sampling, credit, resident PPO and saves."""
from contextlib import contextmanager, redirect_stderr, redirect_stdout
from copy import deepcopy
import io
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
import resident
import segment_bench as segment
import submission_bench as bench
import test_native_resume as fixture


@contextmanager
def simulator(manual, command, config, jobs, pool):
    # The external game engine is replaced by a two-seat manual wire tape.
    # Exercise real actor measurement, including the result-only final read.
    n = len(jobs)
    current = manual.spec.get('current_links', False)
    magic = native.POLICY_MAGIC + (28 if current else 16) + 3
    wire = io.BytesIO()
    for side in (0, 1):
        for row in fixture.seat(side, labels=False).rows:
            row[2] = -1
            payload = b''.join(native.ROW.pack(i, len(row)) + row.tobytes() for i in range(n))
            wire.write(native.HEADER.pack(magic, len(payload), n, 0) + payload)
    payload = b''.join(native.END.pack(i, 0, 10) + bytes(4) for i in range(n))
    wire.write(native.HEADER.pack(magic, len(payload), 0, n) + payload)
    wire.seek(0)
    driver = native.Driver(SimpleNamespace(stdin=io.BytesIO(), stdout=wire), jobs, n,
                           forced_passes=True, shadow=True, defer_hashes=True, live_ice=True,
                           subroutines=True, captions=True, run_history=True,
                           access_links=current, current_links=current)
    yield driver
    manual.trace = driver.trace
    manual.digests = [h.hexdigest() for h in driver.hashes]


class SegmentTest(unittest.TestCase):
    setUp = fixture.NativeResumeTest.setUp

    def pair(self, order, *, current=False, corrupt=False):
        parent = self.folder / 'parent.pt'
        net = native.Policy(fixture.SPEC, width=16, depth=2, mechanics=True)
        native.save(parent, net, native.native_optimizer(net, .001), 1, teacher_free=True)
        root = self.folder / order
        args = bench.arguments([str(self.workload), str(root), '--lane', 'scratch',
                                '--checkpoint', str(parent), '--transfer', '--exe', __file__,
                                '--parallel', '2', '--catalogue-padding', '--seed', '53',
                                '--segment-order', order, *(['--current-links'] if current else [])])
        spec = dict(fixture.SPEC, profile=native.history_profile(False, current, current) + '-pass')

        def launch(cmd, *, stdout, **kwargs):
            self.assertEqual(Path(cmd[3]).name, 'segment_bench.py')
            worker = native.arguments(cmd[5:])
            before = native.epoch, resident.Resident, resident.Resident.readout_layout
            log = io.StringIO()
            with redirect_stdout(log):
                segment.run(cmd[4], worker)
            self.assertEqual(before, (native.epoch, resident.Resident, resident.Resident.readout_layout))
            stdout.write(log.getvalue().encode())
            if corrupt and worker.output.name == '1':
                with (worker.output / '0001.pt').open('ab') as f:
                    f.write(b'different checkpoint')

        def verified(results, trace, digests, **kw):
            return [dict(deal=i, winner='corp', steps=10, passes=0, digest=h)
                    for i, h in enumerate(digests)]

        with (patch.object(bench.subprocess, 'run', side_effect=launch),
              patch.object(native, 'manual_schema', return_value=spec),
              patch.object(native.Manual, '__call__', simulator),
              patch('native_audit.StreamAudit') as audit, redirect_stdout(io.StringIO())):
            audit.return_value.__enter__.return_value.finish.side_effect = verified
            bench.benchmark(args)
        return json.loads((root / 'comparison.json').read_bytes())

    def test_same_stock_collection_and_checkpoint_bytes_for_each_order(self):
        for order in ('padding-first', 'segment-first'):
            with self.subTest(order=order):
                result = self.pair(order, current=order == 'segment-first')
                self.assertEqual(result['pair'], order)
                self.assertEqual(result['iterations'], 3)
                self.assertEqual(result['checkpoints'][0], result['checkpoints'][1])
                self.assertEqual(result['runs'][0]['mode'], order.removesuffix('-first'))
                base, trial = sorted(result['runs'], key=lambda r: r['mode'])
                self.assertEqual([r['actor']['mode'] for r in result['runs']], ['stock', 'stock'])
                self.assertEqual(base['actor']['dispatch'], trial['actor']['dispatch'])
                self.assertEqual(base['catalogue_reads'], [])
                self.assertEqual(trial['reused_rounds'], 3)
                self.assertEqual(len(trial['catalogue_reads']), 6)
                for reads in trial['catalogue_reads']:
                    for row in reads.values():
                        self.assertLess(row['live'], row['allocated'])
                        self.assertEqual(row['reduced'], row['live'])
                        self.assertGreater(row['segmented'], 0)
                for key, ratio in result['padding_over_segment'].items():
                    self.assertEqual(ratio, base[key] / trial[key])
                self.assertEqual(trial['staging_ppo_s'], trial['staging_s'] + trial['ppo_s'])
                for key in ['dispatch', 'graphs', 'volume']:
                    other = deepcopy(trial)
                    if key == 'dispatch':
                        other['actor']['dispatch'][1] = '0'*64
                    elif key == 'graphs':
                        other['graph_activity'].append(dict(dynamic=1))
                    else:
                        other['actor']['bands']['first_or_capture']['upload_bytes'] += 1
                    with self.assertRaises(ValueError):
                        segment.compare(base, other)

    def test_different_intermediate_update_aborts_before_comparison(self):
        with self.assertRaisesRegex(ValueError, 'Different checkpoint'):
            self.pair('segment-first', corrupt=True)
        self.assertFalse((self.folder / 'segment-first/comparison.json').exists())

    def test_routing_must_cover_both_passes_and_their_real_zero_ids(self):
        self.pair('padding-first')
        original = bench.records(self.folder / 'padding-first/1')
        self.assertEqual(len(segment.evidence(original, 'segment', 3, False)['catalogue_reads']), 6)
        for field in ('reduced', 'allocated', 'segmented', 'calls', 'selector_bytes'):
            with self.subTest(field=field):
                rows = deepcopy(original)
                last = [r['catalogue_reads'] for r in rows if 'catalogue_reads' in r][-1]
                last['actions'][field] = 0
                with self.assertRaises(ValueError):
                    segment.evidence(rows, 'segment', 3, False)
        with self.assertRaisesRegex(ValueError, 'Unexpected catalogue report'):
            segment.evidence(original, 'padding', 3, False)

    def test_invalid_combinations(self):
        base = ['work', 'out', '--lane', 'scratch', '--checkpoint', 'parent', '--exe', 'sim',
                '--segment-order', 'segment-first']
        for other in ([], ['--catalogue-padding', '--actor-order', 'stock-first']):
            with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                bench.arguments(base + other)


if __name__ == '__main__':
    unittest.main()
