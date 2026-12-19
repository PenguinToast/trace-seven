"""E494 evidence checks with synthetic windows and no checkpoint loads."""
import json
from pathlib import Path, PurePosixPath
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates
import pairing_probe as probe
import pairing_results as results
import queue_pairing
from test_ordered_submit import marker
from test_pairing_probe import fixture
from test_tail_results import pair


def receipts():
    files = {}
    for slot, lane in enumerate(results.base.LANES):
        for i in range(4):
            key = f'{lane}/{i:04d}'
            log = marker(2, [2])
            log[0].update(streamed=True, replayed=[])
            log[1].update(games=432, teacher_free=True, iteration=i)
            log.insert(1, dict(oom=0, replays=1+i%2, dynamic=0))
            log[-1]['ordered_actor'] = dict(ordered=[log[-1]['ordered_ppo']['observations'], log[2]['decisions']],
                                            wide=[0, 0], dynamic=[0, 0], frames=[1, 0, 0], before=[i%2, 0, 0],
                                            discarded=[0, 0], guard_s=.01)
            row = dict(segment=500.5 if i < 2 else 20.1, log=log, shuffle={}, cpu=[1], cuda=[2])
            if i == 0:
                row['opening_tensors'] = 'a'*64
            files[key+'.ready.json'] = json.dumps(row)
            pairs = [['c', 'r']]*432
            if i and slot:
                pairs[0] = ['c', 'other']
            files[key+'.json'] = json.dumps(dict(pairs=pairs))
            winner = 'runner' if i and slot else 'corp'
            files[key+'.audit.json'] = json.dumps(dict(checked=[dict(winner=winner)]*432))
    return files


class PairingResults(unittest.TestCase):
    def test_both_production_learners_use_the_ordered_actor_and_queued_ppo(self):
        spec = results.base.study_for(results.plan.TARGET)
        for job, seeds in spec.seeds.items():
            queue = dict(args=['.neural/'+job], worker='worker', torch='version')
            for slot, seed in enumerate(seeds):
                lane = f'lane{slot}'
                workload = lane+'-workload.json'
                hashes = {k: k for k in ('experiment.json', 'scratch.pt', workload)}
                row, settings = bounded_replicates.worker(queue, hashes, lane, seed,
                                                          protocol=spec, workload=workload)
                with patch.object(queue_pairing.curve.driver, 'ROUNDS', 40):
                    command = queue_pairing.command(PurePosixPath(queue['args'][0]), slot, seed, spec.exe, False)
                self.assertEqual(row['args'], command)
                self.assertEqual(command[-3:], ['--ppo-no-prefill', '--ordered-actor', '--queued-ppo'])
                self.assertEqual((settings['device'], settings['iterations'], settings['epochs']), ('cuda', 40, 2))

    def test_reversed_pairing_requires_the_exact_transform_and_common_chance_stream(self):
        ratings = dict(c0=300000, c1=700000, r0=300000, r1=700000)
        with patch.object(probe, 'RATINGS_SHA', results.digest(probe.encode(ratings, sort=True))):
            stock = probe.encode(fixture()).replace(b'test/', b'pairing-b-0/') + b'\n'
            paired = probe.transform(stock, ratings)
            spec = SimpleNamespace(rounds=4, key='sample')
            plan = SimpleNamespace(TREATMENT=results.plan.TREATMENT, RATINGS=ratings,
                                   REGISTRATIONS=results.digest(probe.encode([r['pairs'] for r in fixture()['rounds']])))

            def read(candidate):
                files = {'lane0-workload.json': candidate, 'lane1-workload.json': stock}
                plan.WORKLOADS = {'pairing-b-0': results.digest(candidate), 'pairing-b-1': results.digest(stock)}
                return results.schedules(files, 'pairing-b', plan, spec)

            moved, original = read(paired)
            self.assertEqual(moved[0], original[0])
            self.assertNotEqual(moved[1], original[1])
            for changed in (stock, paired.replace(b'pairing-b-0', b'pairing-b-1'),
                            paired.replace(b'"c0"', b'"c1"', 1)):
                with self.assertRaises(ValueError):
                    read(changed)
            plan.REGISTRATIONS = '0'*64
            with self.assertRaisesRegex(ValueError, 'stock'):
                read(paired)

    def test_same_or_different_serialized_opening_requires_matching_tensors_rng_and_passes(self):
        files = receipts()
        pins = {lane+'/0000.pt': 'b'*64 for lane in results.base.LANES}
        self.assertTrue(results.shared_opening(files, pins))
        self.assertFalse(results.shared_opening(files, pins | {'lane0/0000.pt': 'c'*64}))
        key = 'lane1/0000.ready.json'
        row = json.loads(files[key])
        for change in (dict(opening_tensors=None), dict(opening_tensors='c'*64), dict(cpu=[2]),
                       dict(cuda=[1]), dict(shuffle={'state': 2}), dict(log=row['log'][:-2]+[{}, {}])):
            with self.assertRaisesRegex(ValueError, 'opening'):
                results.shared_opening(files | {key: json.dumps(row | change)}, pins)

    def test_seat_outcomes_and_direction_survive_lane_reversal_and_graph_restart(self):
        files = receipts()
        with patch.object(results.plan, 'ROUNDS', 4):
            a, b = [results.detail(files, pair(1-slot)[1], paired=slot) for slot in (0, 1)]
        self.assertEqual(a['rows'], b['rows'])
        row, = (r for r in a['rows'] if (r['update'], r['opponent'], r['seat']) == (40, 'medium', 'runner'))
        self.assertEqual((row['control_caps'], row['paired_caps']), (0, 1))
        self.assertAlmostEqual(row['pp'], 700/12)
        for x in (a['training']['control'], b['training']['paired']):
            self.assertEqual(x['lane'], 'lane1')
            self.assertEqual(x['minibatches'], 16)
            self.assertEqual(x['wins']['moved'], dict(runner=3, corp=0))
            self.assertEqual(x['wins']['lessons'], dict(runner=6, corp=2))

    def test_discontinuous_actor_counts_missing_submission_and_repeated_opening_fail(self):
        files = receipts()
        key = 'lane1/0003.ready.json'
        for change in ('actor', 'submit', 'opening'):
            row = json.loads(files[key])
            if change == 'actor':
                row['log'][1]['replays'] = 1
                row['log'][-1]['ordered_actor']['before'] = [0, 0, 0]
            elif change == 'submit':
                row['log'][-1]['ordered_submit']['passes'].pop()
            else:
                row['opening_tensors'] = 'a'*64
            with self.assertRaises(ValueError):
                results.training(files | {key: json.dumps(row)}, 0, 4)


if __name__ == '__main__':
    unittest.main()
