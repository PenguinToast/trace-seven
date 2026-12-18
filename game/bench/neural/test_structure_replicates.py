"""Synthetic development evidence for the E125 and E143 archive verifier."""
from copy import deepcopy
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import structure_replicates as report
import test_context_replicates as fixtures
from test_dual_pair_report import write_tar


PINS = {name: f'{i:064x}' for i, name in enumerate([
    'bun', '.neural/study/imit-v2.pt', report.PARENT, report.RIVAL, '.neural/long-f/experiment.json',
    '.neural/long-f/scratch-245760.dispatch.jsonl', '.neural/long-f/scratch-243712.pt',
    '.neural/long-f/scratch-243712.dispatch.jsonl'], 1)}


class StructureTest(unittest.TestCase):
    def test_all_configurations_and_frozen_opponents_for_each_seed(self):
        base = dict(width=192, depth=3, mechanics=True)
        configs = dict(base=base, extra=dict(base, depth=5, depth_layout='two-read'), read=dict(base, depth=5),
                       server=dict(base, relation_attention='server'), breaker=dict(base, relation_attention='breaker'),
                       designs=dict(base, relation_attention='designs'), copies=dict(base, relation_attention='copies'),
                       recent=dict(base, relation_attention='recent'), turn=dict(base, relation_attention='turn_memory'))
        schedules = {}
        for queue, study in report.STUDIES.items():
            blocks = 8 if queue in (report.LONG_RECENT, report.TURN_MEMORY) else 2
            for seed in study.seeds:
                for arm in ('base', *study.variants):
                    experiment = report.recipe(study, PINS, seed, arm)
                    fixed, steps = experiment['fixed'], experiment['steps']
                    fixed['runtime']['executable'] = '/tmp/work/bun'
                    fork = report.protocol(study, PINS, seed, arm, experiment)
                    self.assertEqual(bool(fork), arm != 'base')
                    self.assertEqual([s['past'] for s in steps], [243712 + i*2048 for i in range(blocks)])
                    for step in steps:
                        self.assertEqual(report.checkpoint_config(fixed, step), configs[arm])
                    hashes = [h for step in steps for h in report.assignments(fixed, step)]
                    self.assertEqual(hashes, schedules.setdefault(seed, hashes))
                    for field, wrong in [('source', 'a'*64), ('evaluation', 72), ('training_seed', 17)]:
                        with self.assertRaises(ValueError):
                            report.protocol(study, PINS, seed, arm,
                                            dict(experiment, fixed=dict(fixed, **{field: wrong})))
                    if fork:
                        bad = deepcopy(experiment)
                        bad['steps'][1].pop(study.key)
                        with self.assertRaises(ValueError):
                            report.protocol(study, PINS, seed, arm, bad)
                        with self.assertRaises(ValueError):
                            report.protocol(study, dict(PINS, **{report.PARENT: 'a'*64}), seed, arm, experiment)
        seeds = sum(len(t.seeds) for t in report.STUDIES.values())
        self.assertEqual(len(schedules), seeds)
        self.assertEqual(len({h for v in schedules.values() for h in v}), 4 * (seeds-4) + 64)
        original, repeat = (report.STUDIES[k] for k in ('cloud-recent-e168b', 'cloud-recent-e222'))
        self.assertEqual(original.jobs, ('scratch-base', 'scratch-recent', 'pair-base-recent'))
        for field in ('jobs', 'parameters', 'source', 'reference', 'variants'):
            self.assertEqual(getattr(original, field), getattr(repeat, field))
        self.assertTrue(set(original.seeds.values()).isdisjoint(repeat.seeds.values()))
        self.assertNotEqual(original.launch, repeat.launch)
        self.assertNotEqual(original.manifest, repeat.manifest)

    def test_expanded_log_rejects_unmodified_counts_and_missing_resume_metadata(self):
        for study in report.STUDIES.values():
            seed = next(iter(study.seeds))
            arm = next(iter(study.variants))
            fork = study.treatment(seed, arm, PINS[report.PARENT])
            header = dict(parameters=study.parameters, prior_choices=69275274, prints=613)
            for start in (245760, 247808):
                meta = dict(teacher_free=True, games=start, used_past_style=False, used_past_ice_style=False,
                            belief_mode='shared', progress_schedule=dict(initial=0., fade=253952, start=245760),
                            used_progress=False, used_handicap=False)
                records = [header, dict(meta, **fork)]
                report.check_log(records, dict(start=start), study.parameters, fork)
                for changed in ([header, meta], [dict(header, parameters=2610307), records[1]]):
                    with self.assertRaises(ValueError):
                        report.check_log(changed, dict(start=start), study.parameters, fork)

    def test_only_attempt_scoped_contiguous_completions_count(self):
        queue, study = next(iter(report.STUDIES.items()))
        root = Path(self.enterContext(TemporaryDirectory()))
        attempt, log = root / queue / 'attempt-a', root / 'driver.log'
        prefix = f'dual plan {queue} {study.launch}\nattempt {attempt}\n'
        line = lambda job: f"depth-a-{job} completed 2 {0 if 'pair' in job else 2} {'c'*64} 9.9\n"
        body = ''.join(map(line, study.jobs[:3]))
        log.write_text(prefix + body + 'attempt other\n' + line(study.jobs[3]))
        found, missing = report.receipts(log, attempt, True)
        self.assertEqual((len(found), len(missing)), (3, 9))
        with self.assertRaisesRegex(ValueError, 'Missing terminal'):
            report.receipts(log, attempt, False)
        for bad in (prefix.replace(study.launch, 'e'*64) + body, prefix + line(study.jobs[1]),
                    prefix + body + line(study.jobs[0])):
            log.write_text(bad)
            with self.assertRaises(ValueError):
                report.receipts(log, attempt, True)

    def test_family_changes_count_switches_with_the_correct_seat_and_same_controls(self):
        base = fixtures.OutcomesTest.games(72)
        new = deepcopy(base)
        new[1].winners['net', 'hard'] = 'runner'
        new[78].winners['net', 'hard'] = 'corp'
        new[32].winners['medium', 'net'] = 'corp'
        result = report.family_counts(base, new)
        self.assertEqual(result['corp'][base[1].families[0]]['hard'],
                         dict(games=12, baseline=12, fork=11, gained=0, lost=1, hard_control=0))
        self.assertEqual(result['corp'][base[78].families[0]]['hard']['gained'], 1)
        self.assertEqual(result['runner'][base[32].families[1]]['transfer'],
                         dict(games=36, baseline=36, fork=35, gained=0, lost=1, hard_control=36))
        with self.assertRaisesRegex(ValueError, 'openings'):
            report.family_counts(base, new[::-1])
        new[3].winners['medium', 'hard'] = 'corp'
        with self.assertRaisesRegex(ValueError, 'control'):
            report.family_counts(base, new)

    def test_one_rival_accounts_for_gain_and_each_arm_has_its_own_clock(self):
        games = fixtures.OutcomesTest.games
        grid = dict(initial=games(0), base=games(36), designs=games(36))
        for deal in grid['designs'][36:72]:
            deal.winners['net', 'past'] = 'corp'
        clocks = dict(base=dict(wall_s=3600), designs=dict(wall_s=1800))
        rows = {(r['seat'], r['group']): r for r in report.sensitivity(grid, clocks, 'base', 'designs')}
        self.assertEqual(len(rows), 10)
        a = rows['corp', 'transfer']
        self.assertAlmostEqual(a['pp'], 100/12)
        self.assertAlmostEqual(a['difference_pp_per_training_hour'], 100*(2/3-1/4))
        self.assertEqual(rows['corp', 'without_past']['games'], 288)
        self.assertEqual(rows['corp', 'without_past']['pp'], 0.)
        self.assertEqual(rows['runner', 'transfer']['pp'], 0.)
        self.assertAlmostEqual(min(a['omit_family_pp']['corp'].values()), 100*24/(132*3))
        with self.assertRaisesRegex(ValueError, 'clocks'):
            list(report.sensitivity(grid, dict(clocks, designs=dict(wall_s=0)), 'base', 'designs'))

    def test_worker_contrast_first_rollout_and_full_grid(self):
        root = Path(self.enterContext(TemporaryDirectory()))
        groups = {arm: fixtures.OutcomesTest.games(w) for arm, w in [('initial', 36), ('base', 72), ('next', 108)]}
        for queue, study in report.STUDIES.items():
            attempt = root / queue / 'attempt'
            attempt.mkdir(parents=True)
            seed, variant = next(iter(study.seeds)), next(iter(study.variants))
            first = 'a' * 64
            fork = study.treatment(seed, variant, PINS[report.PARENT])[study.key]
            rows = []
            for seat in ('corp', 'runner'):
                for group, rivals in report.GROUPS.items():
                    a, b, c = (36, 72, 108) if seat == 'corp' else (144, 144, 144)
                    rows.append(dict(end=249856, seat=seat, group=group, games=144*len(rivals),
                                     initial=a*len(rivals), baseline=b*len(rivals), fork=c*len(rivals),
                                     baseline_rate=b/144, fork_rate=c/144,
                                     **report.difference(groups['next'], groups['base'], seat, rivals)))
            rows = [dict(row, end=n) for n in study.panels[1:] for row in rows]
            data = dict(treatment=study.key, before=None, after=fork, initial_rollouts=[first, first],
                        same_initial_rollout=True, rows=rows)
            saved = dict(start=245760, deals=144, lanes=dict(scratch=data))
            name = f'{seed}-pair-base-{variant}'
            hashes = {f'{seed}-{job}': 'e'*64 for job in study.jobs[:3]}
            hashes[name] = write_tar(attempt / (name + '.tar.gz'), {f'reports/{name}.log': saved})
            start = ('same rows', 'same controls', groups['initial'])
            timing = dict(rollout_hashes=[first], assignments=['frozen'], wall_s=1800.)
            base = (timing, (start, *((None, None, groups['base']) for _ in study.panels[1:])))
            other = (timing, (start, *((None, None, groups['next']) for _ in study.panels[1:])))
            with patch.object(report, 'arm_data', side_effect=[base, other]):
                trial = report.trial(attempt, PINS, hashes, seed)
            self.assertNotIn('sensitivity', trial['pairs'][f'pair-base-{variant}'])
            with patch.object(report, 'arm_data', side_effect=[base, other]):
                expanded = report.trial(attempt, PINS, hashes, seed, diagnostics=True)
            extra = expanded['pairs'][f'pair-base-{variant}'].pop('sensitivity')
            self.assertEqual(len(extra), 10)
            self.assertEqual(expanded, trial)
            pair = trial['pairs'][f'pair-base-{variant}']['rows']
            if queue == report.LONG_RECENT:
                curve = trial['pairs']['pair-base-recent']['curve']
                primary = [r for r in curve if r['seat'] == 'corp' and r['group'] == 'medium_guarded']
                self.assertEqual([r['end'] for r in primary], [249856, 253952, 258048, 262144])
                self.assertTrue(all(r['games'] == 288 and r['pp'] == 25 for r in primary))
                self.assertEqual(primary[-1]['paired95_pp'], pair[0]['paired95_pp'])
            self.assertEqual((pair[0]['games'], pair[0]['pp']), (432, 25.))
            self.assertAlmostEqual(pair[0]['paired95_pp'][1], pair[1]['paired95_pp'][1])
            self.assertIsNone(pair[-1]['paired95_pp'])
            rows[0]['fork'] -= 1
            hashes[name] = write_tar(attempt / (name + '.tar.gz'), {f'reports/{name}.log': saved})
            for t, message in ((timing, 'worker report'), (dict(timing, rollout_hashes=['b'*64]), 'rollout')):
                with patch.object(report, 'arm_data', side_effect=[base, (t, other[1])]), \
                        self.assertRaisesRegex(ValueError, message):
                    report.trial(attempt, PINS, hashes, seed)
            with self.assertRaisesRegex(ValueError, 'grid'):
                report.results(groups['initial'][:-1], groups['base'][:-1], 1800.)


if __name__ == '__main__':
    unittest.main()
