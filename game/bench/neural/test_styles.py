"""Isolation of the optional training-only frozen Corp styles."""
from contextlib import nullcontext, redirect_stderr
import io
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import _decide, play
from styles import CorpStyles, assignment, prevalence
from test_arena import Counter
from test_learning import observation
from train import arena_config, arguments


class StyleTest(unittest.TestCase):
    def setUp(self):
        self.spec = dict(version=1, dimensions=dict(state=48, board=20, actions=24),
                         cardIds=['offworld_office', 'regolith_mining_license', 'amaze_amusements', 'tithe'])
        self.net = Counter(self.spec)
        self.job = dict(index=next(i for i in range(256) if assignment('a', i) == 1), corp='past', runner='net')

    def test_scope_and_order(self):
        jobs = [self.job, dict(self.job, practice=True), dict(self.job, corp='net')]
        styles = CorpStyles(self.net, jobs, 'a', 1.)
        actions = torch.tensor([[[1, 4], [2, 4], [3, 4], [4, 4], [1, 5], [0, 0]]]*4)
        scores = torch.zeros((4, 6))
        scores[:, -1] = -torch.inf
        changed = styles.adjust(scores, [(0, 'corp'), (0, 'runner'), (1, 'corp'), (2, 'corp')], actions)
        self.assertEqual(changed[0].tolist(), [1., -1., -1., 0., 0., -torch.inf])
        self.assertTrue(torch.equal(scores[1:], changed[1:]))
        self.assertEqual(scores[0, 0], 0)
        self.assertEqual(CorpStyles(self.net, jobs[::-1], 'a', 1.).offsets[::-1], styles.offsets)
        with self.assertRaisesRegex(ValueError, 'training'):
            play(dict(pastStyle=1), jobs, dict(net=self.net, past=self.net), True)

    def test_behavior_likelihood_unchanged_for_learner(self):
        # Force a nonzero style on the very same seat in a mixed pilot batch.
        styles = CorpStyles(self.net, [self.job, self.job], 'a', 2.)
        row = observation(3)
        row[72] = 2
        row[96] = 1
        batch = [dict(i=i, side='corp', pilot=p, row=row.tobytes()) for i,p in enumerate(('past','net'))]
        stats = dict(batches=0, neural_steps=0, max_batch=0, pack_s=0., inference_s=0., sample_record_s=0.)
        pending = {}
        moves = _decide(batch, dict(net=self.net, past=self.net), {}, pending, None, True, stats, False, 1.,
                        styles=styles)
        self.assertEqual(moves, [1, 0])
        self.assertEqual(list(pending), [(1, 'corp')])
        self.assertAlmostEqual(pending[1, 'corp'][0][1], -np.log(3), places=6)

    def test_frozen_corp_temperature_only_changes_one_pilot_and_seat(self):
        class Biased(Counter):
            def forward(self, *args, **kwargs):
                logits, *rest = super().forward(*args, **kwargs)
                logits[:, 0] = 1.
                return logits, *rest

        models = dict(net=Biased(self.spec), past=Biased(self.spec))
        jobs = [dict(index=i, corp=c, runner=r) for i, (c, r) in enumerate([
            ('past', 'net'), ('net', 'past'), ('net', 'net'), ('net', 'net'), ('past', 'net')])]

        def rollout(*options):
            args = arguments(['ppo', '--output', 'out.pt', '--opponent', 'league', '--past', 'lag.pt', *options])
            batch = [dict(i=i, side=side, pilot=jobs[i][side], row=observation(1 if i == 4 else 2,
                          side=int(side == 'runner')).tobytes())
                     for i, side in enumerate(['corp', 'runner', 'corp', 'runner', 'corp'])]
            replies = iter([dict(batch=batch, results=[]),
                            dict(batch=[], results=[dict(i=i, winner='runner') for i in range(len(jobs))])])
            moves = []

            def simulator(command, config, jobs, pool):
                self.assertNotIn('pastCorpTemperature', config)
                return nullcontext(SimpleNamespace(remaining=[1], receive=lambda w: next(replies),
                                                   send=lambda w, answers: moves.extend(answers)))

            # The same quantile lies between sigmoid(1) and sigmoid(2).
            with patch('arena._draws', lambda seats, _: np.full(len(seats), .8, dtype=np.float32)):
                _, traces = play(arena_config(args), jobs, models, True, record=True,
                                 simulator=simulator, record_menu=True)
            return moves, traces

        normal, reference = rollout()
        cooled, traces = rollout('--past-corp-temperature', '.5')
        self.assertEqual(normal, [1, 1, 1, 1, 0])
        self.assertEqual(cooled, [0, 1, 1, 1, 0])
        self.assertEqual([t.job for t in traces], [2, 3])
        for baseline, actual in zip(reference, traces, strict=True):
            for expected, item in zip(baseline[0], actual[0], strict=True):
                np.testing.assert_array_equal(expected, item)
            self.assertAlmostEqual(actual[0][1], -np.log1p(np.exp(1)), places=6)

    def test_temperature_requires_separate_sampled_training_opponent(self):
        models = dict(net=self.net, past=Counter(self.spec))
        for sample, record, pilots in [(False, True, models), (True, False, models),
                                       (True, True, dict(net=self.net)),
                                       (True, True, dict(net=self.net, past=self.net))]:
            with self.assertRaisesRegex(ValueError, 'temperature'):
                play(dict(pastCorpTemperature=.5), [self.job], pilots, sample, record=record)
        base = ['ppo', '--output', 'out.pt', '--past', 'lag.pt', '--opponent', 'past']
        flag = '--past-corp-temperature'
        self.assertEqual(vars(arguments(base)), vars(arguments(base + [flag, '1'])))
        for extra in ([flag, '0'], [flag, '-1'], [flag, 'nan'], [flag, 'inf'],
                      [flag, '.5', '--past-style', '1'], [flag, '.5', '--past-ice-style', '1']):
            with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                arguments(base + extra)
        for mode in (['ppo', '--output', 'out.pt'], ['eval', '--checkpoint', 'net.pt']):
            with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                arguments(mode + [flag, '.5'])

    def test_postgame_prevalence_uses_one_menu_per_turn(self):
        row = np.zeros(52 + 4*21 + 24, dtype=np.int16)
        row[:8] = [4, 1, 0, 1, 1, 1, 2, 2]
        b = row[52:52+80].reshape(4, 20)
        b[:, 1] = [15, 16, 16, 16]
        b[:, 2] = [4, 4, 5, 3]
        b[1, 17] = 1
        row[-4:] = [1, 1, 0, 1]
        seq = SimpleNamespace(rows=[row, row.copy()])
        cell = prevalence([(0, seq)], [self.job], 'a', self.spec)[1]
        self.assertEqual(cell, dict(games=1, runner_wins=1, roots={
            'older_protected': dict(agendas=1, total=1), 'new_open': dict(agendas=0, total=1)}))
