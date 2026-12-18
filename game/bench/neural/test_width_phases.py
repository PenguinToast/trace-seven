"""Conservative phase attribution on both devices with independent startup gaps."""
import json
from pathlib import Path
import tempfile
import unittest

from gpu_load import METRICS
from training_phases import simultaneous, width_windows as windows


def log(rollout=20., ppo=20., save=1.):
    return [dict(ordinary_finishes={}, rollout_seconds=rollout), dict(ppo={}), dict(ppo={}),
            dict(iteration_seconds=rollout+ppo+save, ppo_seconds=ppo, save_seconds=save)]


class PhaseLoadTest(unittest.TestCase):
    def test_all_unobserved_time_can_fall_on_either_side_of_each_phase(self):
        block = dict(start=100., end=185.)
        spans = windows(log()*2, block)
        self.assertEqual([s['phase'] for s in spans], ['rollout', 'ppo']*2)
        self.assertAlmostEqual(spans[0]['start'], 103.012)
        self.assertAlmostEqual(spans[0]['end'], 119.995)
        self.assertAlmostEqual(spans[3]['start'], 164.001)
        self.assertAlmostEqual(spans[3]['end'], 180.9885)
        self.assertEqual(windows(log(), dict(start=100., end=165.)), [])
        for bad in (log()[:-1], log(0., -1.), log(ppo=float('nan')), log(90.)):
            with self.assertRaises(ValueError):
                windows(bad, block)

    def test_overlap_classifies_both_directions_and_excludes_edges_and_idle_polls(self):
        ids = ['A', 'B']
        slots = dict(first=0, second=1)
        rows = [dict(start_unix=100., devices=ids, interval=2., gated=True),
                dict(identity={uid: dict(uuid=uid) for uid in ids})]
        for t in (1, 5, 15, 20, 21, 22, 25, 30, 35, 40):
            rows.append(dict(t=t, gpu={uid: dict.fromkeys(METRICS, t) for uid in ids},
                             busy=[True, t != 35], container=dict(usage_usec=t*1_000_000)))
        block = dict(start=100., end=141.)
        trials = [dict(name=k, training=dict(blocks=[block])) for k in slots]
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'load.jsonl'
            path.write_text(''.join(json.dumps(r)+'\n' for r in rows))
            for a, b, kind in [(10., 20., 'ppo/rollout'), (20., 10., 'rollout/ppo')]:
                def spans(n):
                    return windows(log(n, 40.-n), block)
                report = simultaneous(path, slots, trials, dict(first=spans(a), second=spans(b)))
                self.assertEqual(report['total']['samples'], 7)
                self.assertEqual(report['unclassified'], 3)
                self.assertEqual(report['phases'][kind]['samples'], 1)
                self.assertEqual(report['phases'][kind]['gpu'][0]['util_pct']['mean'], 15.)
                self.assertEqual(report['phases']['rollout/rollout']['samples'], 1)
                self.assertEqual(report['phases']['ppo/ppo']['samples'], 2)
