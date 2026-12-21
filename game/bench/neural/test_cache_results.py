"""E1027. Exercise authenticated cache receipts, repairs and uninterrupted timing."""
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache_gate
import cache_results as results
import cache_window as window
import circuit_activity
from test_stride_results import terminal


def fixture(device, *, resumed=False):
    name = window.NAMES[device]
    files, expected = terminal('stride-'+name[-1], device, resumed=resumed)
    for j in range(480):
        i, slot = divmod(j, 2)
        key = f'lane{slot}/{i:04d}.ready.json'
        row = json.loads(files[key])
        row['upload']['job'] = name
        row['compact_referee'] = cache_gate.compact(device, i)
        row['referee'].update(seed=f'{name}-{slot}/{i}/0', direct=True)
        # Include one warm-up repair. The first measured block has one
        # skipped build and the final one has a submitted, discarded build.
        repair = j in (0, 32, 479)
        row['stage']['fallback'] = repair
        row['log'][0]['replayed'] = [0] if repair else []
        cached = i >= 16 and expected[(i-16)//8]['large']
        timing = {} if j == 32 else dict(submit_s=.125)
        if not repair:
            timing.update(join_s=.25, worker_s=1. if cached else 2., worker_cpu_s=.5 if cached else 1.)
        row['credit_stage'] = dict(library=cache_gate.CACHE_PIN if cached else cache_gate.PIN,
                                   submitted=j != 32, joined=not repair, timing=timing)
        files[key] = json.dumps(row).encode()
    return name, files, expected


def trial(name, files):
    study = json.loads(files['study.json'])
    return results.prior._trial(results.worker.CROSSOVER, name, files, study, True)[1]


class CacheResults(unittest.TestCase):
    def test_both_builder_clocks_include_repairs_and_use_the_original_paired_windows(self):
        devices, groups = [], []
        for i in range(2):
            name, files, expected = fixture(i)
            devices.append(dict(job=name, blocks=trial(name, files)))
            groups.append(expected)
        with patch.object(results, '_checked', return_value=dict(devices=devices, pooled={})):
            data = results.report(Path('synthetic'))
        original = circuit_activity._contrast(groups)
        scores = data['staging']
        for arm, mode in (('control', 'standard'), ('cache', 'large')):
            self.assertEqual(scores[arm], dict(original[mode], repaired_updates=2, joined_updates=446))
            self.assertEqual(scores[arm]['games'], 448*432)
            self.assertEqual(scores[arm]['interior_games'], 336*432)
        self.assertEqual(scores['cache_faster_pairs'], 14)
        for key in ('adjacent_pairs', 'games_h_ratio', 'voluntary_s_ratio',
                    'interior_games_h_ratio', 'interior_voluntary_s_ratio', 'same_block_gpu_time_fraction'):
            self.assertEqual(scores[key], original[key])
        for i, d in enumerate(data['devices']):
            self.assertNotIn('blocks', d)
            self.assertEqual(d['staging']['cache']['joined_updates'], 224-2*i)
            self.assertEqual(d['staging']['control']['joined_updates'], 222+2*i)

    def test_gpu_windows_use_identical_save_boundaries_and_opposite_assignments(self):
        import gate_activity
        import terminal_pair
        root = 'cloud-cache-e1027'
        reader, group, arms = gate_activity.course(root)
        self.assertIs(reader, results)
        self.assertIs(terminal_pair._reader(Path(root)/'attempt'), reader)
        self.assertEqual((group, arms), ('cache', results.ARMS))
        for device in range(2):
            name, files, _ = fixture(device)
            clock = json.loads(files['study.json'])['clock']
            clock['end'] = clock['runs'][1]['events'][-1]['clock']
            blocks = gate_activity.blocks_for(reader, group, files, dict(job=name), clock)
            self.assertEqual(blocks, trial(name, files))
            scores = reader.compare([blocks])
            for trim, metric in ((False, 'seconds'), (True, 'interior_s')):
                spans = gate_activity.windows(clock, blocks, arms[1], arms, trim)
                for arm in arms:
                    self.assertEqual(sum(b-a for a, b in spans[arm]), scores[arm][metric])

    def test_balanced_counts_alone_cannot_authorize_a_changed_schedule(self):
        name, files, _ = fixture(0)
        blocks = trial(name, files)
        for groups in ([], [blocks[:26]], [blocks, blocks]):
            with self.assertRaises(ValueError):
                results.compare(groups)
        with patch.dict(blocks[2], cache=False), patch.dict(blocks[3], cache=True):
            with self.assertRaisesRegex(ValueError, 'assignment'):
                results.compare([blocks])
        with patch.dict(blocks[0], joined=16), self.assertRaisesRegex(ValueError, 'repair'):
            results.compare([blocks])

    def test_worker_timers_exclude_warmup_and_attribute_skips_and_discards_to_both_arms(self):
        phase = dict(staging_ex_wait=0., after_gate_low=1., after_gate_high=2., credit=1.,
                     audit_tail=0., learner_wait=0., native_ex_wait=0., recovery=1., save=.5)
        rows = [dict(phase, ppo=1000 if i < 16 else i+slot) for slot in range(2) for i in range(240)]
        for device in range(2):
            name, files, expected = fixture(device)
            blocks = trial(name, files)
            profile = results.stage_profile(files, rows, blocks)
            for cached, arm in enumerate(('control', 'cache')):
                row = profile[arm]
                repairs = 2 if cached == device else 0
                self.assertEqual((row['updates'], row['submitted'], row['joined'], row['discarded'], row['skipped']),
                                 (224, 224-repairs//2, 224-repairs, repairs//2, repairs//2))
                seconds = (224-repairs)*(1 if cached else 2)
                self.assertEqual((row['submit_s'], row['join_s'], row['worker_s'], row['worker_cpu_s']),
                                 ((224-repairs//2)*.125, (224-repairs)*.25, seconds, seconds/2))
                self.assertEqual(row['child_seconds']['ppo'],
                                 sum(2*i+1 for i in range(16, 240) if expected[(i-16)//8]['large'] == cached))
                self.assertEqual(row['child_seconds']['save'], 112.)
            with patch.dict(blocks[0], joined=16, repairs=0), self.assertRaisesRegex(ValueError, 'joins'):
                results.stage_profile(files, rows, blocks)

    def test_resume_requires_every_builder_and_direct_referee_but_suppresses_comparison(self):
        name, files, _ = fixture(1, resumed=True)
        self.assertIsNone(trial(name, files))
        for key, field, replace in (
            ('lane0/0000.ready.json', 'credit_stage', dict(library=cache_gate.CACHE_PIN)),
            ('lane0/0016.ready.json', 'credit_stage', dict(library=cache_gate.PIN)),
            ('lane1/0239.ready.json', 'credit_stage', dict(joined=True)),
            ('lane1/0239.ready.json', 'referee', dict(direct=False)),
        ):
            row = json.loads(files[key])
            row[field].update(replace)
            with self.subTest(key=key, field=field), self.assertRaises(ValueError):
                trial(name, files | {key: json.dumps(row)})
        with self.assertRaisesRegex(ValueError, 'primary tape'):
            trial(name, files | {'lane0/0000.choices.json': b'[]'})
        checked = dict(pooled=None, devices=[dict(blocks=[]), dict(blocks=None)])
        with patch.object(results, '_checked', return_value=checked):
            report = results.report(Path('synthetic'))
        self.assertIsNone(report['staging'])
        self.assertEqual(report['devices'], [{}, {}])

    def test_sparse_reader_uses_both_parent_slots_and_rejects_foreign_snapshots(self):
        def command(name):
            root = '.neural/'+name
            return dict(name=name, args=['trial/native_trial.py', root, '--window-curve', '240'],
                        outputs=[root, root+'-controls'])

        weights = {name: {lane: dict(checkpoint=str(2*i+j)*64) for j, lane in enumerate(results.LANES)}
                   for i, name in enumerate(window.NAMES)}
        with (patch.object(results.plan, 'course', return_value=SimpleNamespace(parents=weights)),
              patch.object(window, '_validate') as validate):
            for i, name in enumerate(window.NAMES):
                job = command(name)
                window.validate(Path('snapshot'), job, True)
                validate.assert_called_with(Path('snapshot'), job, True, rounds=240, mid=120,
                                            parents=(str(2*i)*64, str(2*i+1)*64))
            for name in ('credit-a', 'anchor-a', 'stride-b'):
                with self.assertRaisesRegex(ValueError, 'span job'):
                    window.validate(Path('snapshot'), command(name))
            self.assertEqual(validate.call_count, 2)


if __name__ == '__main__':
    unittest.main()
