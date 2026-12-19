"""Queue and archive checks for the ordered two-pass duration study."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ordered_curve_plan as plan
import ordered_curve_results as results
import queue_ordered_curve as driver
import retire_rounds


def marker(mode='none'):
    width = 270 if mode == 'dense' else 40
    peak = 32 if mode == 'links' else 9
    counts = dict(forward=1, backward=1, board=16*width, actions=64)
    record = dict(observations=14, passes=[counts, counts], peaks=[3, peak],
                  maxima=[width, 4], fallback=mode)
    padding = dict(steps=dict(allocated=16, live=14), board=dict(allocated=16*width, live=2*width),
                   actions=dict(allocated=64, live=35))
    epoch = dict(ppo=dict(steps=14, choices=12, padding=padding))
    timer = dict(ordered_ppo=record, ppo_no_prefill=True, epochs_s=[2., 3.], rollout_s=7.,
                 staging_s=1., save_s=.5, credit_s=.5, total_s=14.)
    return dict(log=[dict(verified=2), dict(iteration=1, decisions=12), epoch, epoch, timer])


class OrderedCurveTest(unittest.TestCase):
    def test_new_queue_preserves_inputs_and_separates_deals(self):
        source = [dict(args=[plan.PREFIX+'native_trial.py', '.neural/'+name, '--curve-rounds', '40',
                             '--scratch', 'p', '--past', 'r', '--exe', plan.original.EXE])
                  for name in plan.original.SEEDS]
        a, b = plan.jobs(source)
        for job in (a, b):
            self.assertEqual(job['args'][2:], ['--ordered-curve', '40', '--scratch', 'p',
                                                '--past', 'r', '--exe', plan.EXE])
            self.assertEqual(job['outputs'], [job['args'][1], job['args'][1]+'-controls'])
        self.assertTrue(set(a['outputs']).isdisjoint(b['outputs']))
        root = Path(a['args'][1])
        expected = {k: v for k, v in plan.WORKLOADS.items() if k.startswith(a['name'])}
        driver.check_schedule(root, expected)
        with self.assertRaisesRegex(ValueError, 'workloads'):
            driver.check_schedule(root, dict(zip(expected, reversed(expected.values()))))

    def test_cleanup_preserves_both_scored_weights_and_midpoint(self):
        job = dict(name='ppo-428-a', outputs=['.neural/ppo-428-a'],
                   args=[plan.PREFIX+'native_trial.py', '.neural/ppo-428-a', '--ordered-curve', '40'])
        files, hashes = {}, {}
        for lane in results.base.LANES:
            for i in range(40):
                key = f'{lane}/{i:04d}'
                sha = hashes[key+'.pt'] = f'{i:064x}'
                files[key+'.ready.json'] = json.dumps(dict(files={'.pt': sha}))
        copies = retire_rounds._copies(files, hashes, results.PROTOCOL, job)
        self.assertEqual(set(copies), {'.neural/ppo-428-a/'+k for k in hashes
                                      if int(Path(k).stem) not in (15, 19, 39)})

    def test_panel_restart_rechecks_the_earliest_pass_in_both_lanes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for lane in results.base.LANES:
                (root/lane).mkdir()
                for i in (0, 1):
                    (root/lane/f'{i:04d}.ready.json').write_text(json.dumps(marker()))
            driver.check_coverage(root, 2, results.ordered_learner.verify)
            broken = marker()
            broken['log'][-1]['ordered_ppo']['passes'].pop()
            (root/'lane1/0000.ready.json').write_text(json.dumps(broken))
            with self.assertRaisesRegex(ValueError, 'missing pass'):
                driver.check_coverage(root, 2, results.ordered_learner.verify)

    def test_per_lane_coverage_counts_fallbacks_and_choices(self):
        files = {f'{lane}/{i:04d}.ready.json': json.dumps(marker({1: 'links', 2: 'dense'}.get(i, 'none')))
                 for lane in results.base.LANES for i in range(40)}
        runs = {lane: dict(decisions=480) for lane in results.base.LANES}
        result = results.coverage(files, runs)
        for row in result.values():
            self.assertEqual(row['fallback'], dict(none=38, links=1, dense=1))
            self.assertEqual((row['backward'], row['ppo_s'], row['observations']), (80, 200., 560))
            self.assertEqual(row['peaks'], [3, 32])
            self.assertEqual(row['maxima'], [270, 4])
        runs['lane0']['decisions'] -= 1
        with self.assertRaisesRegex(ValueError, 'accepted choices'):
            results.coverage(files, runs)


if __name__ == '__main__':
    unittest.main()
