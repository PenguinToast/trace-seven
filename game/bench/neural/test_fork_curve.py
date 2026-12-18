"""Single-lane interventions must keep the starting panel and matched deals."""
import hashlib
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from controls import control_checksum
from fork_curve import compare, initial_panel, read
from panel import digest
from scale import arguments, LANES, schedule, stats
from scorecard import evaluate, FINAL
from test_scorecard import fixtures


def write(path, value):
    path.write_text(json.dumps(value), encoding='utf8')


class ScheduleTest(unittest.TestCase):
    def test_temperature_applies_only_to_frozen_opponents(self):
        original = list(schedule(8192, 2048))
        self.assertEqual(list(schedule(8192, 2048, past_corp_temperature=1.)), original)
        self.assertEqual(list(schedule(8192, 2048, past_corp_temperature=.6)),
                         [dict(s, past_corp_temperature=.6) if s['past'] else s for s in original])
        for bad in [0., -1., True, float('nan'), float('inf')]:
            with self.assertRaisesRegex(ValueError, 'temperature'):
                list(schedule(8192, 2048, past_corp_temperature=bad))
        with self.assertRaisesRegex(ValueError, 'temperature'):
            list(schedule(8192, 2048, past_corp_temperature=.6, scratch_ice=2.))

    def test_runner_barrier_is_shared_and_zero_preserves_existing_plans(self):
        cli = ['out', '--imitation', 'seed', '--rival', 'frozen', '--deals', 'branch']
        self.assertEqual(arguments(cli).runner_barrier, 0.)
        amount = arguments(cli + ['--runner-barrier', '0.012']).runner_barrier
        self.assertEqual(amount, .012)
        for lane in (None, *LANES):
            original = list(schedule(8192, 2048, lane=lane))
            self.assertTrue(all('runner_barrier' not in step for step in original))
            self.assertEqual(original, list(schedule(8192, 2048, lane=lane, runner_barrier=0.)))
            self.assertEqual(list(schedule(8192, 2048, lane=lane, runner_barrier=amount)),
                             [dict(s, runner_barrier=amount) for s in original])
        for bad in (-.01, float('inf'), float('nan'), True):
            with self.subTest(bad=bad), self.assertRaisesRegex(ValueError, 'barrier'):
                list(schedule(8192, 2048, runner_barrier=bad))

    def test_default_flags_and_per_lane_treatments(self):
        args = arguments(['out', '--imitation', 'seed', '--rival', 'frozen', '--deals', 'branch'])
        self.assertEqual((args.lane, args.imitation_lr_scale, args.scratch_style), (None, 1., 0.))
        self.assertEqual((args.scratch_hazard, args.imitation_hazard), ('none', 'none'))
        self.assertEqual((args.scratch_gae, args.imitation_gae, args.new_rival), (.8, .8, False))
        self.assertEqual((args.scratch_pump_gae, args.imitation_pump_gae), (False, False))
        self.assertIsNone(args.initial_panels)
        self.assertIsNone(args.control_cache)
        baseline = list(schedule(36864, 2048))
        changed = list(schedule(36864, 2048, 2., 1.))
        for step, fork in zip(baseline, changed, strict=True):
            self.assertNotIn('past_style', step)
            expected = dict(step)
            if step['lane'] == 'imitation':
                expected['lr'] *= 2
            elif step['past']:
                expected['past_style'] = 1.
            self.assertEqual(fork, expected)
        for lane in LANES:
            single = list(schedule(36864, 2048, lane=lane))
            self.assertEqual(single, [s for s in baseline if s['lane'] == lane])
            treatment = list(schedule(36864, 2048, **{lane + '_hazard': 'shared'}))
            self.assertEqual(treatment, [dict(s, hazard='shared') if s['lane'] == lane else s for s in baseline])
            longer = list(schedule(36864, 2048, **{lane + '_gae': .95}))
            self.assertEqual(longer, [dict(s, gae=.95) if s['lane'] == lane else s for s in baseline])
            for blend in (0., .2):
                steps = list(schedule(36864, 2048, **{lane + '_main_credit': blend}))
                self.assertEqual(steps, [dict(s, main_credit=blend) if s['lane'] == lane else s for s in baseline])
            pumps = list(schedule(36864, 2048, **{lane + '_pump_gae': True}))
            self.assertEqual(pumps, [dict(s, pump_gae=True) if s['lane'] == lane else s for s in baseline])
        for kwargs in [dict(imitation_lr_scale=x) for x in (0, -1, float('inf'), float('nan'))] + [
                dict(scratch_style=-1), dict(scratch_style=float('nan')), dict(lane='unknown'),
                dict(lane='imitation', scratch_style=1.), dict(lane='scratch', imitation_lr_scale=2.),
                dict(lane='imitation', scratch_hazard='detached'), dict(imitation_hazard='invalid'),
                dict(lane='scratch', imitation_pump_gae=True), dict(scratch_pump_gae=1),
                dict(scratch_main_credit=float('nan')), dict(imitation_main_credit=.2, imitation_pump_gae=True),
                dict(lane='scratch', imitation_main_credit=0.), dict(scratch_main_credit=True),
                dict(scratch_gae=float('nan')), dict(imitation_gae=1.1), dict(lane='scratch', imitation_gae=0.)]:
            with self.subTest(kwargs=kwargs), self.assertRaises(ValueError):
                list(schedule(36864, 2048, **kwargs))


