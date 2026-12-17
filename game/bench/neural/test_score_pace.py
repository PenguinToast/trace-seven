"""Seat-private recurrence, matched streams and unconditional timing endpoints."""
import hashlib
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from score_pace import Branches, checkpoints, measures, summary, validate


class Pilot:
    width = 1
    spec = dict(dimensions=dict(board=32, actions=36))

    def __init__(self):
        self.calls = []

    def __call__(self, state, board, actions, hidden):
        self.calls.append(hidden.flatten().tolist())
        logits = torch.tensor([.6, .4]).log().repeat(len(state), 1)
        return logits, None, None, hidden + state[:, 2:3]


def request(i, side='runner', turn=1, frozen='corp'):
    row = np.zeros(52 + 33 + 2*36, dtype='<i2')
    row[:8] = [1, 2, -1, 0, int(side == 'runner'), 0, turn, 2]
    row[-1] = -1
    return dict(i=i, side=side, pilot='past' if side == frozen else 'net', row=row.tobytes())


class ScorePaceTest(unittest.TestCase):
    def setUp(self):
        self.pair = Branches([0], 17, 'pace-test', .6)
        self.nets = dict(runner=Pilot(), corp=Pilot())

    def test_only_corp_forks_and_runner_memory_is_private_and_carried_across_fork(self):
        pair, nets = self.pair, self.nets
        pair.choose([request(0), request(1)], nets)
        self.assertFalse(pair.split)
        # First Corp draw .641195 lies between P(0) = .6 and its tempered value.
        self.assertEqual(pair.choose([request(1, 'corp'), request(0, 'corp')], nets), [0, 1])
        self.assertEqual(pair.split[0]['step'], 1)
        self.assertEqual(nets['corp'].calls, [[0.]])
        self.assertEqual(pair.choose([request(0, turn=2)], nets),
                         pair.choose([request(1, turn=4)], nets))
        pair.choose([request(0), request(1)], nets)
        self.assertEqual(nets['runner'].calls, [[0.], [1.], [1.], [3., 5.]])
        self.assertEqual(pair.streams[0, 'runner'].getstate(), pair.streams[1, 'runner'].getstate())

    def test_sham_and_pre_fork_checks(self):
        pair = Branches([0], 17, 'pace-test', 1)
        self.assertEqual(pair.choose([request(0, 'corp'), request(1, 'corp')], self.nets), [1, 1])
        self.assertFalse(pair.split)
        with self.assertRaisesRegex(ValueError, 'observations'):
            pair.choose([request(0), request(1, turn=2)], self.nets)
        pair.hidden[0, 'runner'] = torch.zeros(1)
        with self.assertRaisesRegex(ValueError, 'memories'):
            pair.choose([request(0), request(1)], self.nets)

    def test_runner_pressure_changes_only_the_frozen_runner_and_hashes_the_common_prefix(self):
        pair = Branches([32], 17, 'pace-test', .6, 'runner')
        self.assertEqual(pair.jobs, [dict(index=32, corp='net', runner='past')] * 2)
        corp = [request(i, 'corp', frozen='runner') for i in range(2)]
        runner = [request(i, frozen='runner') for i in range(2)]
        a, b = pair.choose(corp, self.nets)
        self.assertEqual(a, b)
        # The first Runner draw is .657255, between .6 and its tempered value.
        self.assertEqual(pair.choose(runner[::-1], self.nets), [0, 1])
        self.assertEqual(pair.split[0]['side'], 'runner')
        self.assertEqual(pair.split[0]['step'], 1)
        self.assertEqual(self.nets['runner'].calls, [[0.]])
        pair.choose([request(0, 'corp', 2, 'runner'), request(1, 'corp', 4, 'runner')], self.nets)
        pair.choose(corp, self.nets)
        self.assertEqual(self.nets['corp'].calls, [[0.], [1., 1.], [3., 5.]])
        for i in range(2):
            pair.complete(dict(i=i, steps=4, winner='corp', deal='pace-test/32', corp='c', runner='r',
                               lists=['a', 'b']))
        record, = pair.records()
        digest = hashlib.sha256()
        for observation in (corp[0], runner[0]):
            data = observation['row']
            digest.update(len(data).to_bytes(4, 'little'))
            digest.update(data)
            if observation['side'] == 'corp':
                digest.update(a.to_bytes(4, 'little'))
        self.assertEqual(record['fork']['prefix_sha256'], digest.hexdigest())
        self.assertEqual(record['first_frozen_sha256'], hashlib.sha256(runner[0]['row']).hexdigest())
        self.assertNotEqual(record['baseline']['transcript_sha256'], record['treatment']['transcript_sha256'])

    def test_sham_requires_identical_digests_and_draws(self):
        def sham():
            return Branches([0], 17, 'pace-test', 1, 'runner')

        batch = [request(i, frozen='runner') for i in range(2)]
        pair = sham()
        pair.streams[1, 'runner'].getrandbits(24)
        with self.assertRaisesRegex(ValueError, 'draws'):
            pair.choose(batch, self.nets)
        pair = sham()
        pair.choose(batch, self.nets)
        pair.digests[1].update(b'altered')
        for i in range(2):
            pair.complete(dict(i=i, steps=1, winner='runner', deal='pace-test/0', corp='c', runner='r',
                               lists=['a', 'b']))
        with self.assertRaisesRegex(ValueError, 'Unchanged pair'):
            pair.records()

    def test_targets_cannot_be_supplied_to_either_pilot(self):
        for side in ('corp', 'runner'):
            for index in (2, 3, -1):
                pair = Branches([0], 17, 'pace-test', .6, 'runner')
                batch = [request(i, side, frozen='runner') for i in range(2)]
                row = np.frombuffer(batch[0]['row'], dtype='<i2').copy()
                row[index] = 1
                for x in batch:
                    x['row'] = row.tobytes()
                with self.assertRaisesRegex(ValueError, 'unlabelled'):
                    pair.choose(batch, self.nets)
            self.assertFalse(self.nets[side].calls)

    def test_frozen_runner_requires_the_previous_complete_block_of_the_same_lane(self):
        self.assertEqual(checkpoints(), dict(corp=129024, runner=131072))
        self.assertEqual(checkpoints(245760, 'runner'), dict(corp=245760, runner=243712))
        for bad in (2048, 245761):
            with self.assertRaises(ValueError):
                checkpoints(bad, 'runner')
        block = dict(lane='scratch', start=241664, end=243712, incomplete=0, sha256='a')
        meta = dict(teacher_free=True, games=243712)
        validate('scratch', 'runner', block, meta, 'a', at=245760, frozen='runner')
        for b, m in [(dict(block, incomplete=1), meta), (block, dict(meta, teacher_free=False)),
                     (block, dict(meta, games=245760)), (dict(block, lane='imitation'), meta)]:
            with self.assertRaises(ValueError):
                validate('scratch', 'runner', b, m, 'a', at=245760, frozen='runner')

    def test_mixed_lineages_or_mismatched_checkpoint_hash_rejected(self):
        block = dict(lane='scratch', start=126976, end=129024, incomplete=0, sha256='a')
        meta = dict(teacher_free=True, games=129024)
        validate('scratch', 'corp', block, meta, 'a')
        for lane, seat, teacher, sha in [('imitation', 'corp', False, 'a'),
                                         ('scratch', 'runner', True, 'a'),
                                         ('scratch', 'corp', False, 'a'),
                                         ('scratch', 'corp', True, 'b')]:
            with self.assertRaises(ValueError):
                validate(lane, seat, block, dict(meta, teacher_free=teacher), sha)

    def test_capped_or_mispaired_games_cannot_enter_summary(self):
        row = dict(steps=0, deal='pace-test/0', winner='runner', corp='c', runner='r', lists=['a', 'b'])
        with self.assertRaises(ValueError):
            self.pair.complete(dict(row, i=0, winner=None))
        self.pair.complete(dict(row, i=0))
        with self.assertRaises(ValueError):
            self.pair.records()
        self.pair.complete(dict(row, i=1, lists=['a', 'other']))
        with self.assertRaisesRegex(ValueError, 'Mismatched deals'):
            self.pair.records()

    def test_point_timing_includes_non_scorers_forfeits_and_terminal_scores(self):
        a = dict(turn=5, winner='corp', reason='flatline', ledger=[[3, 0, 2]], final=[0, 2])
        b = dict(turn=8, winner='corp', reason='points', ledger=[
            [3, 2, 0], [4, 0, 0], [6, 4, 0], [8, 7, 0]], final=[7, 0])
        self.assertEqual(measures(a)['corp_first_positive_turn_capped_9'], 9)
        self.assertEqual(measures(a)['runner_points_at_8'], 2)
        self.assertEqual(measures(b)['corp_points_at_4'], 0)
        self.assertEqual(measures(b)['corp_positive_by_4'], 1)
        result = summary([dict(index=0, fork=None, baseline=a, treatment=a),
                          dict(index=1, fork=dict(step=2), baseline=a, treatment=b)])
        self.assertEqual(result['changed'], 1)
        self.assertEqual(result['means']['corp_points_at_8']['change'], 3.5)
        self.assertEqual(result['means']['corp_win']['change'], 0)
        self.assertEqual(result['means']['corp_flatline']['change'], -.5)
        self.assertEqual(result['means']['corp_points_win_by_8']['change'], .5)
        r = measures(dict(turn=8, winner='runner', reason='points', ledger=[[8, 3, 7]], final=[3, 7]))
        self.assertEqual(r['runner_points_win_by_8'], 1)
        self.assertEqual(r['runner_win'], 1)
        with self.assertRaisesRegex(ValueError, 'ledger'):
            measures(dict(b, final=[4, 0]))


if __name__ == '__main__':
    unittest.main()
