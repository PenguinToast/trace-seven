"""E549 clock admission and GPU attribution on a synthetic two-lane timeline."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_activity as activity
import curve_results as results
import group_clock
from test_curve_results import clock_fixture


def record(name, *values):
    stamps = dict(zip(group_clock.STAMPS, values, strict=True))
    return dict(name=name, **stamps, **{'unix_'+k: t+900 for k, t in stamps.items()})


def fixture():
    study, files, runs = clock_fixture()
    # Lane 1 starts work first, but lane 0 is the last process out.
    study['panels'] = [
        record('direct', 916, 917, 922, 924),
        record('lane0-40', 925, 928, 937, 940),
        record('lane1-40', 926, 927, 936, 938),
        record('lane0-16', 942, 945, 958, 960),
        record('lane1-16', 943, 944, 952, 955),
    ]
    return study, files, runs


class GroupClock(unittest.TestCase):
    def test_actual_work_overlap_and_wall_through_last_exit(self):
        study, files, runs = fixture()
        t = results.timing(study, files, runs, grouped=True)
        self.assertEqual((t['games'], t['seconds'], t['through_panels_s']), (34560, 815, 860))
        self.assertEqual((t['panel_overlap_s'], t['panel_union_s']), (8+7, 8+15+18))
        self.assertEqual(t['panel_s']['lane0-16'], 13)
        self.assertAlmostEqual(t['through_panels_games_h'], 34560*3600/860)
        self.assertAlmostEqual(t['through_panels_voluntary_s'], 60000/860)
        samples = [(i, dict(util_pct=100 if i in (916, 939, 959) else 0, power_w=None))
                   for i in range(100, 961)]
        stats = activity.measure(study, samples, t, grouped=True)
        for phase, length in (('panel', 41), ('gap', 4), ('training', 815), ('through_panels', 860)):
            self.assertEqual((stats[phase]['seconds'], stats[phase]['samples']), (length, length))
        self.assertAlmostEqual(stats['panel']['active_pct'], 300/41)
        with self.assertRaisesRegex(ValueError, 'union'):
            activity.measure(study, samples, dict(t, panel_union_s=60), grouped=True)

    def test_legacy_schedules_and_other_protocols_cannot_opt_in_implicitly(self):
        with self.assertRaises(ValueError):
            results.timing(*fixture())
        with self.assertRaises(ValueError):
            results.timing(*clock_fixture(), grouped=True)
        with self.assertRaises(ValueError):
            results.timing(*fixture(), grouped=True, ages=(120, 240))
        for name, grouped in [('cloud-warm-e475', True), ('cloud-group-e549', False),
                              ('cloud-group-e549-copy', True)]:
            with self.assertRaisesRegex(ValueError, 'protocol'):
                results.device(None, None, None, None, None, None, SimpleNamespace(root=name), grouped=grouped)

    def test_both_clocks_require_evaluation_overlap_and_nonoverlapping_groups(self):
        for i, change in [
            (0, dict(launch=914, unix_launch=1814)),  # launches before training finishes
            (1, dict(launch=923, unix_launch=1823)),  # direct shutdown
            (2, dict(launch=924, unix_launch=1824)),  # reversed child launches
            (2, dict(start=937, end=938, unix_start=1837, unix_end=1838)),  # startup alone overlaps
            (2, dict(start=936.99, end=938, unix_start=1837.01, unix_end=1838)),
            (3, dict(launch=939, unix_launch=1839)),  # earlier pair still exiting
            (4, dict(end=945, unix_end=1845)),  # touching, no overlap
            (4, dict(exit=951, unix_exit=1851)),
            (4, dict(unix_launch=1844, unix_start=1845, unix_end=1853, unix_exit=1856)),
            (4, dict(exit=float('inf'))), (4, dict(start=True)), (4, dict(extra=0)),
            (4, dict(name='lane0-16')),
        ]:
            with self.subTest(i=i, change=change), self.assertRaises(ValueError):
                study, files, runs = fixture()
                study['panels'][i].update(change)
                results.timing(study, files, runs, grouped=True)

    def test_no_restart_rates_and_only_completed_prefix_can_restore_panels(self):
        study, files, runs = fixture()
        study['resumed'] = True
        for child in study['clock']['runs']:
            child['start_iteration'] = 39
        self.assertIsNone(results.timing(study, files, runs, grouped=True))
        study['panels'][-1] = record('lane1-16', 961, 962, 963, 964)
        with self.assertRaisesRegex(ValueError, 'overlap'):
            results.timing(study, files, runs, grouped=True)
        for child in study['clock']['runs']:
            child.update(start_iteration=40, events=[])
        self.assertIsNone(results.timing(study, files, runs, grouped=True))
        with self.assertRaises(ValueError):
            list(activity.windows(study, grouped=True))
        study['panels'][-1].pop('unix_exit')
        with self.assertRaises(ValueError):
            results.timing(study, files, runs, grouped=True)

    def test_activity_requires_coverage_until_process_exit_even_when_last_listed_finished_first(self):
        study, files, runs = fixture()
        study['performance'] = runs
        files['study.json'] = json.dumps(study)
        totals = results.timing(study, files, runs, grouped=True)
        ids = ['a', 'b']
        devices = [dict(job=k, slot=i, archive=k, resumed=False, training=runs, totals=totals)
                   for i, k in enumerate(ids)]
        spec = SimpleNamespace(root=group_clock.ROOT, rounds=40, launch='key')
        with TemporaryDirectory() as tmp, patch.object(results, 'study_for', return_value=spec), \
                patch.object(activity.heads, 'plan', return_value=([dict(name=k) for k in ids], {})), \
                patch.object(activity.heads, 'receipts', return_value={k: k for k in ids}), \
                patch.object(activity.heads, 'read_archive', return_value=(files, {})):
            attempt = Path(tmp)
            (attempt/'deployed.json').write_text(json.dumps(dict(key='key', devices=ids, attempt=attempt.name)))
            for stop in (854, 860):
                header = dict(devices=ids, interval=2, start_unix=1000)
                ticks = [dict(t=t, gpu={k: dict(util_pct=50, power_w=120) for k in ids})
                         for t in range(0, stop+1, 2)]
                (attempt/'load.jsonl').write_text('\n'.join(map(json.dumps, [header, *ticks, dict(end='stop')])))
                if stop == 854:
                    with self.assertRaisesRegex(ValueError, 'coverage'):
                        activity.report(attempt, dict(devices=devices))
                else:
                    result = activity.report(attempt, dict(devices=devices))
                    self.assertEqual(result['b']['through_panels']['samples'], 430)


if __name__ == '__main__':
    unittest.main()
