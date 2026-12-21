"""CPU checks of complementary assignments, recurrent dispatch and TS repair."""
from copy import deepcopy
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import Trajectory
from lagged_credit import identify
import mixed_forward as mix
from model import Policy
from native_audit import replace_games
import native_forward
from native_forward import Forward
from response_plan import canonical, digest
from test_native_forward import SPEC, request


def jobs(*ids):
    return [dict(corp='net', runner='net', index=i) for i in ids]


class MixedSchedule(unittest.TestCase):
    def test_exact_balance_complement_and_restart(self):
        for seed in (1723, 1733):
            masks = [mix.assignment(seed, i, 0) for i in range(40)]
            self.assertEqual(mix.schedule_hash(seed, 0), digest(canonical(masks)))
            self.assertEqual(len(set(masks)), 40)
            self.assertEqual(masks[23:], [mix.assignment(seed, i, 0) for i in range(23, 40)])
            for i, mask in enumerate(masks):
                self.assertEqual((len(mask), sum(mask), sum(mask[:161]), sum(mask[430:])),
                                 (432, 216, 80+i%2, 1))
                self.assertEqual(mix.assignment(seed, i, 1), tuple(1-v for v in mask))
            self.assertEqual(sum(mask[430] for mask in masks), 20)
        self.assertNotEqual(mix.schedule_hash(1723, 0), mix.schedule_hash(1733, 0))
        self.assertEqual(sum(mix.assignment(1723, 0, 0, games=2)), 1)
        with self.assertRaises(ValueError):
            mix.assignment(1723, 0, True)

    def test_mixed_schedule_requires_both_seats_in_the_declared_strata(self):
        pairs = [[dict(format=f), dict(format=f)] for f in mix.FORMATS]
        rounds = [dict(games=432, pairs=pairs)]*40
        mix.validate_rounds(rounds)
        pairs[161][1]['format'] = 'standard'
        with self.assertRaisesRegex(ValueError, 'strata'):
            mix.validate_rounds(rounds)

    def test_retry_keeps_original_runner_and_complete_seat_pairs(self):
        mask = mix.assignment(1723, 0, 0, games=2)
        self.assertNotEqual(mask[0], mask[1])

        def play(batch, results):
            tapes = []
            for r in results:
                if r['winner']:
                    for side in (0, 1):
                        tape = Trajectory(r['i'])
                        tape.append(([0, 0, 0, 0, side],))
                        tapes.append(tape)
            identify(batch, results, tapes, ('runner',)*len(batch))
            mix.tag(batch, tapes, mask)
            return tapes

        results = [dict(i=0, winner='corp'), dict(i=1, winner=None)]
        kept = play(jobs(0, 1), results)
        retry = [dict(i=0, winner='runner')]
        fresh = play(jobs(1), retry)
        self.assertEqual((fresh[1].job, fresh[1].mixed_runner), (0, mask[1]))
        sim = SimpleNamespace(trace=[[1], []], digests=['a', None])
        repaired = SimpleNamespace(retry=[1], trace=[[3]], digests=['b'])
        accepted = replace_games(results, kept, sim, retry, fresh, repaired)
        self.assertEqual(mix.verify(accepted, mask), digest(canonical(mask)))
        accepted[-1].mixed_runner = mask[0]
        with self.assertRaisesRegex(ValueError, 'rival'):
            mix.verify(accepted, mask)
        with self.assertRaises(ValueError):
            mix.local_mask(jobs(0, 0), mask)


class MixedForward(unittest.TestCase):
    def setUp(self):
        torch.set_num_threads(1)
        torch.random.default_generator.manual_seed(1192)
        spec = dict(SPEC, profile='manual-compact-9-pass')
        self.corp = Policy(spec, width=16, depth=1).eval()
        self.runners = tuple(Policy(spec, width=16, depth=1).eval().requires_grad_(False) for _ in range(2))
        self.mask = mix.assignment(1723, 0, 0)
        self.batch = jobs(self.mask.index(0), self.mask.index(1), 430)

    def test_interleaved_frames_match_three_independent_histories_and_menu_widths(self):
        local = tuple(self.mask[j['index']] for j in self.batch)
        refs = [Forward(net, None, 3, optimized=True) for net in (self.corp, *self.runners)]
        frames = [
            [(0, 'runner', 4, 1), (2, 'corp', 7, 3), (1, 'runner', 2, 8)],
            [(1, 'corp', 5, 2), (2, 'runner', 4, 12), (0, 'corp', 2, 1)],
            [(1, 'runner', 6, 4), (0, 'runner', 2, 2), (2, 'runner', 3, 1)],
            [(0, 'corp', 2, 3), (2, 'corp', 3, 65), (1, 'corp', 5, 7)],
            [(1, 'runner', 3, 1)],
        ]
        with mix.use_mixed(self.runners, (None, None), self.batch, self.mask) as routed:
            self.assertEqual(routed, local)
            actor = native_forward.Forward(self.corp, None, 3, optimized=True)
            for frame in frames:
                rows = [request(*x) for x in frame]
                policy = [0 if seat == 'corp' else 1+local[i] for i, seat, *_ in frame]
                actual = actor.step(rows, bf16=False)
                for p, ref in enumerate(refs):
                    slots = [i for i, k in enumerate(policy) if k == p]
                    if not slots:
                        continue
                    scores, values, memory, _ = ref.step([rows[i] for i in slots], bf16=False)
                    width = scores.size(1)
                    self.assertTrue(torch.equal(actual[0][slots, :width], scores))
                    self.assertTrue(torch.isneginf(actual[0][slots, width:]).all())
                    self.assertTrue(torch.equal(actual[1][slots], values))
                    self.assertTrue(torch.equal(actual[2][slots], memory))
        self.assertIs(native_forward.Forward, Forward)

    def test_reject_aliases_trainable_peers_and_changed_game_count(self):
        first, second = self.runners
        alias = deepcopy(second)
        alias.queries = torch.nn.Parameter(self.corp.queries.detach(), requires_grad=False)
        for rival, count in ((alias, 3), (deepcopy(second).train(), 3), (first, 3), (second, 4)):
            with self.assertRaises(ValueError), mix.use_mixed((first, rival), (None, None), self.batch, self.mask):
                native_forward.Forward(self.corp, None, count, optimized=True)
            self.assertIs(native_forward.Forward, Forward)
