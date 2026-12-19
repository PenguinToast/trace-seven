"""Boundary cases for attribution of native training and interleaved panels."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from gpu_load import METRICS
from native_activity import measure, panel_work, windows


class Activity(unittest.TestCase):
    def setUp(self):
        self.stamps = {'full/plan.json': 100, 'full/report.json': 110,
                       'direct/plan.json': 112, 'direct/report.json': 122,
                       'control/args.json': 124, 'control/0000.ready.json': 156,
                       'control/0001.ready.json': 188,
                       'control-after/plan.json': 190, 'control-after/report.json': 200,
                       'control-mid/plan.json': 202, 'control-mid/report.json': 212}
        timer = dict(rollout_s=13, credit_s=2, staging_s=1, epochs_s=[6, 7], save_s=1, total_s=30)
        self.files = {f'control/{i:04d}.ready.json': json.dumps(dict(
            log=[dict(native_s=10, verified=432, replayed=[8]), timer],
            wall_s=35+32*i, segment=1)) for i in range(2)}

    def test_each_receipt_bounds_only_its_update(self):
        w = windows(self.files, self.stamps, ['control'], 2)
        self.assertEqual((len(w['training']), len(w['panel'])), (1, 4))
        self.assertAlmostEqual(w['native'][0]['start'], 126.01)
        self.assertAlmostEqual(w['native'][0]['end'], 133.99)
        self.assertAlmostEqual(w['ppo'][1]['start'], 174.01)
        self.assertAlmostEqual(w['ppo'][1]['end'], 184.99)
        # Include polls outside all windows, on boundaries, in recovery and
        # with this GPU idle. The other GPU can be idle independently.
        ids = ['GPU-a', 'GPU-b']
        rows = [dict(start_unix=100., t=0., devices=ids, interval=2., gated=True),
                dict(identity={uid: dict(uuid=uid) for uid in ids})]
        for t in (1, 4, 11, 23, 27, 29, 30, 36, 46, 93, 109):
            rows.append(dict(t=t, gpu={uid: dict.fromkeys(METRICS, min(t, 100)) for uid in ids},
                             busy=[t != 30, False], container={}))
        with TemporaryDirectory() as folder:
            path = Path(folder)/'load.jsonl'
            path.write_text(''.join(json.dumps(row)+'\n' for row in rows))
            results = measure(path, 0, w)
        self.assertEqual([results[k]['samples'] for k in ('native', 'ppo', 'panel', 'training')], [1, 1, 3, 4])
        self.assertEqual(results['native']['gpu']['util_pct']['mean'], 29)

    def test_count_actual_control_games_and_require_every_challenger(self):
        files = {}
        arena = dict(seconds=1., batches=5, neural_steps=40, read_s=.3, pack_s=.1,
                     inference_s=.45, sample_record_s=.15)
        for panel in ('full', 'direct', 'control-after', 'control-mid'):
            for rival in ('guarded', 'past', 'medium', 'hard'):
                games = 2 if rival == 'hard' else 4
                warm = panel != 'full'
                records = [] if warm else [dict(arena=dict(arena, games=games))]
                records.extend([dict(arena=dict(arena, games=4)), dict(challenger_games=4,
                                control_games=games, control_cache_hits=games if warm else 0)])
                files[f'{panel}/{rival}.log'] = '\n'.join(map(json.dumps, records))
        work = panel_work(files, ['control'], 2)
        self.assertEqual(sum(r['cache_hits'] for r in work.values()), 42)
        self.assertEqual(sum(r['candidate']['games'] for r in work.values()), 64)
        self.assertEqual(sum(r['control']['games'] for r in work.values()), 14)
        files['direct/hard.log'] = files['direct/hard.log'].splitlines()[-1]
        with self.assertRaisesRegex(ValueError, 'Unexpected panel'):
            panel_work(files, ['control'], 2)

    def test_reject_clock_discontinuities_before_attribution(self):
        for key, value in (('control-after/plan.json', 185), ('control/0001.ready.json', 189)):
            with self.assertRaises(ValueError):
                windows(self.files, dict(self.stamps, **{key: value}), ['control'], 2)
        key = 'control/0001.ready.json'
        self.files[key] = json.dumps(dict(json.loads(self.files[key]), segment=2))
        with self.assertRaisesRegex(ValueError, 'Restarted'):
            windows(self.files, self.stamps, ['control'], 2)


if __name__ == '__main__':
    unittest.main()
