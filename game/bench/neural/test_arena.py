"""Exercise the headless arena against the actual simulator with a tiny CPU pilot."""
import io
from collections import Counter as Counts
import json
import sys
import unittest
from contextlib import redirect_stdout
from pathlib import Path

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import _decide, _refine, _resolve, pilot_profiles, play
from test_learning import observation
from model import schema
from workers import WorkerPool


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

    def test_compact_search_only_uses_one_frozen_development_seat(self):
        config = dict(manual=True, pool='dev', refinement=dict(count=2, proposals=8, limit=6))
        profile = 'manual-compact-9-pass'
        loaded = dict(net=Counter(dict(version=2, profile=profile)), past=Counter(dict(version=2)))
        job = dict(corp='past', runner='net')
        self.assertEqual(pilot_profiles(config, [job], loaded), dict(net=profile))
        for flags in (dict(pool='confirm'), dict(manual=False), dict(selective=True),
                      dict(training=True), dict(supervise=True), dict(search=1)):
            with self.subTest(flags=flags), self.assertRaises(ValueError):
                pilot_profiles(dict(config, **flags), [job], loaded)
        for other in (dict(corp='net', runner='net'), dict(corp='hard', runner='past')):
            with self.assertRaises(ValueError):
                pilot_profiles(config, [job, other], loaded)
        for name in ('manual-compact-9', 'manual-compact-10-pass', 'manual-compact-8-pass'):
            with self.subTest(profile=name), self.assertRaises(ValueError):
                pilot_profiles(config, [job], dict(net=Counter(dict(version=2, profile=name))))

    def test_deal_streams_memory_and_rewards_survive_worker_changes(self):
        # Each worker starts at local index zero. A repeated deal uses a
        # different opponent. Separate the job, seat and deal identifiers.
        jobs = [dict(index=12, corp='net', runner='net'),
                dict(index=8, corp='net', runner='past'),
                dict(index=44, corp='past', runner='net'),
                dict(index=12, corp='net', runner='medium'),
                dict(index=36, corp='net', runner='net'),
                dict(index=21, corp='medium', runner='medium')]
        single, history = play(self.config, jobs, self.pilots, sample=True, record=True)
        output = io.StringIO()
        with redirect_stdout(output):
            multi, traces = play(dict(self.config, workers=2, profile=True), jobs, self.pilots,
                                 sample=True, record=True)
        self.assertEqual(single, multi)
        self.assertEqual([game['i'] for game in multi], list(range(len(jobs))))
        self.assertGreater(json.loads(output.getvalue())['arena']['max_batch'], 2)
        pipelined, groups = play(dict(self.config, workers=3, groups=2, binary=True), jobs, self.pilots,
                                 sample=True, record=True)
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
                               sample=False, record=True)
        self.assertEqual([game['steps'] for game in results], [1, 1, 1])
        self.assertTrue(all('winner' not in game for game in results))
        self.assertEqual(traces, [])

    def test_persistent_pool_resets_ids_memory_and_eof_between_rollouts(self):
        jobs = [dict(index=i, corp='net', runner='net') for i in (44, 12, 36)]
        single, history = play(self.config, jobs, self.pilots, sample=True, record=True)
        with WorkerPool() as pool:
            config = dict(self.config, binary=True, workers=2, groups=2, headless=True)
            first, _ = play(dict(config, maxSteps=3), jobs, self.pilots, sample=True, record=True, pool=pool)
            self.assertTrue(all(game['steps'] == 3 for game in first))
            # Drain all-scripted batches without sending spurious answers.
            script = [dict(j, corp='medium', runner='medium') for j in jobs]
            results, _ = play(dict(config, parallel=1, binary=False), script, {}, False, pool=pool)
            self.assertEqual(len(results), len(jobs))
            again, traces = play(config, jobs, self.pilots, True, record=True, pool=pool)
            self.assertEqual(single, again)
            for expected, actual in zip(history, traces, strict=True):
                self.assertEqual(expected.job, actual.job)
                for a, b in zip(expected, actual, strict=True):
                    np.testing.assert_array_equal(a[0], b[0])
                    np.testing.assert_array_equal(a[-1], b[-1])

    def test_targets_are_withheld_until_the_result(self):
        jobs = [dict(index=2, corp='net', runner='net')]
        normal, plain = play(self.config, jobs, self.pilots, sample=True, record=True)
        labeled, learned = play(dict(self.config, supervise=True), jobs, self.pilots, sample=True, record=True)
        self.assertEqual(normal, labeled)
        self.assertNotIn('targets', labeled[0])
        for first, second in zip(plain, learned, strict=True):
            for (row, *_), (truth, *_) in zip(first, second, strict=True):
                np.testing.assert_array_equal(row[:-row[0]], truth[:-row[0]])
                self.assertTrue(np.all(row[-row[0]:] == -1))
                self.assertTrue(np.any(truth[-row[0]:] >= 0))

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