class ForkTest(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.base, self.fork = Path(tmp.name) / 'baseline', Path(tmp.name) / 'changed'
        self.anchor = dict(games=16, parent='c'*64, models=dict(scratch='a'*64, imitation='b'*64),
                           past=dict(scratch='e'*64, imitation='f'*64))
        self.study(self.base, False)
        self.study(self.fork, True)

    def study(self, root, changed):
        root.mkdir()
        fixed = dict(anchor=self.anchor, source='d'*64, games=4, evaluation=4, training='study',
                     imitation='7'*64, rival='3'*64, deterministic=True, temperature=.6, workers=2,
                     parallel=4, groups=1, binary=True, headless=True)
        if changed:
            fixed.update(imitation_lr_scale=2., scratch_style=1.)
        steps = [s for s in schedule(32, 8, 2. if changed else 1., float(changed)) if s['start'] >= 16]
        write(root / 'experiment.json', dict(fixed=fixed, steps=steps))
        for lane in LANES:
            self.panel(root, fixed, lane, 16, self.anchor['models'][lane], changed)
        for step in steps:
            lane, end = step['lane'], step['end']
            checkpoint = root / f'{lane}-{end:06d}.pt'
            checkpoint.write_bytes(f'{lane}/{end}/{changed}'.encode())
            assignments = [hashlib.sha256(f'{end}/{i}'.encode()).hexdigest() for i in (0, 1)]
            sha = digest(checkpoint)
            write(checkpoint.with_suffix('.json'), dict(step, scheduled=8, incomplete=0, assignments=assignments,
                                                        sha256=sha))
            if step['evaluate']:
                self.panel(root, fixed, lane, end, sha, changed)

    def panel(self, root, fixed, lane, end, checkpoint, changed):
        name = f'{lane}-{end:06d}'
        target = root / (name + '-panel-fake')
        summary = dict(report=target.name, lane=lane, end=end)
        if end == 16 and changed:
            initial_panel(self.base, target, fixed, lane, checkpoint)
            summary['initial_from'] = str(self.base)
        else:
            target.mkdir()
            all_rows = []
            for opponent in FINAL:
                rows = list(fixtures(4, (opponent,)))
                key = hashlib.sha256(opponent.encode()).hexdigest()
                for i, r in enumerate(rows):
                    r.update(deals='study-development', checkpoint=checkpoint, seed=17, selective=True,
                             binary=True, workers=2, parallel=4, groups=1, deterministic=True,
                             headless=True, split_controls=True, temperature=.6, control_key=key)
                    r['outcome'].update(i=i, reason='points', steps=7)
                    if 'net' in (r['corp'], r['runner']):
                        success = changed and r['index'] < 2 and opponent != 'hard'
                        r['outcome']['winner'] = 'corp' if (r['corp'] == 'net') == success else 'runner'
                checksum = control_checksum(key, [r for r in rows if 'net' not in (r['corp'], r['runner'])])
                for row in rows:
                    row['control_reference'] = checksum
                (target / (opponent + '.jsonl')).write_text(''.join(json.dumps(r) + '\n' for r in rows))
                all_rows.extend(rows)
            write(target / 'report.json', evaluate(all_rows, games=4, details=True))
        write(root / (name + '-dev.json'), summary)

    def test_temperature_changes_first_games_but_never_the_frozen_corp(self):
        for root, amount in [(self.base, 1.), (self.fork, .6)]:
            plan = read(root / 'experiment.json')
            fixed = plan['fixed']
            fixed.pop('scratch_style', None)
            fixed.pop('imitation_lr_scale', None)
            fixed['lane'] = 'scratch'
            setting = dict(past_corp_temperature=amount) if amount != 1. else {}
            fixed.update(setting)
            steps = plan['steps'] = [s for s in plan['steps'] if s['lane'] == 'scratch']
            for step in steps:
                block = root / f"scratch-{step['end']:06d}.json"
                body = read(block)
                for row in [step, body]:
                    row.pop('past_style', None)
                    row.update(setting)
                pin = self.anchor['past' if step['start'] == 16 else 'models']['scratch']
                log = block.with_suffix('.log')
                write(block, dict(body, past_sha256=pin, log=log.name))
                records = [dict(teacher_free=True, used_past_corp_temperature=amount != 1., **setting)]
                records.extend(dict(ordinary_finishes=4, schedule=h, **setting,
                                    rollout_sha256=('a' if amount == 1. else 'b')*64) for h in body['assignments'])
                log.write_text(''.join(json.dumps(r) + '\n' for r in records))
            write(root / 'experiment.json', plan)
        report = compare(self.base, self.fork)['lanes']['scratch']
        self.assertEqual(report['opponents'], ['e'*64, 'a'*64])
        records[-1].pop('past_corp_temperature')
        log.write_text(''.join(json.dumps(r) + '\n' for r in records))
        with self.assertRaisesRegex(ValueError, 'temperature'):
            compare(self.base, self.fork)
        records[-1].update(setting)
        log.write_text(''.join(json.dumps(r) + '\n' for r in records))
        write(block, dict(read(block), past_sha256='b'*64))
        with self.assertRaisesRegex(ValueError, 'pinned Corp'):
            compare(self.base, self.fork)

    def test_both_interventions_or_one_lanes_paired_deal_intervals(self):
        report = compare(self.base, self.fork)
        self.assertEqual(set(report['lanes']), set(LANES))
        for lane in LANES:
            trial = compare(self.base, self.fork, lane)
            self.assertEqual(trial['lanes'], {lane: report['lanes'][lane]})
            rows = trial['lanes'][lane]['rows']
            self.assertEqual(len(rows), 10)
            for r in rows:
                if r['group'] == 'transfer':
                    self.assertEqual((r['games'], r['initial'], r['baseline'], r['fork']), (12, 0, 0, 6))
                    self.assertEqual(r['delta'], .5)
                    self.assertAlmostEqual(r['paired95'][0], .5 - 1.959964 / 12**.5, places=6)
                if r['group'] == 'hard':
                    self.assertEqual(r['delta'], 0.)
                    self.assertIsNone(r['paired95'])
        file = self.fork / 'experiment.json'
        plan = read(file)
        plan['fixed']['lane'] = 'imitation'
        del plan['fixed']['scratch_style']
        plan['steps'] = [s for s in plan['steps'] if s['lane'] == 'imitation']
        write(file, plan)
        self.assertEqual(list(compare(self.base, self.fork)['lanes']), ['imitation'])

    def test_ice_can_change_the_first_opponent_but_route_weights_must_start_neutral(self):
        other = self.base.parent / 'routing'
        self.study(other, False)
        plan = read(other / 'experiment.json')
        plan['fixed'].update(scratch_routes=True, imitation_ice=2.)
        for step in plan['steps']:
            lane = step['lane']
            update = dict(route_features=True) if lane == 'scratch' else dict(past_ice_style=2.)
            step.update(update)
            for directory in (self.base, other):
                path = directory / f"{lane}-{step['end']:06d}.json"
                block = read(path)
                if directory == other:
                    block.update(update)
                block['log'] = path.stem + '.log'
                write(path, block)
                first = '1' if lane == 'scratch' or directory == self.base else '2'
                (directory / block['log']).write_text(json.dumps(dict(rollout_sha256=first*64)) + '\n'
                                                      + json.dumps(dict(rollout_sha256='3'*64)) + '\n')
        write(other / 'experiment.json', plan)
        lanes = compare(self.base, other)['lanes']
        self.assertEqual(lanes['scratch']['initial_rollout'], '1'*64)
        self.assertNotIn('initial_rollout', lanes['imitation'])
        path = other / 'imitation-000024.json'
        write(path, dict(read(path), past_ice_style=1.))
        with self.assertRaises(ValueError):
            compare(self.base, other)

    def test_gae_change_requires_matching_first_rollout_and_verified_credit_settings(self):
        self.check_credit('gae', .8, .95)

    def test_pump_credit_change_requires_matching_first_rollout_and_verified_settings(self):
        self.check_credit('pump_gae', False, True)

    def test_main_credit_change_requires_matching_first_rollout_and_verified_settings(self):
        self.check_credit('main_credit', None, .2)

    def test_critic_mix_checks_actor_inputs_logs_and_both_branches(self):
        for bad in (True, -.01, 1.01, float('nan')):
            with self.assertRaisesRegex(ValueError, 'Terminal mixture'):
                list(schedule(8192, 2048, terminal_mix=bad))
        other = self.base.parent / 'critic'
        self.study(other, False)
        for directory, mix in [(self.base, 0.), (other, .15)]:
            plan = read(directory / 'experiment.json')
            plan['fixed']['terminal_mix'] = mix
            steps = list(schedule(32, 8, terminal_mix=mix))
            self.assertEqual([s for s in steps if s['start'] >= 16],
                             [dict(s, terminal_mix=mix) for s in plan['steps']])
            for step in plan['steps']:
                step['terminal_mix'] = mix
                path = directory / f"{step['lane']}-{step['end']:06d}.json"
                block = read(path)
                block.update(terminal_mix=mix, log=path.stem + '.log')
                records = [dict(teacher_free=step['lane'] == 'scratch',
                                used_terminal_mix=bool(mix), terminal_mix=mix)]
                for i, assignment in enumerate(block['assignments']):
                    same = i == 0 and step['start'] == 16
                    actor = 'b'*64 if same or not mix else 'c'*64
                    records.append(dict(ordinary_finishes={}, schedule=assignment,
                                        rollout_sha256=actor, actor_sha256=actor, terminal_mix=mix,
                                        terminal_stats={seat: dict.fromkeys(('0-19', '20-79', '80+'), {})
                                                        for seat in ('corp', 'runner')}))
                (directory / block['log']).write_text('\n'.join(map(json.dumps, records)))
                block['critic'] = [dict(actor_sha256=r['actor_sha256'], stats=r['terminal_stats'])
                                   for r in records[1:]]
                write(path, block)
            write(directory / 'experiment.json', plan)
        result = compare(self.base, other)
        for lane in LANES:
            trial = result['lanes'][lane]
            self.assertEqual(trial['initial_actor'], 'b'*64)
            self.assertIn('scripted', {r['group'] for r in trial['rows']})
        path = other / 'scratch-000024.json'
        block = read(path)
        block['critic'][0]['actor_sha256'] = 'd'*64
        write(path, block)
        with self.assertRaisesRegex(ValueError, 'Actor advantages'):
            compare(self.base, other)
        block['critic'][0]['actor_sha256'] = 'b'*64
        block['terminal_mix'] = 0.
        write(path, block)
        with self.assertRaisesRegex(ValueError, 'Unverified or incomplete training block'):
            compare(self.base, other)

    def architecture_pair(self, settings, *, prefix='ctx'):
        import torch
        control = read(self.base / 'experiment.json')['fixed']
        control.update(lane='scratch', config=dict(width=192, depth=3, mechanics=True))
        roots = [self.base.parent / (prefix + str(i)) for i in range(2)]
        for split, root in enumerate(roots):
            root.mkdir()
            setting = settings[split]
            plan = setting.get('latent_fork')
            config = dict(control['config'], **(dict(latent_tokens=plan['tokens']) if plan else setting))
            depth = setting.get('depth_fork')
            if depth:
                config = dict(control['config'], depth=5)
                if depth['layout'] == 'two-read':
                    config['depth_layout'] = 'two-read'
            relation = setting.get('relation_fork')
            if relation:
                config = dict(control['config'], relation_attention=relation['mode'])
            memory = setting.get('memory_credit')
            if memory:
                config = dict(control['config'])
            metadata = dict(teacher_free=True, **(setting if plan or depth or memory or relation else {}))
            fixed = dict(control, **setting)
            steps = [dict(s, **setting) for s in list(schedule(32, 8, lane='scratch', at=16))[2:]]
            write(root / 'experiment.json', dict(fixed=fixed, steps=steps))
            self.panel(root, fixed, 'scratch', 16, self.anchor['models']['scratch'], False)
            for step in steps:
                end = step['end']
                checkpoint = root / f'scratch-{end:06d}.pt'
                torch.save(dict(schema=dict(version=2), config=config,
                                metadata=dict(metadata, games=end), optimizer=dict(step=end)), checkpoint)
                log = checkpoint.with_suffix('.log')
                jobs = ['7'*64, '8'*64]
                log.write_text('\n'.join(json.dumps(dict(ordinary_finishes={}, schedule=job, rollout_sha256=h*64))
                                         for job, h in zip(jobs, ('a', 'b' if split else 'c'), strict=True)))
                if any('memory_credit' in arm for arm in settings):
                    rows = [metadata]
                    for raw in log.read_text().splitlines():
                        event = json.loads(raw)
                        event['learner'] = dict(corp=60, runner=42)
                        if memory:
                            event['memory_suffix'] = dict(corp=dict(steps=28, choices=26),
                                                          runner=dict(steps=16, choices=8))
                        rows.extend([event, dict(ppo=dict(steps=102, choices=83)), dict(ppo=dict(steps=102, choices=83))])
                    log.write_text('\n'.join(map(json.dumps, rows)))
                pin = self.anchor['past' if end == 24 else 'models']['scratch']
                write(checkpoint.with_suffix('.json'), dict(step, scheduled=8, incomplete=0, log=log.name,
                                                            assignments=jobs, sha256=digest(checkpoint), past_sha256=pin))
                if step['evaluate']:
                    self.panel(root, fixed, 'scratch', end, digest(checkpoint), False)
        return roots

    def test_memory_credit_keeps_schedule_and_checks_first_rollouts_logs_and_checkpoint(self):
        control = list(schedule(32, 8, lane='scratch', at=16))
        arms = [dict(memory_credit=mode) for mode in ('detached', 'connected')]
        for arm in arms:
            trial = list(schedule(32, 8, lane='scratch', at=16, **arm))
            self.assertEqual(trial, control[:2] + [dict(s, **arm) for s in control[2:]])
        for extra in (dict(memory_credit='bogus'), dict(memory_credit='detached', critic_share=.5),
                      dict(memory_credit='connected', archive_lag=16),
                      dict(memory_credit='detached', separate_value_context=True)):
            with self.assertRaises(ValueError):
                list(schedule(32, 8, lane='scratch', at=16, **extra))
        for i, pair in enumerate(([{}, arms[0]], [{}, arms[1]], arms)):
            roots = self.architecture_pair(pair, prefix=f'memory-{i}')
            trial = compare(*roots)['lanes']['scratch']
            self.assertEqual((trial['treatment'], trial['initial_rollout']), ('memory_credit', 'a'*64))
            budget = trial['training_blocks']['fork'][0]
            self.assertEqual(budget['choices'], 166)
            self.assertEqual(budget['seats']['corp'], dict(steps=120, suffix=56, suffix_choices=52))
        log = roots[1] / 'scratch-000024.log'
        original = log.read_text()
        log.write_text(original.replace('a'*64, 'e'*64))
        with self.assertRaisesRegex(ValueError, 'Initial rollout'):
            compare(*roots)
        log.write_text(original.replace('"choices": 26', '"choices": 29'))
        with self.assertRaisesRegex(ValueError, 'suffix counts'):
            compare(*roots)
        log.write_text('\n'.join(original.splitlines()[:-1]))
        with self.assertRaisesRegex(ValueError, 'two epochs'):
            compare(*roots)
        log.write_text(original.replace('connected', 'detached'))
        with self.assertRaisesRegex(ValueError, 'memory credit in training log'):
            compare(*roots)
        log.write_text(original)
        cp = log.with_suffix('.pt')
        cp.write_bytes((roots[0] / cp.name).read_bytes())
        record = cp.with_suffix('.json')
        write(record, dict(read(record), sha256=digest(cp)))
        with self.assertRaisesRegex(ValueError, 'memory credit checkpoint'):
            compare(*roots)

    def test_relation_pairs_reject_changed_rollout_and_wrong_checkpoint_mode(self):
        plan = dict(at=16, parent=self.anchor['models']['scratch'], seed=17, mode='server')
        arms = [dict(relation_fork=plan), dict(relation_fork=dict(plan, mode='breaker'))]
        for i, pair in enumerate(([{}, arms[0]], [{}, arms[1]], arms)):
            roots = self.architecture_pair(pair, prefix=f'relation-{i}')
            data = compare(*roots)['lanes']['scratch']
            self.assertEqual((data['treatment'], data['same_initial_rollout']), ('relation_fork', True))
        log = roots[1] / 'scratch-000024.log'
        raw = log.read_text()
        log.write_text(raw.replace('a'*64, 'e'*64))
        with self.assertRaisesRegex(ValueError, 'Initial rollout'):
            compare(*roots)
        log.write_text(raw)
        cp = log.with_suffix('.pt')
        cp.write_bytes((roots[0] / cp.name).read_bytes())
        record = cp.with_suffix('.json')
        write(record, dict(read(record), sha256=digest(cp)))
        with self.assertRaisesRegex(ValueError, 'relation checkpoint'):
            compare(*roots)

    def test_depth_pairs_bind_the_seed_layout_opponent_and_pre_update_rollout(self):
        plan = dict(at=16, parent=self.anchor['models']['scratch'], depth=5, seed=109, layout='two-read')
        arms = [dict(depth_fork=plan), dict(depth_fork=dict(plan, layout='alternating'))]
        for i, pair in enumerate(([{}, arms[0]], [{}, arms[1]], arms)):
            roots = self.architecture_pair(pair, prefix=f'depth-{i}')
            comparison = compare(*roots)['lanes']['scratch']
            self.assertEqual((comparison['treatment'], comparison['same_initial_rollout']), ('depth_fork', True))
        log = roots[1] / 'scratch-000024.log'
        original = log.read_text()
        log.write_text(original.replace('a'*64, 'e'*64))
        with self.assertRaisesRegex(ValueError, 'Initial rollout'):
            compare(*roots)
        log.write_text(original)
        cp = log.with_suffix('.pt')
        cp.write_bytes((roots[0] / cp.name).read_bytes())
        record = cp.with_suffix('.json')
        write(record, dict(read(record), sha256=digest(cp)))
        with self.assertRaisesRegex(ValueError, 'depth checkpoint'):
            compare(*roots)
        arms[1]['depth_fork']['seed'] = 113
        roots = self.architecture_pair(arms, prefix='seed')
        with self.assertRaisesRegex(ValueError, 'fixed depth seed'):
            compare(*roots)

    def test_latent_split_requires_identical_pre_update_rollouts_and_pinned_metadata(self):
        plan = dict(at=16, parent=self.anchor['models']['scratch'], tokens=16, seed=29, fraction=0.)
        settings = [dict(latent_fork=dict(plan, fraction=f)) for f in (0., .01)]
        roots = self.architecture_pair(settings, prefix='fraction')
        self.assertTrue(compare(*roots)['lanes']['scratch']['same_initial_rollout'])
        log = roots[1] / 'scratch-000024.log'
        old = log.read_text()
        log.write_text(old.replace('a'*64, 'f'*64))
        with self.assertRaisesRegex(ValueError, 'Initial rollout'):
            compare(*roots)
        log.write_text(old)
        checkpoint = log.with_suffix('.pt')
        checkpoint.write_bytes((roots[0] / checkpoint.name).read_bytes())
        record = checkpoint.with_suffix('.json')
        write(record, dict(read(record), sha256=digest(checkpoint)))
        with self.assertRaisesRegex(ValueError, 'latent checkpoint'):
            compare(*roots)

    def test_latent_count_records_numerical_rollout_drift_and_rejects_unmatched_settings(self):
        plan = dict(at=16, parent=self.anchor['models']['scratch'], tokens=16, seed=29, fraction=0.)
        roots = self.architecture_pair([{}, dict(latent_fork=plan)], prefix='size')
        log = roots[1] / 'scratch-000024.log'
        log.write_text(log.read_text().replace('a'*64, 'f'*64))
        comparison = compare(*roots)['lanes']['scratch']
        self.assertEqual(comparison['initial_rollouts'], ['a'*64, 'f'*64])
        self.assertFalse(comparison['same_initial_rollout'])
        manifest = roots[1] / 'experiment.json'
        study = read(manifest)
        for change in (dict(at=8), dict(parent='9'*64), dict(tokens=15), dict(seed=True), dict(fraction=2.)):
            study['fixed']['latent_fork'] = dict(plan, **change)
            write(manifest, study)
            with self.assertRaisesRegex(ValueError, 'latent'):
                compare(*roots)
        mixed = self.architecture_pair([dict(latent_fork=plan), dict(latent_fork=dict(plan, tokens=32, fraction=.01))],
                                       prefix='mixed')
        with self.assertRaisesRegex(ValueError, 'split fraction'):
            compare(*mixed)

    def test_value_context_requires_the_same_initial_games_and_distinct_checkpoint_configs(self):
        roots = self.architecture_pair([{}, dict(separate_value_context=True)])
        comparison = compare(*roots)['lanes']['scratch']
        self.assertEqual((comparison['treatment'], comparison['initial_rollout']), ('separate_value_context', 'a'*64))
        log = roots[1] / 'scratch-000024.log'
        original = log.read_text()
        log.write_text(original.replace('a'*64, 'c'*64))
        with self.assertRaisesRegex(ValueError, 'Initial rollout'):
            compare(*roots)
        log.write_text(original)
        path = log.with_suffix('.json')
        metrics = read(path)
        write(path, dict(metrics, past_sha256='9'*64))
        with self.assertRaisesRegex(ValueError, 'past opponent'):
            compare(*roots)
        # A donor checkpoint with a valid digest but no new projection must also fail.
        checkpoint = path.with_suffix('.pt')
        checkpoint.write_bytes((roots[0] / checkpoint.name).read_bytes())
        write(path, dict(metrics, sha256=digest(checkpoint)))
        with self.assertRaisesRegex(ValueError, 'value context checkpoint'):
            compare(*roots)

    def test_critic_share_changes_only_learning_after_first_rollout(self):
        steps = list(schedule(32, 8))
        self.assertEqual(steps, list(schedule(32, 8, critic_share=1.)))
        self.assertEqual(list(schedule(32, 8, critic_share=.25)), [dict(s, critic_share=.25) for s in steps])
        for bad in (-.01, 1.01, float('nan'), True):
            with self.assertRaises(ValueError):
                list(schedule(32, 8, critic_share=bad))
        other = self.base.parent / 'critic'
        self.study(other, False)
        plan = read(other / 'experiment.json')
        plan['fixed']['critic_share'] = .25
        for step in plan['steps']:
            step['critic_share'] = .25
            for directory in (self.base, other):
                path = directory / f"{step['lane']}-{step['end']:06d}.json"
                block = read(path)
                block['log'] = path.stem + '.log'
                treatment = directory == other
                setting = dict(critic_share=.25) if treatment else {}
                block.update(setting)
                log = [dict(teacher_free=step['lane'] == 'scratch', used_critic_share=treatment, **setting)]
                for i, deal in enumerate(block['assignments']):
                    log.append(dict(schedule=deal, ordinary_finishes={},
                                    rollout_sha256='d'*64 if not i else ('e' if treatment else 'f')*64, **setting))
                write(path, block)
                (directory / block['log']).write_text('\n'.join(map(json.dumps, log)))
        write(other / 'experiment.json', plan)
        report = compare(self.base, other)
        for lane in LANES:
            trial = report['lanes'][lane]
            self.assertEqual((trial['treatment'], trial['before'], trial['after'], trial['initial_rollout']),
                             ('critic_share', 1., .25, 'd'*64))
        path = other / 'scratch-000024.log'
        records = list(map(json.loads, path.read_text().splitlines()))
        for i, change, message in [(0, dict(used_critic_share=False), 'gradient share'),
                                   (1, dict(rollout_sha256='b'*64), 'Initial rollout'),
                                   (2, dict(critic_share=1.), 'gradient share'),
                                   (2, dict(schedule='f'*64), 'assignments')]:
            changed = records.copy()
            changed[i] = dict(records[i], **change)
            path.write_text('\n'.join(map(json.dumps, changed)))
            with self.assertRaisesRegex(ValueError, message):
                compare(self.base, other)

    def test_runner_barrier_matches_first_rollouts_and_checks_both_lanes_and_every_epoch(self):
        other = self.base.parent / 'barrier'
        self.study(other, False)
        plan = read(other / 'experiment.json')
        setting = dict(runner_barrier=.02)
        plan['fixed'].update(setting)
        empty = dict(menus=0, ability_menus=0, ability_mass=0., play_mass=0., cross_entropy=0.)
        active = dict(menus=3, ability_menus=2, ability_mass=.25, play_mass=.4, cross_entropy=1.2)
        for step in plan['steps']:
            step.update(setting)
            for directory in (self.base, other):
                path = directory / f"{step['lane']}-{step['end']:06d}.json"
                block = read(path)
                block['log'] = path.stem + '.log'
                enabled = directory == other
                coefficient = setting if enabled else {}
                block.update(coefficient)
                log = [dict(teacher_free=step['lane'] == 'scratch', used_runner_barrier=enabled, **coefficient)]
                for i, summary in enumerate((empty, active)):
                    g = dict(scheduled=4, completed=4, practice=0, learner={}, ordinary_finishes={},
                             ordinary_by_pilot={}, schedule=block['assignments'][i],
                             rollout_sha256='a'*64 if i == 0 else ('b' if enabled else 'c')*64, **coefficient)
                    ppo = dict(behavior_kl=.01)
                    if enabled:
                        ppo['runner_exploration'] = summary
                    log.extend([g, dict(ppo=ppo)])
                log.append(dict(seconds=1., peak_MiB=0))
                lines = list(map(json.dumps, log))
                block.update(stats(lines, **coefficient))
                write(path, block)
                (directory / block['log']).write_text('\n'.join(lines))
        write(other / 'experiment.json', plan)
        report = compare(self.base, other)
        for lane in LANES:
            trial = report['lanes'][lane]
            self.assertEqual((trial['treatment'], trial['before'], trial['after'], trial['initial_rollout']),
                             ('runner_barrier', 0., .02, 'a'*64))
        plan['fixed']['scratch_gae'] = .9
        write(other / 'experiment.json', plan)
        with self.assertRaisesRegex(ValueError, 'only the Runner barrier'):
            compare(self.base, other, 'imitation')
        del plan['fixed']['scratch_gae']
        write(other / 'experiment.json', plan)
        path = other / 'scratch-000024.log'
        records = list(map(json.loads, path.read_text().splitlines()))
        for index, change, error in [(0, {'used_runner_barrier': False}, 'setting'),
                                     (3, {'runner_barrier': 0.}, 'setting'),
                                     (3, {'schedule': 'a'*64}, 'assignments'),
                                     (2, {'ppo': dict(behavior_kl=.01)}, 'diagnostics'),
                                     (1, {'rollout_sha256': 'e'*64}, 'Initial rollout')]:
            changed = records.copy()
            changed[index] = dict(records[index], **change)
            path.write_text('\n'.join(map(json.dumps, changed)))
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, error):
                compare(self.base, other)

    def check_credit(self, key, before, after):
        other = self.base.parent / key
        self.study(other, False)
        plan = read(other / 'experiment.json')
        plan['fixed'].update({lane + '_' + key: after for lane in LANES})
        for step in plan['steps']:
            step[key] = after
            for directory in (self.base, other):
                path = directory / f"{step['lane']}-{step['end']:06d}.json"
                block = read(path)
                if directory == other:
                    block[key] = after
                    if key == 'main_credit':
                        block['main_advantage'] = [dict(corp={}, runner={})] * 2
                    if key == 'pump_gae':
                        block['pump_advantage'] = [dict(eligible=dict(count=1, rms=.5),
                                                       other=dict(count=3, rms=.7))] * 2
                block['log'] = path.stem + '.log'
                write(path, block)
                hashes = [block['assignments'][0], '1'*64 if directory == other else '2'*64]
                (directory / block['log']).write_text(''.join(json.dumps(dict(rollout_sha256=h)) + '\n'
                                                              for h in hashes))
        write(other / 'experiment.json', plan)
        report = compare(self.base, other)
        for lane in LANES:
            trial = report['lanes'][lane]
            self.assertEqual((trial['treatment'], trial['before'], trial['after']), (lane + '_' + key, before, after))
        path = self.base / 'scratch-000024.json'
        block = read(path)
        write(path, dict(block, **{key: after}))
        with self.assertRaisesRegex(ValueError, 'Incorrect treatment'):
            compare(self.base, other)
        write(path, block)
        (other / block['log']).write_text((json.dumps(dict(rollout_sha256='1'*64)) + '\n') * 2)
        with self.assertRaisesRegex(ValueError, 'Initial rollout'):
            compare(self.base, other)

    def test_disallow_unmatched_anchors_wrong_settings_and_edited_initial_results(self):
        fixed = read(self.fork / 'experiment.json')['fixed']
        for change in [dict(source='9'*64), dict(workers=3), dict(temperature=.4), dict(rival='8'*64),
                       dict(anchor={**self.anchor, 'parent': '0'*64})]:
            with self.assertRaisesRegex(ValueError, 'same anchor'):
                initial_panel(self.base, self.fork / 'bad', dict(fixed, **change), 'scratch', 'a'*64)
        with self.assertRaisesRegex(ValueError, 'same anchor'):
            initial_panel(self.base, self.fork / 'bad', fixed, 'scratch', 'b'*64)
        path = self.fork / 'scratch-000016-panel-fake' / 'hard.jsonl'
        rows = [json.loads(l) for l in path.read_text().splitlines()]
        rows[-1]['outcome']['steps'] += 1
        path.write_text(''.join(json.dumps(r) + '\n' for r in rows))
        with self.assertRaisesRegex(ValueError, 'Initial evaluation'):
            compare(self.base, self.fork)

    def test_reject_stale_intermediate_block_or_partial_assignment(self):
        path = self.fork / 'imitation-000024.json'
        old = read(path)
        for change in [dict(assignments=list(reversed(old['assignments']))), dict(sha256='8'*64),
                       dict(incomplete=1), dict(lr=old['lr']/2), dict(assignments=old['assignments'][:1])]:
            write(path, dict(old, **change))
            with self.subTest(change=change), self.assertRaises(ValueError):
                compare(self.base, self.fork)

    def test_reject_candidate_reuse_and_changed_controls(self):
        path = self.fork / 'scratch-000032-panel-fake' / 'past.jsonl'
        rows = [json.loads(l) for l in path.read_text().splitlines()]
        rows[0]['outcome']['steps'] += 1
        path.write_text(''.join(json.dumps(r) + '\n' for r in rows))
        with self.assertRaisesRegex(ValueError, 'control|Control'):
            compare(self.base, self.fork)
        for opponent in FINAL:
            source = self.fork / 'scratch-000016-panel-fake' / (opponent + '.jsonl')
            (path.parent / source.name).write_bytes(source.read_bytes())
        with self.assertRaisesRegex(ValueError, 'checkpoint'):
            compare(self.base, self.fork)

    def test_hazard_comparison_reports_paired_runner_flatlines_and_rejects_multiple_changes(self):
        plan_path = self.fork / 'experiment.json'
        plan = read(plan_path)
        plan['fixed']['imitation_hazard'] = 'shared'
        write(plan_path, plan)
        with self.assertRaisesRegex(ValueError, 'one intervention'):
            compare(self.base, self.fork, 'imitation')
        del plan['fixed']['imitation_lr_scale']
        for step in plan['steps']:
            if step['lane'] == 'imitation':
                step.update(hazard='shared', lr=step['lr']/2)
                f = self.fork / f"imitation-{step['end']:06d}.json"
                write(f, dict(read(f), **step, last=dict(hazard=dict(mode='shared'))))
        write(plan_path, plan)
        for opponent in FINAL:
            path = self.base / 'imitation-000032-panel-fake' / (opponent + '.jsonl')
            games = [json.loads(line) for line in path.read_text().splitlines()]
            for game in games:
                if game['runner'] == 'net' and game['index'] < 2:
                    game['outcome']['reason'] = 'flatline'
            path.write_text(''.join(json.dumps(g) + '\n' for g in games))
        result = compare(self.base, self.fork)
        self.assertEqual(result['lanes']['scratch']['treatment'], 'scratch_style')
        trial = result['lanes']['imitation']
        self.assertEqual(trial['treatment'], 'imitation_hazard')
        for row in trial['rows']:
            if row['seat'] == 'corp':
                self.assertNotIn('flatline_losses', row)
            elif row['group'] == 'transfer':
                losses = row['flatline_losses']
                self.assertEqual((losses['baseline'], losses['fork'], losses['delta']), (6, 0, -.5))
                self.assertAlmostEqual(losses['paired95'][1], -.5 + 1.959964 / 12**.5, places=6)

    def test_detached_head_requires_identical_rollouts_and_candidate_results(self):
        self.check_detached_head('hazard')

    def test_detached_milestones_require_identical_rollouts_and_candidate_results(self):
        self.check_detached_head('milestones')

    def check_detached_head(self, head):
        # Repeat the baseline with a different file hash but unchanged results.
        other = self.base.parent / 'detached'
        self.study(other, False)
        plan = read(other / 'experiment.json')
        plan['fixed']['scratch_' + head] = 'detached'
        for step in plan['steps']:
            if step['lane'] != 'scratch':
                continue
            step[head] = 'detached'
            name = f"scratch-{step['end']:06d}"
            for directory in (self.base, other):
                path = directory / (name + '.json')
                block = read(path)
                block['log'] = name + '.log'
                if directory == other:
                    path.with_suffix('.pt').write_bytes((name + '/probe').encode())
                    block.update({head: 'detached'}, last={head: dict(mode='detached')},
                                 sha256=digest(path.with_suffix('.pt')))
                    if step['evaluate']:
                        for p in (directory / (name + '-panel-fake')).glob('*.jsonl'):
                            rows = (dict(json.loads(s), checkpoint=block['sha256'])
                                    for s in p.read_text().splitlines())
                            p.write_text(''.join(json.dumps(r) + '\n' for r in rows))
                write(path, block)
                log = directory / block['log']
                log.write_text(''.join(json.dumps(dict(rollout_sha256=k)) + '\n' for k in block['assignments']))
        write(other / 'experiment.json', plan)
        report = compare(self.base, other)
        self.assertEqual(report['lanes']['scratch']['identical_rollouts'], 4)
        panel = other / 'scratch-000032-panel-fake' / 'medium.jsonl'
        games = [json.loads(line) for line in panel.read_text().splitlines()]
        games[-1]['outcome']['steps'] += 1
        panel.write_text(''.join(json.dumps(game) + '\n' for game in games))
        with self.assertRaisesRegex(ValueError, 'Evaluation games changed'):
            compare(self.base, other)
        log.write_text(''.join(json.dumps(dict(rollout_sha256='0'*64)) + '\n' for _ in range(2)))
        with self.assertRaisesRegex(ValueError, 'Rollouts changed'):
            compare(self.base, other)

    def test_shared_milestones_change_only_after_the_same_initial_rollout(self):
        other = self.base.parent / 'shared'
        self.study(other, False)
        for root, mode in [(self.base, 'detached'), (other, 'shared')]:
            plan = read(root / 'experiment.json')
            plan['fixed']['imitation_milestones'] = mode
            for step in plan['steps']:
                if step['lane'] != 'imitation':
                    continue
                step['milestones'] = mode
                path = root / f"imitation-{step['end']:06d}.json"
                block = dict(read(path), milestones=mode, last=dict(milestones=dict(mode=mode)),
                             log=path.stem + '.log')
                write(path, block)
                hashes = [block['assignments'][0], '1'*64 if mode == 'shared' else '2'*64]
                (root / block['log']).write_text(''.join(json.dumps(dict(rollout_sha256=h)) + '\n'
                                                         for h in hashes))
            write(root / 'experiment.json', plan)
        trial = compare(self.base, other)['lanes']['imitation']
        self.assertEqual((trial['treatment'], trial['before'], trial['after']),
                         ('imitation_milestones', 'detached', 'shared'))
        path = other / 'imitation-000024.json'
        block = read(path)
        self.assertEqual(trial['initial_rollout'], block['assignments'][0])
        write(path, dict(block, last=dict(milestones=dict(mode='detached'))))
        with self.assertRaisesRegex(ValueError, 'Incorrect treatment'):
            compare(self.base, other)
        write(path, block)
        (other / block['log']).write_text((json.dumps(dict(rollout_sha256='0'*64)) + '\n') * 2)
        with self.assertRaisesRegex(ValueError, 'Initial rollout'):
            compare(self.base, other)


if __name__ == '__main__':
    unittest.main()
