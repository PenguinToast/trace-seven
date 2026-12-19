"""Small synthetic four-arm evidence for the offline Latents reader."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import latent_replicates as latent
import test_context_replicates as fixtures


PARENT = 'd' * 64
PINS = {'.neural/long-f/scratch-245760.pt': PARENT, '.neural/long-d/imitation-049152.pt': 'e' * 64}


class LatentTest(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(TemporaryDirectory()))
        self.attempt, self.log = root / 'attempt-synthetic', root / 'controller'
        self.launch = (f'dual plan cloud-latents-e122 {latent.LAUNCH}\nattempt {self.attempt}\n'
                       'device 1 latents-b-scratch-base 1.23device 0 latents-a-scratch-base 1.23\n')

    def receipts(self, count):
        return ''.join(f"{seed}-{job} completed 1 {2 if job.startswith('scratch') else 0} {'a'*64} 2.0\n"
                       for seed in latent.SEEDS for job in latent.JOBS[:count])

    def test_training_load_excludes_panels_and_respects_physical_lanes(self):
        from gpu_load import METRICS

        self.attempt.mkdir()
        lanes, trials = [], []
        for i, seed in enumerate(latent.SEEDS):
            lanes.append([seed + '-scratch-base', seed + '-scratch-wide'])
            def window(start):
                return dict(blocks=[dict(start=start, end=start+6)])
            trials.append(dict(seed=seed, training=dict(base=window(101+i), wide=window(112))))
        (self.attempt.parent / 'lanes.json').write_text(json.dumps(lanes))
        data = dict(complete=True, trials=trials, attempt=self.attempt.name,
                    archives={name: 'a'*64 for lane in lanes for name in lane})
        ids = ['a', 'b']
        rows = [dict(gated=True, interval=1, start_unix=100, devices=ids),
                dict(identity={uid: dict(uuid=uid) for uid in ids})]
        for t in range(1, 20):
            # Lane B still trains at t=7 while lane A has moved on to evaluation.
            # Keep that observation only in B's own window.
            rows.append(dict(t=t, busy=[t != 7, True], container={},
                             gpu={uid: dict.fromkeys(METRICS, 100 if 7 <= t < 12 else 20+i)
                                  for i, uid in enumerate(ids)}))
        (self.attempt / 'load.jsonl').write_text(''.join(json.dumps(r)+'\n' for r in rows))
        stats = latent.training_load(self.attempt, data)
        both = stats['simultaneous']
        self.assertEqual((both['samples'], both['sampled_s']), (7, 5))
        self.assertEqual([g['util_pct']['mean'] for g in both['gpu']], [20, 21])
        self.assertEqual([r['samples'] for r in stats['same_arm'].values()], [3, 4])
        a, b = stats['by_slot']
        self.assertEqual((a['samples'], b['samples']), (12, 12))
        self.assertEqual(a['gpu']['util_pct']['mean'], 20)
        self.assertAlmostEqual(b['gpu']['util_pct']['mean'], (21 * 11 + 100) / 12)
        for invalid in (dict(complete=False), dict(trials=trials[::-1]), dict(attempt='unrelated')):
            with self.assertRaises(ValueError):
                latent.training_load(self.attempt, dict(data, **invalid))
        trials[0]['training']['wide']['blocks'][0]['start'] = 106
        with self.assertRaisesRegex(ValueError, 'Overlapping'):
            latent.training_load(self.attempt, data)

    def test_interleaved_panels_in_one_arm_are_not_training_even_while_both_devices_busy(self):
        from gpu_load import METRICS

        self.attempt.mkdir()
        lanes = [[seed + '-scratch-base'] for seed in latent.SEEDS]
        (self.attempt.parent / 'lanes.json').write_text(json.dumps(lanes))
        trials = []
        for i, seed in enumerate(latent.SEEDS):
            # Adjacent commands at 105 must not pay a second poll margin.
            # Only slot 0 evaluates in [109, 113), while slot 1 keeps training.
            blocks = [dict(start=101, end=105), dict(start=105, end=109),
                      dict(start=109 if i else 113, end=119)]
            trials.append(dict(seed=seed, training=dict(base=dict(blocks=blocks))))
        data = dict(complete=True, trials=trials, attempt=self.attempt.name,
                    archives={lane[0]: 'a'*64 for lane in lanes})
        ids = ['a', 'b']
        rows = [dict(gated=True, interval=1, start_unix=100, devices=ids),
                dict(identity={uid: dict(uuid=uid) for uid in ids})]
        for t in range(1, 19):
            rows.append(dict(t=t, busy=[True, True], container={},
                             gpu={uid: dict.fromkeys(METRICS, 100 if 9 <= t < 13 else 20) for uid in ids}))
        (self.attempt / 'load.jsonl').write_text(''.join(json.dumps(r)+'\n' for r in rows))
        stats = latent.training_load(self.attempt, data)
        both = stats['simultaneous']
        self.assertEqual(stats['same_arm']['base'], both)
        self.assertEqual((both['samples'], both['sampled_s']), (10, 8))
        self.assertEqual([g['util_pct']['mean'] for g in both['gpu']], [20, 20])
        self.assertEqual([(s['samples'], s['sampled_s']) for s in stats['by_slot']], [(14, 12), (18, 17)])
        # No monitor poll falls in this shorter gap. Its enclosing sample
        # interval must still be excluded when integrating elapsed time.
        trials[0]['training']['base']['blocks'][0]['end'] = 104.5
        slot = latent.training_load(self.attempt, data)['by_slot'][0]
        self.assertEqual((slot['samples'], slot['sampled_s']), (14, 11))

    def test_attempt_bound_prefix_with_interleaved_device_lines_and_pending_backups(self):
        text = (self.launch + self.receipts(2)
                + f"latents-a-pair-base-copy backed up 1 0 {'e'*64} 4.0\n"
                + 'attempt another\n' + self.receipts(9))
        self.log.write_text(text)
        checked, missing = latent.receipts(self.log, self.attempt, partial=True)
        self.assertEqual((len(checked), len(missing)), (4, 14))
        with self.assertRaisesRegex(ValueError, 'Missing terminal'):
            latent.receipts(self.log, self.attempt, partial=False)
        for changed in [text.replace('device 0', 'device 1'), text.replace(latent.LAUNCH, 'other'),
                        text.replace('latents-b-scratch-base completed', 'latents-b-pair-base-copy completed'),
                        text.replace('latents-a-scratch-copy completed', 'latents-a-scratch-wide completed')]:
            self.log.write_text(changed)
            with self.assertRaises(ValueError):
                latent.receipts(self.log, self.attempt, partial=True)

    def test_wrong_width_fraction_parent_or_step_fails_even_with_valid_seed(self):
        fork = latent.setting('latents-a', 'split', PARENT)
        fixed = dict(lane='scratch', training='latents-a', training_seed=103, latent_fork=fork,
                     config=dict(width=192, depth=3, mechanics=True),
                     anchor=dict(games=latent.START, models=dict(scratch=PARENT)))
        settings = {k: fixed[k] for k in ('lane', 'config', 'anchor')}
        common = latent.digest(json.dumps(settings, sort_keys=True, separators=(',', ':')).encode())
        steps = list(latent.schedule(latent.END, latent.BLOCK, lane='scratch', at=latent.START, latent_fork=fork))[-2:]
        with patch.object(latent, 'COMMON', common), patch.object(latent, 'verify_inputs'):
            def check(plan, blocks=steps):
                return latent.protocol(dict(fixed=plan, steps=blocks), PINS, 'latents-a', 'split')
            self.assertEqual(check(fixed), fork)
            for key, value in [('tokens', 32), ('fraction', 0.), ('parent', 'b'*64), ('seed', 107)]:
                with self.assertRaises(ValueError):
                    check(dict(fixed, latent_fork=dict(fork, **{key: value})))
            with self.assertRaises(ValueError):
                check(fixed, [steps[0], dict(steps[1], past=243712)])
        header = dict(parameters=2611843, prints=613, prior_choices=69275274)
        meta = dict(teacher_free=True, games=245760, used_past_style=False, used_past_ice_style=False,
                    belief_mode='shared', progress_schedule=dict(initial=0., fade=253952, start=245760),
                    used_progress=False, used_handicap=False, latent_fork=fork)
        latent.check_log([header, meta], steps[0], 16)
        for head, record in [(dict(header, parameters=2610307), meta), (dict(header, prior_choices=0), meta),
                             (header, dict(meta, teacher_free=False)), (header, dict(meta, latent_fork=None))]:
            with self.assertRaises(ValueError):
                latent.check_log([head, record], steps[0], 16)

    def test_verified_pairs_only_and_all_five_contrasts_per_seed(self):
        wins = dict(initial=36, base=54, copy=72, split=90, wide=108)
        panels = {arm: fixtures.OutcomesTest.games(n) for arm, n in wins.items()}

        def first(seed, arm):
            return f'{seed}-{latent.ARMS[arm][0]}'

        def arm_data(attempt, pins, hashes, seed, arm):
            timing = dict(assignments=[seed], rollout_hashes=[first(seed, arm)], wall_s=1800.)
            return timing, [(seed, 'controls', panels['initial']), (seed, 'controls', panels[arm])]

        def paired_log(attempt, name, sha):
            seed, contrast = name.split('-pair-')
            left, right = contrast.split('-')
            hashes = [first(seed, k) for k in (left, right)]
            rows = []
            for seat in ('corp', 'runner'):
                for group, rivals in latent.GROUPS.items():
                    a, b, c = [wins[k] if seat == 'corp' else 144 for k in ('initial', left, right)]
                    rows.append(dict(end=249856, seat=seat, group=group, games=144*len(rivals),
                                     initial=a*len(rivals), baseline=b*len(rivals), fork=c*len(rivals),
                                     baseline_rate=b/144, fork_rate=c/144,
                                     **latent.difference(panels[right], panels[left], seat, rivals)))
            evidence = dict(treatment='latent_fork', before=latent.setting(seed, left, PARENT),
                            after=latent.setting(seed, right, PARENT), initial_rollouts=hashes,
                            same_initial_rollout=hashes[0] == hashes[1], rows=rows)
            return None, None, json.dumps(dict(start=245760, deals=144, lanes=dict(scratch=evidence)))

        with patch.object(latent, 'plan', return_value=PINS), patch.object(latent, 'arm_data', arm_data), \
                patch.object(latent, 'snapshot', paired_log):
            self.log.write_text(self.launch + self.receipts(3))
            partial = latent.report(self.attempt, self.log, partial=True)
            self.assertFalse(partial['complete'])
            self.assertNotIn('contrasts', partial)
            self.assertEqual(list(partial['trials'][0]['pairs']), ['pair-base-copy'])
            self.log.write_text(self.launch + self.receipts(9))
            full = latent.report(self.attempt, self.log)
            self.assertTrue(full['complete'])
            self.assertEqual(len(full['contrasts']), 5)
            pair = full['trials'][0]['pairs']['pair-copy-split']
            self.assertTrue(pair['same_initial_rollout'])
            self.assertFalse(full['trials'][0]['pairs']['pair-base-copy']['same_initial_rollout'])
            self.assertAlmostEqual(pair['rows'][0]['pp'], 12.5)
            self.assertAlmostEqual(pair['rows'][0]['paired95_pp'][1], pair['rows'][1]['paired95_pp'][1])
            self.assertIsNone(pair['rows'][-1]['paired95_pp'])
            self.assertAlmostEqual(full['trials'][0]['arms']['copy'][0]['pp_per_training_hour'], 50.)
            with patch.object(latent, 'snapshot', return_value=(None, None, '{}')), \
                    self.assertRaisesRegex(ValueError, 'Paired worker'):
                latent.report(self.attempt, self.log)
            with self.assertRaisesRegex(ValueError, 'first rollouts'):
                latent.comparison({}, PARENT, 'latents-a', 'copy', 'split',
                                  {'copy': dict(rollout_hashes=['a']), 'split': dict(rollout_hashes=['b'])}, panels)


if __name__ == '__main__':
    unittest.main()
