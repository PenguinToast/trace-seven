"""E991. Exercise both worker assignments, repairs and the paired terminal comparison."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_activity
import credit_gate
import credit_results as results
import gate_activity
import terminal_pair
from test_stride_results import terminal


def fixture(device, *, resumed=False):
    # Keep E901's clocks and primary tapes. Change the independently verified
    # path to direct on both arms. Two final repairs exercise skip and discard.
    name = tuple(results.SEEDS)[device]
    files, expected = terminal('stride-'+name[-1], device, resumed=resumed)
    for j in range(480):
        i, slot = divmod(j, 2)
        key = f'lane{slot}/{i:04d}.ready.json'
        marker = json.loads(files[key])
        marker['upload']['job'] = name
        marker['referee'].update(seed=f'{name}-{slot}/{i}/0', direct=True)
        if j == 477:
            marker['stage']['fallback'] = True
            marker['log'][0]['replayed'] = [0]
        proof = None
        if i >= 16 and expected[(i-16)//8]['large']:
            repair = marker['stage']['fallback']
            timing = {} if j == 477 else dict(submit_s=.125)
            if not repair:
                timing.update(join_s=.25, worker_s=2., worker_cpu_s=1.)
            proof = dict(library=credit_gate.PIN, submitted=j != 477, joined=not repair, timing=timing)
        marker['credit_stage'] = proof
        files[key] = json.dumps(marker).encode()
    return name, files, expected


def trial(name, files):
    study = json.loads(files['study.json'])
    return results.prior._trial(results.worker.CROSSOVER, name, files, study, True)[1]


class CreditResults(unittest.TestCase):
    def test_paired_contrast_charges_every_repair_and_preserves_interior_rates(self):
        devices, groups = [], []
        for device in range(2):
            name, files, expected = fixture(device)
            blocks = trial(name, files)
            devices.append(dict(job=name, blocks=blocks))
            groups.append(expected)
        with patch.object(results, '_checked', return_value=dict(devices=devices, pooled={})):
            data = results.report(Path('synthetic'))
        original = circuit_activity._contrast(groups)
        scores = data['staging']
        for k, old, joined in (('control', 'standard', 0), ('overlap', 'large', 446)):
            self.assertEqual(scores[k], dict(original[old], repaired_updates=2, joined_updates=joined))
            self.assertEqual(scores[k]['games'], 448*432)
            self.assertEqual(scores[k]['interior_games'], 336*432)
        self.assertEqual(scores['overlap_faster_pairs'], 14)
        self.assertEqual(scores['adjacent_pairs'], original['adjacent_pairs'])
        self.assertEqual(scores['games_h_ratio'], original['games_h_ratio'])
        self.assertEqual(scores['interior_games_h_ratio'], original['interior_games_h_ratio'])
        for i, d in enumerate(data['devices']):
            self.assertNotIn('blocks', d)
            self.assertEqual(d['staging']['overlap']['joined_updates'], 224-2*i)
        blocks[-1]['joined'] += 1
        with self.assertRaisesRegex(ValueError, 'missing repair'):
            results.compare([blocks])

    def test_monitored_windows_and_worker_timers_exclude_warmup_and_count_both_repair_types(self):
        reader, group, arms = gate_activity.course('cloud-credit-e991')
        self.assertIs(reader, results)
        self.assertIs(terminal_pair._reader(Path('cloud-credit-e991/test')), results)
        name, files, _ = fixture(1)
        clock = json.loads(files['study.json'])['clock']
        clock['end'] = clock['runs'][1]['events'][-1]['clock']
        blocks = gate_activity.blocks_for(reader, group, files, dict(job=name), clock)
        self.assertEqual(blocks, trial(name, files))
        for trim, metric in ((False, 'seconds'), (True, 'interior_s')):
            spans = gate_activity.windows(clock, blocks, arms[1], arms, trim)
            for arm in ('control', 'overlap'):
                self.assertEqual(sum(b-a for a, b in spans[arm]), results.compare([blocks])[arm][metric])
        phases = [dict(staging_ex_wait=0., after_gate_low=1., after_gate_high=2., credit=1.,
                       audit_tail=0., learner_wait=0., native_ex_wait=0., ppo=(1000 if i < 16 else i+slot))
                  for slot in range(2) for i in range(240)]
        profile = reader.stage_profile(files, phases, blocks)
        self.assertEqual(profile['control']['updates'], 224)
        stage = profile['overlap']
        self.assertEqual(stage['updates'], 224)
        self.assertEqual((stage['submitted'], stage['joined'], stage['discarded'], stage['skipped']),
                         (223, 222, 1, 1))
        self.assertEqual((stage['submit_s'], stage['join_s'], stage['worker_s'], stage['worker_cpu_s']),
                         (223*.125, 222*.25, 444., 222.))
        self.assertEqual(stage['child_seconds']['ppo'],
                         sum(2*i+1 for i in range(16, 240) if credit_gate.assigned(1, i)))

    def test_resume_authenticates_direct_verdict_and_worker_without_scoring_clocks(self):
        name, files, _ = fixture(1, resumed=True)
        self.assertIsNone(trial(name, files))
        for key, field in (('lane0/0000.ready.json', 'referee'), ('lane1/0239.ready.json', 'credit_stage')):
            marker = json.loads(files[key])
            if field == 'referee':
                marker[field]['direct'] = False
            else:
                marker[field]['joined'] = True
            with self.subTest(key=key), self.assertRaises(ValueError):
                trial(name, files | {key: json.dumps(marker)})
        checked = dict(pooled=None, devices=[dict(blocks=[]), dict(blocks=None)])
        with patch.object(results, '_checked', return_value=checked):
            report = results.report(Path('synthetic'))
        self.assertIsNone(report['staging'])
        self.assertEqual(report['devices'], [{}, {}])


if __name__ == '__main__':
    unittest.main()
