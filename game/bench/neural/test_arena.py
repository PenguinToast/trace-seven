"""Exercise the Python arena on scripted observations with a tiny CPU pilot."""
import io
from collections import Counter as Counts
import json
import sys
import unittest
from contextlib import nullcontext, redirect_stdout
from pathlib import Path
from types import SimpleNamespace

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import _decide, _refine, _resolve, pilot_profiles, play
from test_learning import observation
from model import schema
from ready import ReadySchedule, fingerprint


def scripted(command, config, jobs, pool):
    """Give each seat two decisions, then supply labels only at the end."""
    workers = min(config.get('workers', 1), len(jobs))
    steps = min(config['maxSteps'], 4)
    remaining = [1] * workers
    turns = [0] * workers

    def receive(w):
        indices = range(w, len(jobs), workers)
        turn = turns[w]
        if turn < steps:
            turns[w] += 1
            side = ('corp', 'runner')[turn % 2]
            row = observation(2, side=turn % 2)
            row[-1] = -1
            batch = [dict(i=i, side=side, pilot=jobs[i][side], row=row.tobytes())
                     for i in indices if jobs[i][side] in ('net', 'past')]
            return dict(batch=batch, results=[])
        remaining[w] = 0
        results = [dict(i=i, steps=steps) for i in indices]
        if steps == 4:
            for result in results:
                result['winner'] = ('corp', 'runner')[result['i'] % 2]
                if config['supervise']:
                    result['targets'] = dict(corp=np.array([1, 2], dtype='<i2').tobytes(),
                                             runner=np.array([3, 4], dtype='<i2').tobytes())
        return dict(batch=[], results=results)

    return nullcontext(SimpleNamespace(remaining=remaining, receive=receive, send=lambda w, answers: None))


class Counter(torch.nn.Module):
    """Uniform choices. A seat's hidden state counts every one of its observations."""
    width = 1
    device = torch.device('cpu')

    def __init__(self, spec):
        super().__init__()
        self.spec = spec

    def forward(self, state, board, actions, hidden):
        kind = actions[:, :, 1]
        logits = torch.zeros_like(kind, dtype=torch.float32).masked_fill(kind == 0, -torch.inf)
        return logits, hidden[:, 0], None, hidden + 1


class ArenaTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)
        torch.manual_seed(23)
        spec = schema()
        cls.pilots = dict(net=Counter(spec), past=Counter(spec).eval())
        cls.config = dict(pool='starter', seed='arena-test', parallel=4, maxSteps=1200)

    def test_compact_pilot_only_changes_participating_seats(self):
        profiles = dict(net='manual-compact-3-pass')
        config = dict(manual=True, profiles=profiles)
        loaded = dict(net=Counter(dict(version=2, profile=profiles['net'])), past=Counter(dict(version=2)))
        control = dict(corp='past', runner='hard')
        for job in [dict(corp='net', runner='past'), dict(corp='hard', runner='net')]:
            self.assertEqual(pilot_profiles(config, [job], loaded), profiles)
            self.assertEqual(pilot_profiles(config, [control], loaded), {})
            for overrides in [dict(training=True), dict(manual=False), dict(selective=True), dict(search=1),
                              dict(profiles={'net': 'manual-compact-2'}), dict(profiles={})]:
                with self.assertRaises(ValueError):
                    pilot_profiles(dict(config, **overrides), [job], loaded)
        self.assertEqual(config, dict(manual=True, profiles=profiles))

    def test_deal_streams_memory_and_rewards_survive_worker_changes(self):
        # A repeated deal uses a different opponent. Keep job, seat and deal separate.
        jobs = [dict(index=12, corp='net', runner='net'),
                dict(index=8, corp='net', runner='past'),
                dict(index=44, corp='past', runner='net'),
                dict(index=12, corp='net', runner='medium'),
                dict(index=36, corp='net', runner='net'),
                dict(index=21, corp='medium', runner='medium')]
        single, history = play(self.config, jobs, self.pilots, sample=True, record=True, simulator=scripted)
        output = io.StringIO()
        with redirect_stdout(output):
            multi, traces = play(dict(self.config, workers=2, profile=True), jobs, self.pilots,
                                 sample=True, record=True, simulator=scripted)
        self.assertEqual(single, multi)
        self.assertEqual([game['i'] for game in multi], list(range(len(jobs))))
        self.assertGreater(json.loads(output.getvalue())['arena']['max_batch'], 2)
        pipelined, groups = play(dict(self.config, workers=3, groups=2, binary=True), jobs, self.pilots,
                                 sample=True, record=True, simulator=scripted)
        self.assertEqual(pipelined, single)
        for a, b in zip(history, groups, strict=True):
            for (row, *old), (new, *info) in zip(a, b, strict=True):
                np.testing.assert_array_equal(row, new)
                np.testing.assert_allclose(old[:2], info[:2])
                np.testing.assert_array_equal(old[2], info[2])
        seats = [(side, game['winner']) for job, game in zip(jobs, multi)
                 for side in ('corp', 'runner') if job[side] == 'net']
        self.assertEqual(len(traces), len(seats))
        self.assertEqual(len(history), len(seats))
        for (side, winner), one, many in zip(seats, history, traces):
            self.assertEqual([step[0][2] for step in one], [step[0][2] for step in many])
            for n, (row, logp, value, hidden) in enumerate(many):
                self.assertEqual(row[4], int(side == 'runner'))
                self.assertEqual(hidden[0], n)
                self.assertEqual(value, n)
                self.assertAlmostEqual(logp, -np.log(float(row[1])), places=5)
                reward = (1 if winner == side else -1) if n == len(many)-1 else 0
                self.assertEqual(row[3], reward)
        self.assertTrue(self.pilots['net'].training)
        self.assertFalse(self.pilots['past'].training)

    def test_stalled_games_do_not_supply_training_targets(self):
        jobs = [dict(index=i, corp='net', runner='net') for i in range(3)]
        results, traces = play(dict(self.config, maxSteps=1, workers=2), jobs, self.pilots,
                               sample=False, record=True, simulator=scripted)
        self.assertEqual([game['steps'] for game in results], [1, 1, 1])
        self.assertTrue(all('winner' not in game for game in results))
        self.assertEqual(traces, [])

    def test_replay_private_state_and_sampled_choices(self):
        config = dict(self.config, workers=3)
        jobs = [dict(index=i, corp='net', runner='past' if i % 2 else 'net') for i in range(7)]
        with self.assertRaisesRegex(ValueError, 'training'):
            play(config, jobs, self.pilots, sample=True, schedule=ReadySchedule(3, 0), simulator=scripted)

        def trial(plan):
            results, sequences = play(config, jobs, self.pilots, sample=True, record=True,
                                      schedule=plan, simulator=scripted)
            return fingerprint(results, sequences)

        self.assertEqual(trial(ReadySchedule(3, 0, [[1], [0, 2]] * 5)), trial(None))

    def test_only_finished_trajectories_receive_labels(self):
        jobs = [dict(index=2, corp='net', runner='net')]
        normal, plain = play(self.config, jobs, self.pilots, sample=True, record=True, simulator=scripted)
        labeled, learned = play(dict(self.config, supervise=True), jobs, self.pilots,
                                sample=True, record=True, simulator=scripted)
        self.assertEqual(normal, labeled)
        self.assertNotIn('targets', labeled[0])
        for first, second, expected in zip(plain, learned, ([1, 2], [3, 4]), strict=True):
            self.assertEqual([step[0][-1] for step in second], expected)
            for (row, *_), (truth, *_) in zip(first, second, strict=True):
                np.testing.assert_array_equal(row[:-row[0]], truth[:-row[0]])
                self.assertTrue(np.all(row[-row[0]:] == -1))

    def test_next_seat_leaves_do_not_borrow_or_advance_live_memory(self):
        class Value(Counter):
            def forward(self, state, board, actions, hidden):
                logits, value, _, next_hidden = super().forward(state, board, actions, hidden)
                return logits, value + .25, None, next_hidden

        leaf = dict(row=observation(2), same=True)
        opponent = dict(leaf, same=False)
        batch = [dict(i=9, side='corp'), dict(i=5, side='runner')]
        memory = {(9, 'corp'): torch.tensor([.5]), (9, 'runner'): torch.tensor([.9]),
                  (5, 'runner'): torch.tensor([-.5])}
        before = {key: t.clone() for key, t in memory.items()}
        # The alternative must beat +.25 for Corp (same seat receives
        # +.75). Opponent gets -.25 from a fresh history, beating -.5.
        requests = [(0, dict(pairs=[[.25, leaf], [.25, leaf]], moves=[1, 2])),
                    (1, dict(pairs=[[-.5, opponent], [0., leaf]], moves=[3, 4]))]
        answers = [None, None]
        pilot = Value(self.pilots['net'].spec)
        _refine(batch, requests, pilot, answers, memory)
        self.assertEqual(answers, [2, 3])
        _refine(batch, [(1, dict(pairs=[[-.5, opponent], [0., opponent]], moves=[5, 6]))],
                pilot, answers, memory)
        self.assertEqual(answers, [2, 5])
        _refine(batch, [(0, dict(pairs=[[-.5, opponent]], moves=[7, 8]))],
                pilot, answers, memory)
        self.assertEqual(answers, [8, 5])
        torch.testing.assert_close(memory, before)

    def test_refine_replays_only_the_hypothetical_seats_forced_inputs(self):
        class History(Counter):
            def forward(self, state, board, actions, hidden):
                self.seen.append(hidden[:, 0].tolist())
                return super().forward(state, board, actions, hidden)

        pilot = History(self.pilots['net'].spec)
        pilot.seen = []
        memory = {(1, 'corp'): torch.tensor([.5]), (1, 'runner'): torch.tensor([.9])}
        leaf = dict(row=observation(2), same=True)
        forced = observation(1)
        # Same root and two worlds. Different paths have zero, one or two
        # forced prompts. The simulated Runner must start with fresh memory.
        request = dict(moves=[2, 7], pairs=[
            [leaf, dict(leaf, forced=[forced, forced])],
            [dict(leaf, same=False, forced=[forced]), dict(leaf, same=False)],
        ])
        answers = [None]
        _refine([dict(i=1, side='corp')], [(0, request)], pilot, answers, memory)
        self.assertEqual(pilot.seen, [[.5, 0.], [1.5], [.5, 2.5, 1., 0.]])
        self.assertEqual(answers, [7])
        self.assertEqual(memory[1, 'corp'].item(), .5)
        self.assertAlmostEqual(memory[1, 'runner'].item(), .9)

    def test_search_averages_paired_worlds_before_selecting_one_move(self):
        search = dict(moves=[9, 4], outcomes=[[1, -1], ['a', 'b'], ['c', 'd']])
        self.assertEqual(_resolve(search, iter([0., .7, 0., .9])), 9)
        self.assertEqual(_resolve(search, iter([-.8, .8, -.9, .9])), 4)
        with self.assertRaisesRegex(ValueError, 'off-policy'):
            play(dict(self.config, search=3), [], self.pilots, sample=True, record=True)

    def test_cooler_challenger_does_not_change_the_frozen_opponent(self):
        class Biased(Counter):
            def forward(self, *args, **kwargs):
                logits, *rest = super().forward(*args, **kwargs)
                logits[:, 0] = 1.
                return logits, *rest

        class Fixed:
            def getrandbits(self, bits):
                return int(.8 * (1 << bits))

        raw = observation(2).tobytes()
        rng = {(i, 'corp'): Fixed() for i in range(2)}
        requests = [dict(i=i, side='corp', pilot=p, row=raw) for i, p in enumerate(('net', 'past'))]
        models = {p: Biased(net.spec) for p, net in self.pilots.items()}
        # The same quantile falls below sigmoid(2) and above sigmoid(1).
        self.assertEqual(_decide(requests, models, {}, {}, rng, False, Counts(), False, .5), [0, 1])
        for record, sample in [(True, True), (False, False)]:
            with self.assertRaisesRegex(ValueError, 'temperature'):
                play(dict(self.config, temperature=.5), [], models, sample, record=record)


if __name__ == '__main__':
    unittest.main()
