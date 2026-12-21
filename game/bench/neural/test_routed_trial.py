"""CPU qualification of E1158 identity, sampler reset and paired timing."""
from copy import deepcopy
import json
from pathlib import Path
import random
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arena
import routed_trial as trial


def evidence(job):
    identity = dict(rows=864, decisions=432, **{name: trial.digest(name) for name in
                                               ('choices', 'observations', 'outcomes', 'rollout', 'behavior')})
    rows = []
    for i, arm in enumerate(trial.schedule(job)):
        data = dict(arm=arm, identity=identity.copy(), new_graphs=int(i < 2),
                    seconds=99 if i < 2 else (1. if arm == 'routed' else 2.),
                    arena=dict(games=432, batches=3, neural_steps=864, upload_bytes=900),
                    upload=dict(indexed=864, frames=3, rows=864, upload_bytes=900, indexed_bytes=800),
                    route=None)
        if arm != 'dense':
            data['route'] = dict(calls=2, dense_calls=1, rows=640, dense_rows=224, bytes=100,
                                 checked=2 if arm == 'checked' else 0)
        rows.append(data)
    return rows


class Qualification(unittest.TestCase):
    def test_count_only_balanced_repeats_and_flag_new_graphs(self):
        for job, order in [('sustain-a', 'drrd'), ('sustain-b', 'rddr')]:
            rows = evidence(job)
            self.assertEqual(''.join(r['arm'][0] for r in rows), 'dc'+order)
            result = trial.qualify(job, rows)
            self.assertEqual(result['times'], dict(dense=4., routed=2.))
            self.assertEqual(result['saved_fraction'], .5)
            self.assertTrue(result['fully_warm'])
            rows[3]['new_graphs'] = 1
            self.assertFalse(trial.qualify(job, rows)['fully_warm'])

    def test_reject_warmup_drift_and_partial_route_checks(self):
        original = evidence('sustain-a')
        for key in original[0]['identity']:
            changed = deepcopy(original)
            changed[-1]['identity'][key] = '0'*64
            with self.assertRaisesRegex(ValueError, 'changed'):
                trial.qualify('sustain-a', changed)
        for i, field in ((1, 'checked'), (3, 'calls'), (4, 'rows')):
            changed = deepcopy(original)
            changed[i]['route'][field] -= 1
            with self.assertRaisesRegex(ValueError, 'coverage'):
                trial.qualify('sustain-a', changed)
        with self.assertRaisesRegex(ValueError, 'Missing'):
            trial.qualify('sustain-a', original[:-1])

    def test_visible_and_behavior_digests_are_independent(self):
        results = [dict(i=i, winner='corp', steps=2) for i in range(432)]
        sim = SimpleNamespace(trace=[[0, 0] for _ in results], digests=[trial.digest(i) for i in range(432)])
        histories = [[(np.array([1, 2, 0, 1-2*seat, seat], dtype='<i2'), -.5, .25, np.zeros(192, '<f4'))]
                     for _ in results for seat in (0, 1)]
        first = trial.identity(results, histories, sim, 864)
        self.assertEqual(first['decisions'], 864)
        histories[5][0][-1][123] = 1.
        changed = trial.identity(results, histories, sim, 864)
        self.assertEqual({k for k in first if first[k] != changed[k]}, {'behavior'})
        sim.digests[2] = trial.digest('visibility')
        again = trial.identity(results, histories, sim, 864)
        self.assertEqual({k for k in first if changed[k] != again[k]}, {'observations'})
        results[2]['winner'] = None
        with self.assertRaisesRegex(ValueError, 'Incomplete'):
            trial.identity(results, histories, sim, 864)

    def test_original_seat_draws_survive_unrelated_warmups(self):
        def play(seed, reverse=False):
            trial.reset(seed)
            seats = [(5, 'corp'), (5, 'runner'), (2, 'runner')]
            streams = {s: random.Random(json.dumps([torch.initial_seed(), 'example', *s])) for s in seats}
            seats = seats[::-1] if reverse else seats
            logp = np.full((3, 4), -np.log(4.), dtype=np.float32)
            trace = {s: [] for s in seats}
            for _ in range(12):
                for seat, move in zip(seats, arena._sample(logp, seats, streams), strict=True):
                    trace[seat].append(int(move))
            return trace

        self.addCleanup(random.setstate, random.getstate())
        self.addCleanup(np.random.set_state, np.random.get_state())
        with torch.random.fork_rng(devices=[]), patch.object(
                torch, 'manual_seed', torch.random.default_generator.manual_seed):
            original = play(1601)
            self.assertNotEqual(original, play(1609))
            self.assertNotEqual(original[5, 'corp'], original[5, 'runner'])
            self.assertEqual(original, play(1601, reverse=True))


if __name__ == '__main__':
    unittest.main()
