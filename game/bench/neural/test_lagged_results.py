"""Offline checks for E392 panel pairing, launch clocks and controls."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lagged_results as results
from panel_pair_results import SCRIPTS
from scorecard import FINAL, load
from test_lagged_training import fixture
from test_scorecard import fixtures


def schedule(resumed=False):
    order = ('older', 'control')
    files, runs, clocks = {}, [], {}
    for i, name in enumerate(('direct', 'older-32', 'control-32', 'older-16', 'control-16')):
        t = 10 + i*100
        arm = order[i] if i < 2 else None
        start = t+5
        if arm:
            peak = 16_384 + i
            marker = dict(segment=t+2, wall_s=8, log=[dict(peak_MiB=peak)])
            files[arm+'/0000.ready.json'] = json.dumps(marker)
            clocks[arm] = {16: 30., 32: 60.}
            start = t+70 if resumed or i else t+11
        row = dict(arm=arm, panel_name=name, start=t, end=t+90, unix_start=t+1000,
                   unix_end=t+1090, panel=[start, start+15])
        if arm:
            row.update(train=[t+1, t+65], first_peak_MiB=peak)
        runs.append(row)
    return files, dict(resumed=resumed, runs=runs), order, clocks


class LaggedResults(unittest.TestCase):
    def test_worker_pin_is_explicit_and_must_match_both_input_and_output(self):
        name = 'rotation-a'
        seed, order = results.plan.PAIRS[name]
        args = ['native_trial.py', '.neural/'+name, '--rotation-order', 'control-first',
                '--scratch', 'parent', '--past', 'past', '--exe', results.PROTOCOL.exe]
        worker = results.plan.WORKER
        pins = {'native_trial.py': SCRIPTS['native_trial.py'], 'native.py': worker,
                'parent': 'parent', 'past': 'past', results.PROTOCOL.exe: results.plan.SIM}
        queue = dict(worker=worker, trial=pins['native_trial.py'], args=args[1:], device='RTX 4090',
                     parent='parent', past='past', simulator=results.plan.SIM)
        exp = dict(order=list(order), parent='parent', initial='initial', seed=seed, profile='v9-pass',
                   teacher_free=True, workload=results.plan.WORKLOADS[name])
        hashes = {'scratch.pt': exp['initial'], 'workload.json': exp['workload']}
        params = (name, 0, args, queue, exp, {'workload.json': b'raw'}, hashes, pins, seed, order,
                  results.PROTOCOL, results.plan.WORKLOADS)
        with patch.object(results.heads, 'workload', return_value=['ok']):
            with self.assertRaises(ValueError):
                results.inputs(*params)
            self.assertEqual(results.inputs(*params, worker=worker), ['ok'])
            for obj, key in [(pins, 'native.py'), (queue, 'worker')]:
                with patch.dict(obj, {key: SCRIPTS['native.py']}), self.assertRaises(ValueError):
                    results.inputs(*params, worker=worker)

    def test_pair_assignments_match_after_first_rollout_and_include_both_seats(self):
        files = fixture()['files']
        assignments = results._roles(files)
        self.assertEqual(len(assignments['roles_sha256']), 32)
        for n in (16, 32):
            for arm in ('control', 'older'):
                for seat in ('corp', 'runner'):
                    counts = assignments['cumulative'][n][arm][seat]
                    self.assertEqual((counts['seats'], counts['decisions'], counts['excluded']), (n*378, n*378, n*54))
        key = 'older/0022.ready.json'
        row = json.loads(files[key])
        row['log'][2]['rotation']['roles_sha256'] = 'a'*64
        files[key] = json.dumps(row)
        with self.assertRaisesRegex(ValueError, 'assignments'):
            results._roles(files)

    def test_only_eligible_window_overlaps_and_restores_withhold_rates(self):
        files, study, order, clocks = schedule()
        clock = results._clock(files, study, order, clocks)
        self.assertEqual((clock['train_s'], clock['panel_s'], clock['elapsed_s']), (128, 75, 490))
        self.assertEqual(clock['overlap_s'], 15)
        self.assertAlmostEqual(clock['panel_fraction_overlapped'], .2)
        first, last, tail = study['runs'][:3]
        for row, change in [(first, dict(panel=[19, 44])), (first, dict(train=[11, 71])),
                            (first, dict(first_peak_MiB=14_000)), (first, dict(arm='control')),
                            (last, dict(panel=[170, 190])), (last, dict(start=95)),
                            (last, dict(unix_end=1190)), (tail, dict(train=[213, 245])),
                            (tail, dict(panel_name='older-16')), (tail, dict(end=float('inf'))),
                            (study, dict(resumed=True))]:
            with self.subTest(change=change), patch.dict(row, change), self.assertRaises(ValueError):
                results._clock(files, study, order, clocks)
        self.assertIsNone(results._clock(*schedule(True)))

    def test_older_minus_control_for_both_seats_is_independent_of_order(self):
        def panel(loss):
            opts, games, _ = load(list(fixtures(12, FINAL, transfer_loss=loss)), 0, 12, False)
            return opts, games

        weak, good = panel(True), panel(False)
        panels = {'direct': weak, 'older-32': good, 'control-32': weak}
        paired = list(results.heads.compare(weak, good))
        recorded = dict(older=paired, control=list(results.heads.compare(weak, weak)), paired=paired)
        clocks = dict(control={32: 900}, older={32: 1800})
        rows = list(results.compare(panels, 32, recorded, clocks, False))
        for seat in ('runner', 'corp'):
            by_rival = {r['opponent']: r for r in rows if r['seat'] == seat}
            self.assertEqual(by_rival['hard']['pp'], 0)
            self.assertEqual(by_rival['transfer']['games'], 36)
            field = by_rival['medium+guarded']
            self.assertEqual(field['games'], 24)
            self.assertGreater(field['pp'], 0)
            self.assertEqual(field['change_from_initial']['older']['pp'], field['pp'])
            self.assertAlmostEqual(field['change_from_initial_pp_per_training_hour']['older'], field['pp']*2)
        self.assertTrue(all(r['change_from_initial_pp_per_training_hour'] is None
                            for r in results.compare(panels, 32, recorded, clocks, True)))
        with self.assertRaisesRegex(ValueError, 'contrast'):
            list(results.compare(panels, 32, dict(recorded, paired=[]), clocks, False))

        def repeat(key):
            return dict(opening=dict(rollout=key), assignments=dict(roles_sha256=[key]),
                        checkpoints=dict(direct='same'), controls={k: key for k in FINAL}, rows=rows)

        report = results.summarize(repeat('a'), repeat('b'))
        self.assertEqual(len(report['summary']), 6)
        json.dumps(report, allow_nan=False)
        with self.assertRaises(ValueError):
            results.summarize(repeat('a'), repeat('a'))


if __name__ == '__main__':
    unittest.main()
