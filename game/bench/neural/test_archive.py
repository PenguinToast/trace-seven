"""Forks change only the frozen same-lane policy, never deal assignments or the evaluation field."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from average import average
from fork_curve import compare, read
from model import Policy
from panel import digest
from scale import (LANES, anchor, archive_inputs, archive_opponent, arguments, assignments,
                   schedule, stats, validate_archive)
import test_fork_curve as panels


class ArchiveTest(unittest.TestCase):
    def test_age_is_relative_to_each_start_and_parity_to_each_fork(self):
        options = ['out', '--imitation', 'seed', '--rival', 'other', '--deals', 'study']
        self.assertEqual(arguments(options).archive_lag, 0)
        self.assertEqual(arguments(options + ['--archive-lag', '16384']).archive_lag, 16384)
        for at in (98304, 131072, 133120):
            end = at + 4 * 2048
            control = list(schedule(end, 2048, 2.))
            trial = list(schedule(end, 2048, 2., at=at, archive_lag=16384))
            self.assertEqual([dict(s, past=c['past']) for s, c in zip(trial, control, strict=True)], control)
            for lane in LANES:
                self.assertEqual([s['past'] for s in trial if s['lane'] == lane and s['start'] >= at],
                                 [at-2048, at-14336, at+2048, at-10240])
        for at, lag in [(0, 8), (4, 8), (9, 8), (8, 2), (8, 3), (14, 8)]:
            with self.subTest(at=at, lag=lag), self.assertRaises(ValueError):
                list(schedule(16, 2, at=at, archive_lag=lag))

    def block(self, root, fixed, step, *, pure=None, wrong_rollout=False):
        lane, start, end = step['lane'], step['start'], step['end']
        path = root / f'{lane}-{end:06d}.pt'
        at = fixed.get('anchor', {}).get('games', 0)
        history = dict(teacher_free=lane == 'scratch' if pure is None else pure, games=start,
                       belief_mode='shared', progress_schedule=dict(initial=0., fade=at + 8, start=at))
        records = [dict(prior_choices=start*3), history]
        for i, key in enumerate(assignments(fixed, step)):
            records += [dict(rollout_sha256=('6' if wrong_rollout and i else '5') * 64),
                        dict(scheduled=1, completed=1, practice=0, actor_gae=.8, value_lambda=.95,
                             ordinary_finishes={'corp/points': 1}, learner={'runner': 5, 'corp': 5},
                             ordinary_by_pilot={}, advantage_rms={'corp': .1, 'runner': .2}, schedule=key),
                        dict(ppo=dict(choices=3, behavior_kl=.01))]
        records.append(dict(seconds=1., peak_MiB=10))
        log = path.with_suffix('.100.log')
        lines = list(map(json.dumps, records))
        log.write_text('\n'.join(lines), encoding='utf8')
        torch.save(dict(schema=self.spec, config=self.net.config, catalog_hash=self.net.catalog_hash,
                        model=self.net.state_dict(), metadata=dict(history, games=end), step=end*3,
                        optimizer={'param_groups': [1]}), path)
        record = dict(step, **stats(lines, .8), log=log.name, sha256=digest(path))
        if at:
            past = step['past']
            opponent = (self.parent if past <= at else root) / f'{lane}-{past:06d}.pt'
            if 'archive' in fixed:
                self.assertEqual(archive_opponent(root, fixed, step), (opponent, digest(opponent)))
            record['past_sha256'] = digest(opponent)
        panels.write(path.with_suffix('.json'), record)
        return record['sha256']

    def parent_study(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.parent = Path(tmp.name).resolve()
        self.spec = dict(version=2, dimensions=dict(state=48, board=32, actions=36), cardIds=['sure_gamble'])
        self.net = Policy(self.spec, width=8, depth=1, mechanics=True)
        self.origin = dict(config=self.net.config, games=1, training='parent', progress=0., fade=8,
                           source='1' * 64, rival='3' * 64, imitation='7' * 64)
        self.steps = list(schedule(16, 2))
        panels.write(self.parent / 'experiment.json', dict(fixed=self.origin, steps=self.steps))
        for step in self.steps:
            if step['end'] in (6, 10, 14, 16):
                self.block(self.parent, self.origin, step)
        self.fixed = dict(self.origin, training='study', evaluation=4, deterministic=True, temperature=.6,
                          workers=2, parallel=4, groups=1, binary=True, headless=True,
                          anchor=anchor(self.parent, 16, 2, self.origin, self.spec))

    def branch(self, lag=12):
        steps = [s for s in schedule(24, 2, at=16, archive_lag=lag) if s['start'] >= 16]
        fixed = self.fixed.copy()
        if lag:
            fixed['archive_lag'] = lag
            fixed['archive'] = archive_inputs(self.parent, fixed, steps, self.spec)
        return dict(fixed=fixed, steps=steps)

    def study(self, lag):
        root = self.parent / str(lag)
        root.mkdir()
        plan = self.branch(lag)
        fixed = plan['fixed']
        panels.write(root / 'experiment.json', plan)
        for lane in LANES:
            panels.ForkTest.panel(self, root, fixed, lane, 16, fixed['anchor']['models'][lane], False)
        for step in plan['steps']:
            checkpoint = self.block(root, fixed, step)
            if step['evaluate']:
                panels.ForkTest.panel(self, root, fixed, step['lane'], step['end'], checkpoint, False)
        return root

    def test_parent_rejects_rehashed_wrong_lane_reserved_weights_and_sidecar_drift(self):
        self.parent_study()
        plan = self.branch()
        earlier = self.parent / 'scratch-000006.pt'
        original = self.fixed
        self.fixed = dict(original, rival=digest(earlier),
                          anchor=dict(original['anchor'], parent_rival=self.origin['rival']))
        with self.assertRaisesRegex(ValueError, 'reserved'):
            self.branch()
        self.fixed = original
        wrong = [dict(s) for s in plan['steps']]
        wrong[2]['past'] = 16
        with self.assertRaisesRegex(ValueError, 'schedule'):
            validate_archive(dict(plan, steps=wrong), self.spec)
        log = earlier.with_suffix('.100.log')
        log.write_bytes(log.read_bytes() + b'\n')
        with self.assertRaisesRegex(ValueError, 'provenance'):
            validate_archive(plan, self.spec)
        step = next(s for s in self.steps if s['lane'] == 'scratch' and s['end'] == 6)
        self.block(self.parent, self.origin, step, pure=False)
        with self.assertRaisesRegex(ValueError, 'ancestry'):
            self.branch()

    def test_compare_and_average_require_actual_opponents_and_equal_controls(self):
        self.parent_study()
        base, trial = self.study(0), self.study(12)
        result = compare(base, trial)
        for lane in LANES:
            self.assertEqual(result['lanes'][lane]['treatment'], 'archive_lag')
            self.assertEqual(result['lanes'][lane]['initial_rollouts'], ['5'*64] * 2)
        average(trial, trial / 'mean.pt', 'scratch', 24, 4, spec=self.spec)
        manifest = trial / 'experiment.json'
        plan = read(manifest)
        panels.write(manifest, dict(plan, fixed=dict(plan['fixed'], imitation_lr_scale=2.)))
        with self.assertRaisesRegex(ValueError, 'other settings'):
            compare(base, trial, 'scratch')
        panels.write(manifest, plan)
        for root in base, trial:
            path = root / 'scratch-000020.json'
            record = read(path)
            panels.write(path, dict(record, past_sha256='e'*64))
            with self.assertRaisesRegex(ValueError, 'frozen opponent'):
                compare(base, trial)
            panels.write(path, record)
        self.block(trial, plan['fixed'], plan['steps'][0], wrong_rollout=True)
        with self.assertRaisesRegex(ValueError, 'Rollouts changed'):
            compare(base, trial)
