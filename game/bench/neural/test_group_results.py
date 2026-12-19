"""E549. The higher coefficient changes lanes on the second development grid."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates
import cloud_queue
import group_plan as plan
import group_results as results
import peer_follow
import retire_rounds
from test_span_results import panels


def sample(slot):
    files = {}
    for lane in results.base.LANES:
        raw = files[lane+'-workload.json'] = b'shared'
        record = results.entropy.assignment((827, 829)[slot], lane, results.digest(raw))
        timer = dict(warm_rate=record, effective_lr=3e-6, effective_entropy=record['entropy'],
                     ppo_no_prefill=True, ordered_ppo=dict(passes=[dict(backward=3), dict(backward=4)]))
        for i in range(40):
            stats = dict(ppo=dict(choices=i+1, entropy=.1 if i<16 else .2, behavior_kl=.01, clip_fraction=.05))
            log = [dict(decisions=i+1), stats, stats, timer]
            files[f'{lane}/{i:04d}.ready.json'] = json.dumps(dict(log=log))
    return files


class GroupResults(unittest.TestCase):
    def test_orientation_and_complete_windows(self):
        study = results.protocol()
        self.assertEqual(results.base.study_for(plan.TARGET), study)
        self.assertIs(retire_rounds.window_reader(study.root), results)
        scores, _ = panels()
        grid = {k.replace('120', '16').replace('240', '40'): v for k, v in scores.items()}
        outcomes = []
        for i, job in enumerate(plan.jobs()):
            self.assertEqual(cloud_queue.harness_for(job), 'queue_group.py')
            with self.assertRaises(ValueError):
                cloud_queue.harness_for(dict(job, name='switch-a'))
            files = sample(i)
            outcome = results.detail(files, grid, slot=i)
            outcomes.append(outcome['rows'])
            trained = outcome['training']['high']
            self.assertEqual(trained['lane'], f'lane{1-i}')
            self.assertEqual(trained['adam_steps']['40'], (30624, 31504)[i]+280)
            self.assertAlmostEqual(trained['epoch2']['40']['entropy'], .2)
            self.assertEqual(trained['epoch2']['16']['choices'], 136)
            self.assertEqual(trained['epoch2']['40']['choices'], 684)
            self.assertEqual(trained['coefficient'], .009)
            # A correct coefficient in the checkpoint cannot excuse a stale update.
            key = trained['lane']+'/0019.ready.json'
            marker = json.loads(files[key])
            row = marker['log'][-1]
            row['effective_entropy'] = .003
            files[key] = json.dumps(marker)
            with self.assertRaises(ValueError):
                results.detail(files, grid, slot=i)
            with self.assertRaises(ValueError):
                bounded_replicates.check_boost_timer(row, trained['lane'], 19, study,
                    seed=trained['seed'], workload=results.digest(b'shared'))
        for x, y in zip(*outcomes, strict=True):
            self.assertEqual((x['control'], x['high'], x['gains']), (y['high'], y['control'], y['losses']))
        self.assertTrue(any(x['pp'] != 0 for x in outcomes[0]))

    def test_only_after_both_switch_devices(self):
        root, launch, file = peer_follow.predecessor('group')
        self.assertEqual(retire_rounds.window_reader(root.name).protocol().launch, launch)
        with TemporaryDirectory() as tmp:
            folder = Path(tmp).resolve()
            proof = dict(games_per_seed={'16': 6912, '40': 17280}, devices=[])
            for name in ('switch-a', 'switch-b'):
                path = folder/(name+'.tar.gz')
                path.write_bytes(name.encode())
                proof['devices'].append(dict(job=name, archive=peer_follow.follow.d.digest(path),
                    training={lane: dict(updates=40, games=17280) for lane in results.base.LANES}))
            with patch('heads_replicates.receipts', return_value={d['job']: d['archive'] for d in proof['devices']}):
                (folder/file).write_text(json.dumps(proof))
                self.assertTrue(peer_follow.signed_off('group', folder, file))
                path.write_bytes(b'changed')
                with self.assertRaises(RuntimeError):
                    peer_follow.signed_off('group', folder, file)


if __name__ == '__main__':
    unittest.main()
