"""Exercise native phase attribution on a tiny, already verified transcript."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from gpu_load import METRICS
from native_load import capture, measure, offsets


class NativeLoad(unittest.TestCase):
    def one(self, slot=0, i=0, *, count=3, slack=1., native=20., total=46., replayed=0):
        a = dict(workers=1, parallel=2, games=3, batches=count, max_batch=2, neural_steps=6, seconds=19.,
                 read_s=2., pack_s=3., inference_s=8., sample_record_s=4., upload_bytes=72, readback_bytes=40)
        times = dict(rollout_s=30., credit_s=2., early_credit_s=1., staging_s=3., epochs_s=[5., 5.],
                     save_s=1., total_s=total)
        logs = [dict(arena=a), dict(native_s=native, verified=3), times]
        files = {f'{i}.log': '\n'.join(map(json.dumps, logs)),
                 f'{i}/0000.choices.json': '[[1,0,0],[0],[1,0]]', f'{i}/0000.json': '{"parallel":2}'}
        start = 100. + i*50
        stamps = {f'{i}/args.json': start, f'{i}.log': start+46.+slack}
        return capture(files, stamps, slot, i, dict(mode='overlap', replayed=replayed, disputed=0,
                                                  process=dict(seconds=49.)))

    def test_speculative_credit_and_staging_do_not_extend_the_primary_rollout_or_epochs(self):
        r = self.one()
        self.assertEqual(r['spans'], [dict(phase='native', start=101., end=120.),
                                      dict(phase='ppo', start=136., end=145.)])
        self.assertEqual(r['sizes'], [2, 2, 2])
        for changes in (dict(replayed=1), dict(slack=-.2), dict(slack=5.), dict(total=45.),
                        dict(native=31.), dict(count=4)):
            with self.assertRaises(ValueError):
                self.one(**changes)

    def test_initial_delay_applies_once_and_counts_time_after_the_other_device_finishes(self):
        captures = [self.one(slot, i) for slot in range(2) for i in range(2)]
        baseline, later_a, later_b = offsets(captures)
        self.assertEqual((baseline['native_overlap_min_s'], baseline['native_overlap_max_s']), (38., 42.))
        for row in (later_a, later_b):
            self.assertEqual(row['extra_wall_s'], 18.)
            self.assertEqual((row['native_overlap_min_s'], row['native_overlap_max_s']), (2., 6.))

    def test_each_device_remains_measurable_when_the_other_phase_is_unknown(self):
        captures = [self.one(slot, i) for slot in range(2) for i in range(2)]
        for c in captures:
            c['mode'] = 'early' if c['slot'] != c['index'] else 'control'
        captures[2]['spans'][0]['start'] += 3.
        ids = ['GPU-a', 'GPU-b']
        rows = [dict(start_unix=100., t=.5, devices=ids, interval=2., gated=True),
                dict(identity={uid: dict(uuid=uid) for uid in ids})]
        for t in (3., 4., 10., 30., 40., 50., 60.):
            rows.append(dict(t=t, gpu={uid: dict.fromkeys(METRICS, t) for uid in ids},
                             busy=[True, True], container={}))
        with TemporaryDirectory() as folder:
            path = Path(folder) / 'load.jsonl'
            path.write_text(''.join(json.dumps(r)+'\n' for r in rows))
            data = measure(path, captures)
        self.assertEqual([s['native']['samples'] for s in data['slots']], [3, 2])
        self.assertEqual(data['phases']['native/native']['samples'], 2)
        self.assertEqual(data['phases']['ppo/ppo']['samples'], 1)
        self.assertEqual(data['unclassified'], 3)
        self.assertEqual(data['dispatch']['below64_rows'], 6)
        runs = data['runs']
        self.assertEqual([(r['mode'], r['activity']['native']['samples']) for r in runs],
                         [('control', 2), ('early', 1), ('early', 1), ('control', 1)])
        self.assertEqual([r['activity']['training']['samples'] for r in runs], [5, 1, 5, 1])
        self.assertEqual(runs[0]['activity']['native']['gpu']['util_pct']['mean'], 7)
        self.assertEqual(runs[2]['activity']['native']['gpu']['util_pct']['mean'], 10)
        self.assertIsNone(runs[1]['activity']['ppo']['gpu']['util_pct'])
        captures[-1]['sizes'] = [2, 1, 1, 2]
        with self.assertRaisesRegex(ValueError, 'dispatch'):
            measure(path, captures)
