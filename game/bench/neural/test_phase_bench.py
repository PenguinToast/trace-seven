"""The overlap experiment may move whole phases, never individual training rows."""
from copy import deepcopy
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import phase_bench as bench
import phase_results
from gpu_load import METRICS


def case(mode, start):
    runs = []
    for slot, seed in enumerate(bench.SEEDS):
        r = bench.REFERENCE[seed]
        proof = dict(teacher_free=True, games=2048, choices=14, deals=[1, 2], rollouts=list(r[:2]),
                     snapshots=[['before', 'type'], [r[2], 'after']], metrics=r[4], graphs=r[3])
        phases = []
        for step in range(2):
            i = 2*step+slot
            offset = start + 1 + (10*i if mode == 'overlap' else 16*(2*slot+step))
            for label, t in zip(('rollout', 'collected', 'learning', 'saved'), (0, 9, 10, 15)):
                phases.append(dict(phase=label, clock=offset+t, order=i, reserved=100))
        runs.append(dict(seed=seed, proof=proof, phases=phases, peak_mib=6000))
    end = start + (47 if mode == 'overlap' else 65)
    return dict(start=start, end=end, unix_start=start+200, unix_end=end+200, mode=mode, runs=runs)


class SchedulingTests(unittest.TestCase):
    def test_phase_activity_excludes_boundaries_waits_and_idle_polls(self):
        ids = ['a', 'b']
        samples = [dict(devices=ids, gated=True, interval=1, start_unix=200),
                   dict(identity={k: dict(uuid=k) for k in ids})]
        for t in range(1, 48):
            gpu = {k: dict.fromkeys(METRICS, t if k == 'b' else 0) for k in ids}
            samples.append(dict(t=t, gpu=gpu, busy=[True, t != 12], container={}))
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / 'load.jsonl'
            path.write_text(''.join(json.dumps(row)+'\n' for row in samples))
            stats = phase_results.phase_load(path, case('overlap', 0), 1, 'phases')
            self.assertEqual({k: v['samples'] for k, v in stats.items()},
                             dict(rollout=13, both=8, learning=3))
            self.assertEqual(stats['both']['sampled_s'], 5)
            self.assertEqual(stats['learning']['gpu']['util_pct']['mean'], 43)
            self.assertNotIn('both', phase_results.phase_load(path, case('serial', 0), 1, 'phases'))

    @patch('phase_results.phase_load', return_value={})
    def test_only_opposite_phases_can_overlap_and_wait_time_counts(self, interiors):
        s, p = case('serial', 0), case('overlap', 66)
        self.assertEqual(bench.check_case(s), 0)
        self.assertEqual(bench.check_case(p), 15)
        with self.assertRaisesRegex(RuntimeError, 'historical'):
            bench.compare([s, p], False)
        pins = {k: (*v[:-1], bench.digest([1, 2])) for k, v in bench.REFERENCE.items()}
        with patch.object(bench, 'REFERENCE', pins):
            proof = bench.compare([s, p], False)
            rows = [s, p, dict(order='serial-first', cpu_smoke=False, verified=bench.digest(proof))]
            with patch.object(phase_results, 'slot_load', side_effect=[dict(sampled_s=62), dict(sampled_s=45)]):
                report = phase_results.summarize(rows, 'serial-first', 1, None)
                interiors.assert_called_with(None, p, 1, 'phases')
                self.assertEqual(report['ratio'], 65/47)
                self.assertEqual(report['results']['overlap']['games_h'], 4096*3600/47)
            with patch.object(phase_results, 'slot_load', return_value=dict(sampled_s=20)):
                with self.assertRaisesRegex(RuntimeError, 'activity samples'):
                    phase_results.summarize(rows, 'serial-first', 1, None)
            bad = deepcopy(rows)
            for record in bad[:2]:
                record['runs'][0]['phases'][3]['reserved'] = 10 * 2**30
            with patch.object(phase_results, 'slot_load', return_value=dict(sampled_s=62)):
                with self.assertRaisesRegex(RuntimeError, 'actor boundary'):
                    phase_results.summarize(bad, 'serial-first', 1, None)
            for k in ('metrics', 'graphs', 'deals', 'rollouts', 'snapshots'):
                bad = deepcopy(p)
                bad['runs'][1]['proof'][k] = ['changed', 'bytes']
                with self.subTest(field=k), self.assertRaisesRegex(RuntimeError, 'trajectory'):
                    bench.compare([s, bad], False)

    def test_reject_concurrent_collectors_learners_and_unaligned_monitors(self):
        for phase, t in [(0, 8), (2, 14)]:
            p = case('overlap', 0)
            if phase == 2:
                p['runs'][0]['phases'][3]['clock'] = 20.8
                t = 20.5
            p['runs'][1]['phases'][phase]['clock'] = t
            with self.assertRaisesRegex(RuntimeError, 'Concurrent'):
                bench.check_case(p)
        bad = case('overlap', 0)
        bad['unix_end'] += 2
        with self.assertRaisesRegex(RuntimeError, 'Inconsistent wall'):
            bench.check_case(bad)
