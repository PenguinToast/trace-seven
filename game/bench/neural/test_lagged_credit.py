"""Test both-seat verification and on-policy selection including TS repairs."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest

from arena import Trajectory
import lagged_credit as lag
from lagged_trial import source
from native import _prepare_credit
from native_audit import replace_games
from test_paired_actor import sample


def fixture():
    jobs = [dict(index=i, corp='net', runner='net') for i in range(8)]
    # Local recovery 0 is a different global job and has a different role.
    roles = (None, None, None, 'runner', None, None, 'corp', None)

    def play(batch, retire=False):
        outputs, tapes, trace, digests = [], [], [], []
        for i, job in enumerate(batch):
            pair, info, moves, hashes = sample()
            retired = retire and job['index'] in (3, 6)
            outputs.append(dict(i=i, winner=None if retired else 'corp', steps=len(moves[0])))
            trace.append([] if retired else moves[0])
            digests.append(None if retired else hashes[0])
            if not retired:
                for seq, meta in zip(pair, info, strict=True):
                    t = Trajectory(i)
                    t.extend((row, *b) for row, b in zip(seq.rows, seq.behavior, strict=True))
                    t.prior_counts = meta.prior_counts
                    tapes.append(t)
        lag.identify(batch, outputs, tapes, lag.local_roles(batch, roles))
        return outputs, tapes, SimpleNamespace(trace=trace, digests=digests)

    results, tapes, sim = play(jobs, True)
    recovered, fresh, replay = play([jobs[3], jobs[6]])
    replay.retry = [3, 6]
    merged = replace_games(results, tapes, sim, recovered, fresh, replay)
    return results, merged, sim.trace, sim.digests, roles


def select(case):
    results, tapes, *_ = case
    full = _prepare_credit(results, tapes, len(results), False, None)
    return lag.learner_credit(full, *case)


class LaggedCredit(unittest.TestCase):
    def test_schedule_balanced_and_independent_of_outcomes(self):
        roles = lag.rotation(432, 103, 7)
        self.assertEqual(roles, lag.rotation(432, 103, 7))
        self.assertNotEqual(roles, lag.rotation(432, 103, 8))
        self.assertNotEqual(roles, lag.rotation(432, 107, 7))
        self.assertEqual([roles.count(x) for x in (None, 'corp', 'runner')], [324, 54, 54])
        with self.assertRaises(ValueError):
            lag.rotation(431, 103, 7)
        with self.assertRaises(ValueError):
            lag.local_roles([dict(index=3, corp='net', runner='net')] * 2, roles)

    def test_rival_follows_its_own_committed_updates_after_warmup(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            args = SimpleNamespace(output=root, rival_lag=8, checkpoint=root.parent / 'scratch.pt')
            for i in (0, 1, 8):
                self.assertEqual(source(args, i, 'parent'), (0, args.checkpoint, 'parent'))
            receipt = root / '0000.ready.json'
            marker = dict(identity=dict(initial='parent', args=['deals', str(root), '--rival-lag', '8']),
                          log=[dict(iteration=0)], files={'.pt': 'first'})
            receipt.write_text(json.dumps(marker))
            self.assertEqual(source(args, 9, 'parent'), (1, root/'0000.pt', 'first'))
            with self.assertRaises(ValueError):
                source(args, 9, 'another-parent')
            args.rival_lag = 0
            with self.assertRaises(ValueError):
                source(args, 1, 'parent')
            marker['identity']['args'][-1] = '0'
            receipt.write_text(json.dumps(marker))
            self.assertEqual(source(args, 1, 'parent'), (1, root/'0000.pt', 'first'))

    def test_retry_subset_does_not_leak_old_policy_into_ppo(self):
        case = fixture()
        results, tapes, *_ = case
        self.assertEqual(tapes[7].job, 0)
        self.assertEqual(tapes[12].job, 1)
        learner, _, audit, digest, decisions, info = select(case)
        self.assertEqual(len(learner), 14)
        self.assertEqual([id(s.rows[0]) for s in learner],
                         [id(t[0][0]) for i, t in enumerate(tapes) if i not in (7, 12)])
        self.assertEqual(decisions, 35)
        self.assertEqual(info['rotation']['all_decisions'], 40)
        self.assertEqual(info['rotation']['seats']['corp']['excluded'], 4)
        self.assertEqual(info['rotation']['seats']['runner']['excluded'], 1)
        limited = [t for i, t in enumerate(tapes) if i not in (7, 12)]
        direct = _prepare_credit(results, limited, 7, False, None)
        self.assertEqual(digest.hexdigest(), direct[3].hexdigest())
        # Frozen-side values and history must affect only the all-seat evidence.
        row, *_ = tapes[7][0]
        tapes[7][0] = (row, -.1, .9, [77])
        _, _, replay, same, _, changed = select(case)
        self.assertEqual(replay.hexdigest(), audit.hexdigest())
        self.assertEqual(digest.hexdigest(), same.hexdigest())
        self.assertNotEqual(info['rotation']['all_behavior_sha256'], changed['rotation']['all_behavior_sha256'])

    def test_excluded_rows_are_still_bound_to_verified_rollout(self):
        for corrupt in ('body', 'winner', 'earlier', 'wrong_game', 'wrong_dispatch', 'digest', 'chronology'):
            case = fixture()
            results, tapes, _, digests, _ = case
            if corrupt == 'body':
                tapes[7][0][0][-1] += 1
            if corrupt == 'winner':
                results[3]['winner'] = 'runner'
            if corrupt == 'earlier':
                tapes[7][0][0][3] = 1
            if corrupt == 'wrong_game':
                tapes[7].rotation = (0, 'runner', True)
            if corrupt == 'wrong_dispatch':
                tapes[7].rotation = (3, 'runner', False)
            if corrupt == 'digest':
                digests[6] = 'a' * 64
            if corrupt == 'chronology':
                tapes[12].prior_counts[1] = 1
            with self.subTest(corrupt=corrupt), self.assertRaises(ValueError):
                select(case)


if __name__ == '__main__':
    unittest.main()
