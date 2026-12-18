"""Synthetic archive and training records only. No workers or games."""
from hashlib import sha256
import io
import json
from pathlib import Path, PurePosixPath
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import critic_replicates as c


class Replicates(unittest.TestCase):
    def attempt(self, seeds, lanes):
        root = Path(self.enterContext(TemporaryDirectory()))
        folder = root / 'attempt'
        folder.mkdir()
        jobs = [dict(name=f'{seed}-{lane}-{part}') for seed in seeds for lane in lanes
                for part in (*c.ARMS, 'paired')]
        (root / 'jobs.json').write_text(json.dumps(dict(jobs=jobs)))
        (root / 'files.json').write_text('{}')
        return folder

    def test_scratch_only_uses_all_three_verified_pairs_and_default_keeps_both_lanes(self):
        a = self.attempt(['critic-a'], c.LANES)
        bc = self.attempt(['critic-b', 'critic-c'], ['scratch'])

        def verified(folder, jobs, files, completed, lane, seed):
            # Stand in for the archived game replay, retaining the per-seed summary inputs.
            return dict(seed=seed, lane=lane, initial_rollout=seed, assignments=[seed + '-schedule'],
                        training={arm: dict(games_per_hour=10) for arm in c.ARMS},
                        rows=[dict(seat='runner', group='transfer', pp=c.SEEDS[seed])],
                        source='same', scale='original' if seed == 'critic-a' else 'seeded'), {}

        with patch.object(c, 'trial', side_effect=verified) as checked:
            self.assertEqual(set(c.study([a])), set(c.LANES))
            checked.reset_mock()
            report = c.study([a, bc], scratch_only=True)
            self.assertEqual([call.args[-2:] for call in checked.call_args_list],
                             [('scratch', seed) for seed in c.SEEDS])
            self.assertEqual(set(report), {'scratch'})
            summary = report['scratch']['summary']
            self.assertEqual(summary['seeds'], 3)
            self.assertEqual(summary['rows'][0]['pp'], dict(mean=89 / 3, low=17, high=43))
            checked.side_effect = [verified(a, {}, {}, {}, 'scratch', 'critic-a'),
                                   ValueError('Invalid B archive')]
            with self.assertRaisesRegex(ValueError, 'Invalid B archive'):
                c.study([a, bc], scratch_only=True)

    def test_scratch_only_refuses_missing_or_duplicate_replicates_before_reading_results(self):
        a = self.attempt(['critic-a'], c.LANES)
        b = self.attempt(['critic-b'], ['scratch'])
        d = self.attempt(['critic-c'], ['scratch'])
        for folders in ([a, b], [b, d], [a, b, b, d]):
            with self.assertRaisesRegex(ValueError, 'exactly one pair'):
                c.study(folders, scratch_only=True)
        path = d.parent / 'jobs.json'
        jobs = c.read(path)['jobs']
        for missing in jobs:
            path.write_text(json.dumps(dict(jobs=[j for j in jobs if j != missing])))
            with self.assertRaisesRegex(ValueError, missing['name']):
                c.study([a, b, d], scratch_only=True)

    def test_report_requires_completed_bytes_and_regular_members(self):
        root = Path(self.enterContext(TemporaryDirectory()))
        folder = root / 'attempt'
        folder.mkdir()
        name = 'critic-b-scratch-paired'
        job = dict(name=name, outputs=[])
        path = folder / (name + '.tar.gz')

        def write(extra=None):
            with tarfile.open(path, 'w:gz') as tar:
                member = tarfile.TarInfo('reports/' + name + '.log')
                member.size = 2
                tar.addfile(member, io.BytesIO(b'{}'))
                if extra:
                    tar.addfile(extra)
            h = sha256(path.read_bytes()).hexdigest()
            (root / 'driver.log').write_text(f'{name} completed 1 0 {h} 100.0\n')
            return h

        digest = write()
        self.assertEqual(c.archive(folder, job, c.receipts(root)), ({}, digest))
        for damaged in [{}, {name: {'0'*64}}, {name: {digest, '0'*64}}]:
            with self.assertRaisesRegex(ValueError, 'receipt'):
                c.archive(folder, job, damaged)
        for path_in_tar in ['reports/' + name + '.log', '../elsewhere.log']:
            write(tarfile.TarInfo(path_in_tar))
            with self.assertRaisesRegex(ValueError, 'member'):
                c.archive(folder, job, c.receipts(root))

    def test_replicates_match_runtime_and_pins_but_use_distinct_training_seeds(self):
        fixed = dict(lane='scratch', training='critic-a', games=1024, groups=1, evaluation=144,
                     runtime=dict(version='1', executable='/tmp/a', sha256='bun'),
                     anchor=dict(games=245760, parent='parent', models=dict(scratch='current'),
                                 past=dict(scratch='opponent')), deterministic=True, rival='past',
                     imitation='init', source='old')
        files = {'.neural/long-f/experiment.json': 'parent',
                 '.neural/long-f/scratch-245760.pt': 'current',
                 '.neural/long-f/scratch-243712.pt': 'opponent',
                 '.neural/long-d/imitation-049152.pt': 'past',
                 '.neural/study/imit-v2.pt': 'init', 'bun': 'bun'}
        old = c.protocol(fixed, 'critic-a', 'scratch', files)
        new = dict(fixed, training='critic-b', training_seed=29, source='seeded',
                   runtime=dict(fixed['runtime'], executable='/tmp/b'))
        self.assertEqual(old, c.protocol(new, 'critic-b', 'scratch', files))
        for change in (dict(training='critic-a'), dict(training_seed=17), dict(rival='opponent'),
                       dict(groups=2), dict(anchor=dict(fixed['anchor'], parent='other'))):
            with self.subTest(change=change), self.assertRaises(ValueError):
                c.protocol(dict(new, **change), 'critic-b', 'scratch', files)

    def test_recompute_training_assignments_and_elapsed_time(self):
        step = list(c.schedule(133120, 2048, 2., lane='imitation', critic_share=.25))[-1]
        fixed = dict(critic_share=.25, games=1024, training='critic-b', training_seed=29,
                     anchor=dict(models=dict(imitation='initial'), past=dict(imitation='recent')),
                     rival='held-out')
        log = [dict(teacher_free=False, critic_share=.25, used_critic_share=True)]
        for schedule in c.assignments(fixed, step):
            log.append(dict(ordinary_finishes={'corp/points': 1024}, ordinary_by_pilot={}, learner={},
                            actor_gae=.8, value_lambda=.95, advantage_rms={}, schedule=schedule,
                            scheduled=1024, completed=1024, practice=0, critic_share=.25))
        log.extend([dict(ppo=dict(behavior_kl=.001)), dict(peak_MiB=7000, seconds=120)])
        lines = [json.dumps(r) for r in log]
        row = dict(c.stats(lines, critic_share=.25), log='arm.log', past_sha256='recent', sha256='new')
        root = c.Member({'arm.log': '\n'.join(lines).encode()}, PurePosixPath('.'))

        def calculate(**change):
            root.data['imitation-133120.json'] = json.dumps(dict(row, **change)).encode()
            return c.training(root, dict(fixed=fixed, steps=[step]), 'imitation', .25)[0]

        self.assertEqual(calculate()['games_per_hour'], 61440)
        for bad in [dict(seconds=60), dict(past_sha256='held-out')]:
            with self.assertRaises(ValueError):
                calculate(**bad)
        # Relabelling both arms with a different seed cannot pass the public schedule check.
        fixed.update(training='critic-c', training_seed=43)
        with self.assertRaises(ValueError):
            calculate()

    def test_spread_uses_seed_means_without_pooling_games_or_paired_intervals(self):
        def run(seed, pp, speed):
            return dict(seed=seed, initial_rollout=seed, assignments=[seed + '-schedule'],
                        training={arm: dict(games_per_hour=speed) for arm in c.ARMS},
                        rows=[dict(seat='runner', group='transfer', pp=pp, paired95_pp=[-9., 9.]),
                              dict(seat='runner', group='hard', pp=-pp)])
        a, b, d = run('critic-a', 5, 40), run('critic-b', -5, 35), run('critic-c', 6, 60)
        out = c.summarize([a, b, d])
        self.assertEqual(out['seeds'], 3)
        self.assertEqual(out['games_per_hour']['quarter'], dict(mean=45, low=35, high=60))
        self.assertEqual(out['rows'][0], dict(seat='runner', group='transfer', pp=dict(mean=2, low=-5, high=6)))
        self.assertEqual(out['rows'][1]['pp']['mean'], -2)
        for key in ('initial_rollout', 'assignments', 'seed'):
            with self.subTest(key=key), self.assertRaises(ValueError):
                c.summarize([a, dict(b, **{key: a[key]})])


if __name__ == '__main__':
    unittest.main()
