"""Offline E398 contrast and admission tests, no games or external model loading."""
from dataclasses import replace
import json
from pathlib import Path, PurePosixPath
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates
import curve_results as results
import duplex_worker
import queue_curve
from scorecard import FINAL, load
from test_dual_pair_report import write_tar
from test_scorecard import fixtures


def clock_fixture():
    info = dict(starts=[0, 0], rounds=40, serial=False, start=100., unix_start=1000.)
    files, runs, children = {}, {}, []
    for slot, lane in enumerate(results.LANES):
        events = []
        for i in range(40):
            index = i*2+slot
            t = 103. + index*10
            events.extend(dict(event=phase, index=index, clock=t+dt, reserved=1 << 30, wait_s=0.)
                          for phase, dt in zip(duplex_worker.PHASES, [0, 8, 9, 17], strict=True))
            timer = dict(total_s=15., rollout_s=8., credit_s=.5, staging_s=1.5, epochs_s=[2., 2.], save_s=1.)
            wall = t+16-info['start']
            files[f'{lane}/{i:04d}.ready.json'] = json.dumps(dict(segment=100., wall_s=wall, log=[timer]))
        runs[lane] = dict(games=17280, updates=40, epochs=2, decisions=30000, segments=1, wall_s=wall)
        children.append(dict(events=events, spawn=101., finished=t+18))
    clock = duplex_worker._timing(info, children, 915., 1815.)
    panels = [dict(name=k, start=916+i, end=917+i, unix_start=1816+i, unix_end=1817+i)
              for i, k in enumerate(results.PATHS)]
    return dict(clock=clock, resumed=False, panels=panels), files, runs


class CurveResults(unittest.TestCase):
    def test_worker_matches_the_plain_duplex_control_for_each_learner(self):
        plan = SimpleNamespace(TARGET=Path('.neural/cloud-curve-e398'), EXE='.neural/progress-e395',
                               ROUNDS=40, SEEDS=queue_curve.SEEDS, PLAN='p', LAUNCH='l')
        spec = results.protocol(plan)
        for job, seeds in queue_curve.SEEDS.items():
            queue = dict(args=['.neural/'+job], worker='sha', torch='version')
            for slot, seed in enumerate(seeds):
                name = f'lane{slot}'
                workload = name+'-workload.json'
                hashes = {k: k for k in ['experiment.json', 'scratch.pt', workload]}
                actual, settings = bounded_replicates.worker(queue, hashes, name, seed,
                                                            protocol=spec, workload=workload)
                with patch.object(queue_curve.driver, 'ROUNDS', 40):
                    cmd = queue_curve.driver.command(PurePosixPath(queue['args'][0]), slot, seed, plan.EXE, False)
                self.assertEqual(actual['args'], cmd)
                self.assertTrue(settings['ppo_no_prefill'])
                self.assertNotIn('runner_critic', settings)
                self.assertEqual(settings['epochs'], 2)

    def test_comparisons_follow_checkpoint_age_not_evaluation_order(self):
        def panel(loss):
            settings, games, _ = load(list(fixtures(12, FINAL, transfer_loss=loss)), 0, 12, False)
            return settings, games

        good, weak = panel(False), panel(True)
        panels = {'direct': weak, 'lane0-40': good, 'lane1-40': weak, 'lane0-16': weak, 'lane1-16': good}
        gain, loss, same = (list(results.heads.compare(*pair))
                            for pair in ((weak, good), (good, weak), (weak, weak)))
        recorded = {'16': dict(lane0=same, lane1=gain), '40': dict(lane0=gain, lane1=same),
                    '16_to_40': dict(lane0=gain, lane1=loss)}
        rows = results.compare(panels, recorded, (541, 547))
        self.assertEqual(len(rows), 24)
        for seat in ('corp', 'runner'):
            for r in [x for x in rows if x['seat'] == seat]:
                k = r['opponent']
                self.assertEqual(r['games'], {'transfer': 36, 'medium+guarded': 24}.get(k, 12))
                expected = 0 if k == 'hard' else 200/3
                self.assertAlmostEqual(r['pp'], expected if r['seed'] == 541 else -expected)
                self.assertAlmostEqual(r['from_direct_40']['pp'] - r['from_direct_16']['pp'], r['pp'])
        recorded['16_to_40']['lane1'] = gain
        with self.assertRaises(ValueError):
            results.compare(panels, recorded, (541, 547))

    def test_80_updates_count_once_with_no_panels_or_restarted_clocks(self):
        study, files, runs = clock_fixture()
        stats = results.timing(study, files, runs)
        self.assertEqual((stats['games'], stats['seconds'], stats['overlap_s']), (34560, 815., 79*7.))
        study['panels'][0]['start'] = 914.
        with self.assertRaises(ValueError):
            results.timing(study, files, runs)
        study['panels'][0]['start'] = 916.
        study['clock']['runs'][0]['start_iteration'] = 1
        with self.assertRaises(ValueError):
            results.timing(study, files, runs)
        study['resumed'] = True
        self.assertIsNone(results.timing(study, files, runs))

    def test_repeated_seed_and_restarted_pooled_rates_rejected(self):
        devices = []
        for job, seeds in queue_curve.SEEDS.items():
            pins = {k: job+k for k in results.LANES}
            devices.append(dict(initial='common', seeds=seeds, controls={k: job+k for k in FINAL},
                                openings={k: dict.fromkeys(('rollout', 'actions', 'behavior'), v)
                                          for k, v in pins.items()}, endpoints=pins, resumed=False,
                                midpoints={k: v+'-16' for k, v in pins.items()},
                                totals=dict(games=34560, seconds=1600),
                                training={k: dict(decisions=10) for k in pins}))
        self.assertEqual(results.summarize(devices)['pooled']['games'], 69120)
        devices[0].update(resumed=True, totals=None)
        self.assertIsNone(results.summarize(devices)['pooled'])
        devices[1]['openings']['lane1']['actions'] = devices[0]['openings']['lane0']['actions']
        with self.assertRaises(ValueError):
            results.summarize(devices)

    def test_only_curve_workloads_get_larger_metric_budget(self):
        with tempfile.TemporaryDirectory() as root:
            tar = Path(root)/'curve-a.tar.gz'
            job = dict(name='curve-a', outputs=['.neural/curve-a', '.neural/curve-a-controls'])
            data = bytes((8 << 20)+1)
            for key in ('lane0-workload.json', 'lane1-workload.json', 'lane0/args.json'):
                sha = write_tar(tar, {'reports/curve-a.log': b'ok', '.neural/curve-a/'+key: data})
                with self.assertRaises(ValueError):
                    results.heads.read_archive(tar, job, sha, extended=True)
                if key.endswith('args.json'):
                    with self.assertRaises(ValueError):
                        results.heads.read_archive(tar, job, sha, extended=True, curve=True)
                else:
                    files, _ = results.heads.read_archive(tar, job, sha, extended=True, curve=True)
                    self.assertEqual(files[key], data)


if __name__ == '__main__':
    unittest.main()
