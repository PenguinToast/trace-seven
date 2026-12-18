"""Synthetic queue timing evidence, without running a simulator or trainer."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path, PurePosixPath
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import critic_throughput as speed


def records():
    """A 2,048-game block with two rollouts, one unfinished training game."""
    row = dict(learner_steps={'runner': 17, 'corp': 13}, seconds=12., scheduled=2048,
               assignments=['first', 'second'], incomplete=1, exercises=201, peak_MiB=1234, max_kl=.012)
    lines = [dict(prior_choices=100)]
    for i, key in enumerate(row['assignments']):
        lines += [dict(ordinary_finishes={}, learner=dict(corp=7-i, runner=8+i), iteration=i+1,
                       schedule=key, scheduled=1024, completed=1024-i, rollout_seconds=3.),
                  dict(ppo=dict(steps=15, choices=9+i)), dict(ppo=dict(steps=15, choices=9+i)),
                  dict(iteration_seconds=5.5, ppo_seconds=2.4, save_seconds=.1)]
    return row, lines


class Throughput(unittest.TestCase):
    def test_load_filters_panels_and_does_not_bridge_a_failed_poll(self):
        ids = ['GPU-a', 'GPU-b']
        jobs = [dict(slot=s, name=str(s), blocks=[dict(start=100+s, end=115+s)]) for s in (0, 1)]
        header = dict(start_unix=100., devices=ids, interval=2., gated=True)
        rows = [header, dict(identity={uid: dict(uuid=uid) for uid in ids})]
        for t in (2, 4, 6, 8, 10, 12, 14):
            gpu = {uid: dict.fromkeys(speed.METRICS, value) for uid, value in zip(ids, (80, 60))}
            if t == 8:
                rows.append(dict(t=t, error='missed poll'))
            else:
                rows.append(dict(t=t, gpu=gpu, busy=[True, True], container=dict(usage_usec=t*2_000_000)))
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / 'load.jsonl'
            path.write_text(''.join(json.dumps(row)+'\n' for row in rows))
            report = speed.joint_load(path, jobs)
            self.assertEqual((report['samples'], report['sampled_s']), (4, 4))
            self.assertEqual(report['container']['mean_cpu_cores'], 2.)
            self.assertEqual(report['both_ge80_fraction'], 0.)
            self.assertEqual([d['util_pct']['mean'] for d in report['gpu']], [80, 60])
            header['devices'] = list(reversed(ids))
            path.write_text(''.join(json.dumps(row)+'\n' for row in rows))
            with self.assertRaisesRegex(ValueError, 'GPU order'):
                speed.joint_load(path, jobs)

    def test_learner_decisions_count_once_per_rollout_and_incomplete_games_are_excluded(self):
        row, lines = records()
        result = speed._block(lines, row, 20., 35., 1024)
        self.assertEqual((result['learner_steps'], result['choices'], result['completed']), (30, 19, 2047))
        self.assertEqual((result['rollout_s'], result['ppo_s'], result['save_s']), (6., 4.8, .2))
        wrong = deepcopy(lines)
        wrong[3]['ppo']['choices'] = 8
        for data in (wrong, lines[:-1], [*lines, dict(early_stop='behavior_kl')]):
            with self.assertRaises(ValueError):
                speed._block(data, row, 20., 35., 1024)
        with self.assertRaises(ValueError):
            speed._block(lines, row, 20., 30., 1024)

    def test_command_boundaries_exclude_reused_panel_and_detect_missing_optimizer_updates(self):
        root = speed.critic.Member({}, PurePosixPath('run'))
        plan = dict(fixed=dict(anchor=dict(games=0), games=1024, training_seed=29, training='critic-b'),
                    steps=[])
        report = [dict(end=0, initial_from='control')]
        for i in range(2):
            n = (i + 1) * 2048
            stem = f'scratch-{n:06d}'
            step = dict(start=n-2048, end=n)
            plan['steps'].append(step)
            row, lines = records()
            lines[0]['prior_choices'] += i * 38
            weights = bytes([i])
            row.update(**step, log=stem+'.1234.log', sha256=sha256(weights).hexdigest())
            root.data['run/'+row['log']] = '\n'.join(map(json.dumps, lines)).encode()
            root.data['run/'+stem+'.pt'] = weights
            root.data['run/'+stem+'.json'] = json.dumps(row).encode()
            command = ['python', '-B', '-u', 'train.py', 'ppo', '--output', stem+'.1234.pt',
                       '--games', '1024', '--iterations', '2', '--teacher-free', '--matched',
                       '--deals', 'critic-b', '--seed', '29', '--start', str(n-2048)]
            report.extend([dict(command=command, time=100 + 15*i, log=row['log']), row])
        report.extend([dict(command=['python', '-B', '-u', 'panel.py'], time=131., log='final.log'),
                       dict(report='final', end=4096)])
        root.data['run/scratch-004096-dev.json'] = json.dumps(report[-1]).encode()
        root.data['reports/quarter.log'] = '\n'.join(map(json.dumps, report)).encode()
        blocks, panels = speed._timeline(root, 'quarter', plan, 140., .25)
        self.assertEqual([(b['start'], b['end']) for b in blocks], [(100, 115), (115, 131)])
        self.assertEqual(panels, [(131, 140)])
        key = 'run/scratch-004096.1234.log'
        root.data[key] = root.data[key].replace(b'138', b'119')
        with self.assertRaisesRegex(ValueError, 'optimizer choice'):
            speed._timeline(root, 'quarter', plan, 140., .25)

    def test_panel_overlap_is_separate_and_shared_time_is_counted_once(self):
        def job(slot, name, begin, panel):
            return dict(slot=slot, name=name, blocks=[dict(start=begin, end=begin+10)],
                        panels=[(begin+10, panel)], train_s=10., outside_trainer_s=.5, completed=40)
        a, b = job(0, 'control-b', 2., 17.), job(1, 'control-c', 8., 22.)
        self.assertIsNone(speed.overlap([a]))
        summary = speed.overlap([a, b])
        self.assertEqual(summary['both_train_s'], 4.)
        self.assertEqual(summary['train_panel_s'], 5.)
        self.assertEqual(summary['train_union_s'], 16.)
        self.assertAlmostEqual(summary['both_main_s_lower_bound'], 2.99)
        self.assertEqual(summary['union_games_h'], 18000.)
        self.assertEqual(summary['wall_games_h'], 14400.)
        self.assertFalse(summary['interior'])
        b['blocks'] = [dict(start=8., end=12., completed=12, choices=1800),
                       dict(start=12., end=18., completed=28, choices=2800)]
        inside, = speed.overlap([a, b])['interior']
        self.assertEqual((inside['slot'], inside['blocks'], inside['completed'], inside['choices_s']),
                         (1, 1, 12, 450.))
        with self.assertRaisesRegex(ValueError, 'single GPU'):
            speed.overlap([a, b, job(0, 'quarter-b', 16., 30.)])

    def test_backup_only_or_another_attempt_never_admits_a_job(self):
        root = Path(self.enterContext(TemporaryDirectory()))
        folder = root / 'attempt-test'
        folder.mkdir()
        names = [[f'critic-{s}-scratch-{arm}' for arm in ('control', 'quarter')] for s in ('b', 'c')]
        jobs = [dict(name=n, args=[]) for lane in names for n in lane]
        (root / 'jobs.json').write_text(json.dumps(dict(jobs=jobs)))
        (root / 'lanes.json').write_text(json.dumps(names))
        (root / 'files.json').write_text('{}')
        head = f'attempt {folder}\ndevice 0 critic-b-scratch-control 100\n'
        partial = 'critic-b-scratch-control backed up 2 3 ' + '8'*64 + ' 120\n'
        (root / 'dual4.log').write_text(head + partial)
        (root / 'dual3.log').write_text(partial.replace('backed up 2 3', 'completed 3 4'))
        with patch.object(speed, '_job') as analyze:
            self.assertEqual(len(speed.study(folder)['pending']), 4)
            analyze.assert_not_called()
        (root / 'dual4.log').write_text(head + partial.replace('backed up 2 3', 'completed 3 4').replace('8', 'a'))
        with self.assertRaisesRegex(ValueError, 'receipt'):
            speed.study(folder)


if __name__ == '__main__':
    unittest.main()
