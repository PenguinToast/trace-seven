"""A matched schedule must be independent of earlier game lengths and gradient steps."""
import json
import random
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from diagnose import withhold
from scale import arguments, assignments, checkpoint_config, digest, run, schedule
from train import rollout_jobs


class ScaleTest(unittest.TestCase):
    def test_evaluation_cadence_changes_only_panel_boundaries(self):
        # An off-grid fork still gets its first panel one interval after the anchor.
        base = list(schedule(18432, 2048, at=6144))
        self.assertEqual(base, list(schedule(18432, 2048, at=6144, eval_every=16384)))
        trial = list(schedule(18432, 2048, at=6144, eval_every=8192))
        fixed = dict(training='cadence', games=1024)
        for a, b in zip(base, trial, strict=True):
            self.assertEqual(dict(a, evaluate=a['end'] in (4096, 14336, 18432)), b)
            self.assertEqual(assignments(fixed, a), assignments(dict(fixed, eval_every=8192), b))
        for invalid in (0, -2048, 2048., 3000):
            with self.subTest(invalid=invalid), self.assertRaisesRegex(ValueError, 'eval-every'):
                list(schedule(16384, 2048, eval_every=invalid))

    def test_eval_every_pins_resumed_scratch_panels_and_keeps_one_field(self):
        root = Path(self.enterContext(TemporaryDirectory()))
        out = root / 'study'
        cli = [str(out), '--imitation', str(root / 'seed'), '--rival', str(root / 'past'),
               '--deals', 'cadence', '--lane', 'scratch', '--from-run', str(root),
               '--at', '245760', '--total', '262144', '--eval-every']
        with self.assertRaisesRegex(ValueError, 'eval-every'):
            run(arguments(cli + ['3072']))
        self.assertFalse(out.exists())

        # Resume a completed trajectory with no panels yet. Only panel.py may be launched.
        out.mkdir()
        torch.save(dict(schema=dict(version=2), metadata=dict(teacher_free=False),
                        config=dict(mechanics=True)), root / 'seed')
        (root / 'past').write_bytes(b'past')
        parent = root / 'scratch-245760.pt'
        parent.write_bytes(b'initial')
        anchor = dict(games=245760, models=dict(scratch=digest(parent)))
        for end in range(247808, 262145, 2048):
            file = out / f'scratch-{end}.pt'
            file.write_bytes(str(end).encode())
            file.with_suffix('.json').write_text(json.dumps(dict(sha256=digest(file))))
        calls = []

        def panel(cmd, **kwargs):
            self.assertEqual(Path(cmd[3]).name, 'panel.py')
            calls.append(Path(cmd[cmd.index('--checkpoint') + 1]).stem)
            self.assertEqual(cmd[cmd.index('--deals') + 1], 'cadence-development')
            self.assertEqual(Path(cmd[cmd.index('--past') + 1]), (root / 'past').resolve())
            folder = Path(cmd[4])
            folder.mkdir()
            (folder / 'report.json').write_text('{"seats":{}}')

        with patch('scale.load'), patch('scale.schema'), patch('scale.anchor', return_value=anchor), \
                patch('scale.runtime_identity', return_value={}), patch('scale.subprocess.run', panel), \
                patch('scale.sources', return_value='fixed'), patch('scale.print'):
            run(arguments(cli + ['4096']))
            run(arguments(cli + ['4096']))
            self.assertEqual(calls, [f'scratch-{n}' for n in range(245760, 262145, 4096)])
            self.assertEqual(json.loads((out / 'experiment.json').read_bytes())['fixed']['eval_every'], 4096)
            with self.assertRaisesRegex(RuntimeError, 'configuration changed'):
                run(arguments(cli[:-1]))

    def test_value_context_only_splits_new_scratch_checkpoints_at_an_existing_league_boundary(self):
        cli = ['out', '--imitation', 'seed', '--rival', 'frozen', '--deals', 'repeat',
               '--lane', 'scratch', '--from-run', 'parent', '--at', '256']
        self.assertFalse(arguments(cli).separate_value_context)
        args = arguments(cli + ['--separate-value-context'])
        settings = dict(lane=args.lane, at=args.at)
        control = list(schedule(512, 128, **settings))
        trial = list(schedule(512, 128, **settings, separate_value_context=args.separate_value_context))
        self.assertEqual(trial, control[:2] + [dict(s, separate_value_context=True) for s in control[2:]])
        fixed = dict(training='repeat', games=64, lane='scratch', config=dict(width=192, mechanics=True),
                     anchor=dict(games=args.at))
        split = dict(fixed, separate_value_context=True)
        for i, (before, after) in enumerate(zip(control, trial, strict=True)):
            self.assertEqual(assignments(fixed, before), assignments(split, after))
            self.assertEqual(checkpoint_config(fixed, before), fixed['config'])
            self.assertEqual(checkpoint_config(split, after),
                             dict(fixed['config'], separate_value_context=True) if i >= 2 else fixed['config'])
        self.assertNotIn('separate_value_context', fixed['config'])
        for config, step in [(split, control[2]), (fixed, trial[2]), (dict(split, config=dict(route_features=True)), trial[2])]:
            with self.assertRaisesRegex(ValueError, 'value context'):
                checkpoint_config(config, step)
        for bad in [dict(lane=None), dict(lane='imitation'), dict(at=0), dict(at=128), dict(at=257),
                    dict(scratch_routes=True), dict(imitation_routes=True), dict(critic_share=.5)]:
            with self.subTest(bad=bad), self.assertRaisesRegex(ValueError, 'value context'):
                list(schedule(512, 128, separate_value_context=True, **dict(settings, **bad)))

    def test_relation_forks_keep_the_parent_schedule_and_bind_new_checkpoints(self):
        anchor = dict(games=256, models=dict(scratch='7'*64))
        cfg = dict(width=192, depth=3, mechanics=True)
        fixed = dict(training='relationships', games=64, lane='scratch', training_seed=151,
                     config=cfg, anchor=anchor)
        base = list(schedule(512, 128, lane='scratch', at=256))
        for mode in ('server', 'breaker', 'designs', 'copies'):
            plan = dict(at=256, parent='7'*64, seed=151, mode=mode)
            arm = dict(fixed, relation_fork=plan)
            expanded = list(schedule(512, 128, lane='scratch', at=256, relation_fork=plan))
            self.assertEqual(expanded, base[:2] + [dict(s, relation_fork=plan) for s in base[2:]])
            for i, step in enumerate(expanded):
                self.assertEqual(assignments(arm, step), assignments(fixed, base[i]))
                self.assertEqual(checkpoint_config(arm, step),
                                 dict(cfg, relation_attention=mode) if i >= 2 else cfg)
            for drift in [dict(training_seed=157), dict(config=dict(cfg, width=256)),
                          dict(lane='imitation'), dict(critic_share=.25),
                          dict(relation_fork=dict(plan, parent='8'*64))]:
                self.assertRaises(ValueError, checkpoint_config, dict(arm, **drift), expanded[2])
            for extra in [dict(memory_credit='connected'), dict(critic_share=.25), dict(scratch_routes=True),
                          dict(depth_fork=dict(at=256, parent='7'*64, seed=151, layout='two-read', depth=5))]:
                with self.assertRaises(ValueError):
                    list(schedule(512, 128, lane='scratch', at=256, relation_fork=plan, **extra))

    def test_training_seeds_change_schedules_without_unpairing_the_critic_forks(self):
        cli = ['out', '--imitation', 'seed', '--rival', 'frozen', '--deals', 'repeat']
        fixed = dict(training='repeat', games=96)
        step = dict(start=1024, end=1216, past=512, curriculum=.4)
        default = assignments(fixed, step)
        self.assertEqual(default, assignments(dict(fixed, training_seed=arguments(cli).training_seed), step))
        seed = arguments(cli + ['--training-seed', '29']).training_seed
        trial = dict(fixed, training_seed=seed)
        new = assignments(trial, step)
        self.assertEqual(new, assignments(dict(trial, critic_share=.25), dict(step, critic_share=.25)))
        self.assertEqual(new[1:], assignments(trial, dict(step, start=1120)))
        self.assertTrue(all(a != b for a, b in zip(default, new, strict=True)))

    def test_ice_diversity_needs_a_frozen_pilot_but_route_features_start_immediately(self):
        for step in schedule(8192, 2048, scratch_ice=2., imitation_routes=True):
            if step['lane'] == 'imitation':
                self.assertTrue(step['route_features'])
                self.assertNotIn('past_ice_style', step)
            else:
                self.assertNotIn('route_features', step)
                self.assertEqual(step.get('past_ice_style', 0.), 2. if step['past'] else 0.)
        for kw in (dict(imitation_ice=float('inf')), dict(scratch_ice=-1.),
                   dict(scratch_style=1., scratch_ice=2.), dict(lane='scratch', imitation_routes=True)):
            with self.subTest(kw=kw), self.assertRaises(ValueError):
                list(schedule(8192, 2048, **kw))

    def test_milestones_are_opt_in_and_exclude_flatline_supervision_only_on_the_same_lane(self):
        cli = ['out', '--imitation', 'seed', '--rival', 'frozen', '--deals', 'branch']
        default = arguments(cli)
        self.assertEqual((default.scratch_milestones, default.imitation_milestones), ('none', 'none'))
        args = arguments(cli + ['--scratch-milestones', 'detached', '--imitation-milestones', 'shared'])
        self.assertEqual((args.scratch_milestones, args.imitation_milestones), ('detached', 'shared'))
        baseline = list(schedule(16384, 2048))
        self.assertTrue(all('milestones' not in step for step in baseline))
        both = list(schedule(16384, 2048, scratch_milestones=args.scratch_milestones,
                             imitation_milestones=args.imitation_milestones))
        self.assertEqual(both, [dict(s, milestones='detached' if s['lane'] == 'scratch' else 'shared')
                                for s in baseline])
        mixed = list(schedule(16384, 2048, scratch_milestones='shared', imitation_hazard='detached'))
        self.assertEqual(mixed, [dict(s, milestones='shared') if s['lane'] == 'scratch'
                                 else dict(s, hazard='detached') for s in baseline])
        for kwargs in [dict(scratch_milestones='unknown'), dict(lane='scratch', imitation_milestones='shared'),
                       dict(scratch_hazard='detached', scratch_milestones='shared'),
                       dict(imitation_hazard='shared', imitation_milestones='detached')]:
            with self.subTest(kwargs=kwargs), self.assertRaises(ValueError):
                list(schedule(16384, 2048, **kwargs))

    def test_lanes_and_resumed_runs_use_identical_deals_seats_and_exercises(self):
        args = SimpleNamespace(seed=17, matched=True, games=96, opponent='league', start=0,
                               curriculum=.5, deals='study')
        a, b = random.Random(0), random.Random(1)
        together = rollout_jobs(args, 1, a)
        random.Random(7).shuffle(together)
        args.start, args.games = 96, 48
        after_resume = rollout_jobs(args, 0, b) + rollout_jobs(args, 1, b)
        self.assertEqual(sorted(together, key=lambda j: j['index']), after_resume)
        self.assertEqual({(j['corp'], j['runner']) for j in together},
                         {('past', 'net'), ('net', 'past'), ('net', 'net')})
        self.assertTrue(any('practice' in j for j in together))
        self.assertTrue(any('practice' not in j for j in together))

    def test_frozen_opponents_are_strictly_older_and_budget_is_balanced(self):
        stages = list(schedule(16384, 2048))
        for lane in ('scratch', 'imitation'):
            steps = [s for s in stages if s['lane'] == lane]
            self.assertEqual([s['start'] for s in steps], list(range(0, 16384, 2048)))
            for s in steps:
                self.assertTrue(not s['past'] or 0 < s['past'] < s['start'])
            self.assertEqual([s['end'] for s in steps if s['evaluate']], [4096, 16384])
        long_run = list(schedule(65536, 2048))
        for lane in ('scratch', 'imitation'):
            self.assertEqual([s['end'] for s in long_run if s['evaluate'] and s['lane'] == lane],
                             [4096, 16384, 32768, 49152, 65536])

    def test_ablation_only_masks_other_registration(self):
        state = torch.tensor([[0], [1]])
        board = torch.tensor([[[8, 1], [13, 2], [8, 5], [13, 7], [0, 0]]]*2)
        masked = withhold(state, board)
        self.assertEqual(masked[0, 1].tolist(), [0, 0])
        self.assertEqual(masked[1, 0].tolist(), [0, 0])
        torch.testing.assert_close(masked[0, 0], board[0, 0])
        torch.testing.assert_close(masked[1, 1], board[1, 1])
        torch.testing.assert_close(masked[:, 2:], board[:, 2:])


if __name__ == '__main__':
    unittest.main()
