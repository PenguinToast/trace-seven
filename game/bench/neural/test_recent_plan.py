"""Exercise the longer Recent schedule and evidence without training or loading weights."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path, PurePosixPath
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from critic_replicates import Member
from segment_plan import control_reference
import recent_plan as plan
import turn_plan
import recent_replicates as recent
import test_horizon_replicates as fixture
from test_structure_replicates import PINS


class LongRecent(unittest.TestCase):
    def test_frozen_reference_tracks_arena_in_linux_path_order(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            neural = root / 'bench/neural'
            neural.mkdir(parents=True)
            source = neural / 'controls.py'
            source.write_text("raise RuntimeError('never import')\n"
                              "def reference_hash():\n    for pattern in ('bench/neural/*.ts', "
                              "'bench/neural/arena.py'):\n        pass\n")
            (neural / 'Z.ts').write_bytes(b'z\r\n')
            (neural / 'a.ts').write_bytes(b'a\n')
            arena = neural / 'arena.py'
            arena.write_bytes(b'first')
            expected = sha256(b'bench/neural/Z.ts\0z\n\0bench/neural/a.ts\0a\n\0'
                              b'bench/neural/arena.py\0first\0').hexdigest()
            self.assertEqual(control_reference(root, source.name), expected)
            arena.write_bytes(b'second')
            self.assertNotEqual(control_reference(root, source.name), expected)

    def test_seed_and_evaluation_bindings(self):
        jobs = []
        for old, seed in plan.PREVIOUS.seeds.items():
            prefix = '.neural/' + old
            base = prefix + '-scratch-base'
            for arm in ('base', 'recent'):
                name = f'{old}-scratch-{arm}'
                args = (f'.neural/recent-source/bench/neural/scale.py .neural/{name} --from-run .neural/long-f '
                        f'--at 245760 --total 249856 --lane scratch --imitation .neural/study/imit-v2.pt '
                        f'--rival {plan.structure.RIVAL} --deals {old} --control-cache {prefix}-controls '
                        f'--training-seed {seed} --eval-games 144 --games 1024 --deterministic').split()
                if arm == 'recent':
                    args.extend(['--initial-panels', base, '--fork-relation', 'recent'])
                jobs.append(dict(name=name, args=args, outputs=['.neural/' + name]))
            jobs.append(dict(name=old + '-pair-base-recent', outputs=[], args=[
                '.neural/recent-source/bench/neural/fork_curve.py', base, prefix+'-scratch-recent',
                '--lane', 'scratch', '--json']))
        new, lanes = plan.jobs(dict(jobs=jobs))
        plan.verify_jobs(new, lanes)
        triple, groups = turn_plan.jobs(dict(jobs=new))
        turn_plan.verify_jobs(triple, groups)
        self.assertEqual([len(group) for group in groups], [6, 6])
        self.assertEqual(triple[5]['args'][1:3], ['.neural/recent-g-scratch-recent', '.neural/recent-g-scratch-turn'])
        for key, value in [('--fork-relation', 'recent'), ('--eval-games', '72'),
                           ('--initial-panels', '.neural/recent-h-scratch-base'),
                           ('--control-cache', '.neural/recent-h-controls')]:
            wrong = deepcopy(triple)
            args = wrong[3]['args']
            args[args.index(key) + 1] = value
            with self.subTest(key=key), self.assertRaises(ValueError):
                turn_plan.verify_jobs(wrong, groups)
        wrong = deepcopy(triple)
        wrong[5]['args'][1] = '.neural/recent-g-scratch-base'
        with self.assertRaisesRegex(ValueError, 'comparison'):
            turn_plan.verify_jobs(wrong, groups)
        self.assertEqual(jobs[0]['name'], 'recent-c-scratch-base')
        self.assertTrue(set(plan.PREVIOUS.seeds.values()).isdisjoint(plan.LONG.seeds.values()))
        for k in ('--training-seed', '--control-cache', '--deals', '--initial-panels'):
            wrong = deepcopy(new)
            wrong[1]['args'][new[1]['args'].index(k)+1] = new[4]['args'][new[4]['args'].index(k)+1]
            with self.subTest(k=k), self.assertRaises(ValueError):
                plan.verify_jobs(wrong, lanes)

    def test_eight_mark_completion_not_an_old_two_block_terminal(self):
        root = Path(self.enterContext(TemporaryDirectory()))
        attempt = root / plan.TARGET.name / 'attempt-example'
        log = root / 'controller.log'
        prefix = (f'dual plan {plan.TARGET.name} {plan.LONG.launch}\nattempt {attempt}\n'
                  'device 0 recent-e-scratch-base 1\n')
        line = 'recent-e-scratch-base completed 9 8 ' + 'a'*64 + ' 10\n'
        log.write_text(prefix + line)
        self.assertEqual(recent.receipts(attempt, log)['recent-e-scratch-base']['blocks'], 8)
        self.assertEqual(len(plan.structure.receipts(log, attempt, True)[0]), 1)
        log.write_text(prefix + line.replace('9 8', '9 2'))
        for verify in (lambda: recent.receipts(attempt, log), lambda: plan.structure.receipts(log, attempt, True)):
            with self.assertRaises(ValueError):
                verify()

    def test_recent_training_uses_only_its_own_lagged_checkpoints_and_excludes_panels(self):
        seed = 'recent-e'
        exp = plan.structure.recipe(plan.LONG, PINS, seed, 'recent')
        prefix = '.neural/recent-e-scratch-recent'
        env = SimpleNamespace(seed=seed, fixed=exp['fixed'], prefix=prefix, where='/worker/'+prefix, data={})
        pins = {k: PINS[f'.neural/long-f/scratch-{k}.pt'] for k in (243712, 245760)}
        flags = ['--relation-fork', json.dumps(exp['fixed']['relation_fork'], sort_keys=True)]
        commands, time = [], 100
        for i, step in enumerate(exp['steps']):
            row = fixture.HorizonTest.add_block(env, step, 69275274+4096*i, pins)
            cmd = row['command']
            cmd[3] = cmd[3].replace('horizon-source', 'recent-source')
            cmd[cmd.index('--progress'):cmd.index('--progress')] = flags
            commands.append(dict(row, time=time))
            time += 50
            if step['evaluate']:
                commands.append(dict(command=['python', '-B', '-u', 'panel.py'], time=time))
                time += 200
        weights = {k: fixture.sha256(v).hexdigest() for k, v in env.data.items() if k.endswith('.pt')}

        def measure():
            data = {k: v if isinstance(v, bytes) else json.dumps(v).encode() for k, v in env.data.items()}
            return plan.structure.training(Member(data, PurePosixPath(prefix)), weights,
                                           fixture.lines(commands).decode(), exp, 'recent', baseline='base',
                                           source='recent-source', extra=flags, points=plan.LONG.panels)

        measured = measure()
        self.assertEqual((measured['games'], measured['wall_s'], len(measured['rollout_hashes'])), (16384, 400, 16))
        self.assertEqual(len(plan.LONG.panels), 5)
        # A later snapshot includes jobs and checkpoints beyond the requested panel.
        root = Member({}, PurePosixPath(prefix))
        experiment, subset, active, points = plan.structure.through_panel(
            plan.LONG, 'recent', root, exp, weights, fixture.lines(commands).decode(), blocks=4, available=8)
        self.assertEqual(points, plan.LONG.panels[:3])
        self.assertEqual(experiment['steps'], exp['steps'][:4])
        self.assertEqual(len(subset), 4)
        self.assertEqual([json.loads(line) for line in active.splitlines()], commands[:6])
        for end, available in [(3, 8), (4, 3), (4, 7)]:
            with self.assertRaises(ValueError):
                plan.structure.through_panel(plan.LONG, 'recent', root, exp, weights, fixture.lines(commands).decode(),
                                             blocks=end, available=available)
        prior = commands[3]['command'][-1]
        self.assertEqual(prior, env.where + '/scratch-247808.pt')
        commands[3]['command'][-1] = prior.replace('-recent/', '-base/')
        with self.assertRaisesRegex(ValueError, 'training command'):
            measure()
        commands[3]['command'][-1] = prior
        env.data[prefix+'/scratch-251904.json']['past_sha256'] = pins[245760]
        with self.assertRaisesRegex(ValueError, 'frozen opponent'):
            measure()
