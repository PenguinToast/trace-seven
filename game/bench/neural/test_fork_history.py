"""Exercise sparse evidence at the boundary between live and shadow play."""
from hashlib import sha256
import unittest

import numpy as np
import torch

import fork_batch
from fork_coupling import masses
from fork_history import History, target


def row(turn, side=1, *, forced=False, reaction=False):
    a = 1 if forced else 3
    r = np.zeros(52+2*33+36*a, dtype='<i2')
    r[:9] = 2, a, -1, 0, side, side, turn, 2, int(reaction)
    r[18], r[-2:] = 3, -1
    r[116:-2].reshape(a, 36)[:, 1] = np.arange(a)+10
    return r


class Live:
    def __init__(self, games=1, **kw):
        self.history = History(games, 'A', 31, **kw)
        self.hashes = [sha256() for _ in range(games)]
        self.memory = torch.arange(384, dtype=torch.float32).view(2, 192)
        self.logs = np.log(np.array([.25, .625, .125], np.float32))
        self.trace = [[] for _ in self.hashes]
        self.capture = fork_batch.Capture(games)

    def step(self, r, action=1, value=.25, *, i=0, logs=None):
        logs = self.logs if logs is None else logs
        digest, trace = self.hashes[i], self.trace[i]
        digest.update(r.nbytes.to_bytes(4, 'little')+r.tobytes())
        self.history.append(i, len(trace), r, action, logs, value, digest, self.memory)
        self.capture.append(i, len(trace), r, action, float(logs[action]), value, self.memory[r[4]])
        trace.append(action)
        digest.update(action.to_bytes(4, 'little'))

    def evidence(self):
        return dict(trace=self.trace, digests=[h.hexdigest() for h in self.hashes],
                    ends=[dict(i=i, winner='runner' if i else 'corp') for i in range(len(self.trace))])


class HistoryTest(unittest.TestCase):
    def test_runner_horizon_matches_credited_history_and_freezes_both_seats(self):
        live = Live(max_options=6)
        turn = target('A', 31, 0)
        live.step(row(turn-1))
        live.step(row(turn, 0))
        live.step(row(turn), 0, logs=np.array([0., -80., -80.], np.float32))
        r = row(turn)
        opening = live.hashes[0].copy()
        opening.update(r.nbytes.to_bytes(4, 'little')+r.tobytes())
        memory = live.memory.clone()
        live.step(r, 0)
        live.memory.zero_()
        corp, reaction = row(turn+1, 0), row(turn+2, reaction=True)
        live.step(corp, 2)
        live.step(row(turn+2, forced=True), 0, logs=np.zeros(1, np.float32))
        live.step(reaction)
        live.step(row(turn+2), value=-.375)
        for _ in range(40):
            live.step(row(turn+3), value=.75)
        logs = live.logs.copy()
        live.logs.fill(np.nan)
        evidence = live.evidence()
        evidence['data'] = live.history.finish(evidence)
        root, = evidence['data']
        self.assertEqual((root['tick'], root['before'], root['bootstrap'], root['future']),
                         (3, .25, 7, -.375))
        torch.testing.assert_close(root['after'], memory)
        self.assertEqual(root['pair'].old, (float(logs[0]), float(logs[1])))
        self.assertEqual(fork_batch.plan(evidence, 0).packet(),
                         dict(deal=0, choices=[1, 1, 0, 1], opening=opening.hexdigest()))
        live.capture.credit(evidence)
        selected, = live.capture.align(evidence, {0: -.625})
        self.assertEqual(selected[1:], (2, root['pair'], -.625))
        clocks = root['clocks']
        self.assertEqual((live.history.options, live.history.menus), ([6], [[]]))
        self.assertEqual(len(clocks.times), 2)
        for observation, move in ((corp, 2), (reaction, 1)):
            self.assertEqual(clocks.choose(observation, masses([logs])[0]), move)
        self.assertFalse(clocks.times)

    def test_deal_local_streams_terminal_and_no_eligible_opening(self):
        schedule = [target('A', 31, i) for i in range(64)]
        self.assertEqual(set(schedule), set(range(2, 8)))
        for learner, update in [('A', 32), ('B', 31)]:
            self.assertNotEqual(schedule, [target(learner, update, i) for i in range(64)])

        def run(order):
            live = Live(3)
            for i in order:
                live.step(row(schedule[i]), i=i)
                live.step(row(schedule[i], 0), 0, i=i)
            live.step(row(1), i=2)
            roots = live.history.finish(live.evidence())
            self.assertEqual([r.get('future') for r in roots], [-1., 1., None])
            return [(r['pair'], r['clocks'].times) for r in roots[:2]]
        self.assertEqual(run([0, 1]), run([1, 0]))

    def test_fail_closed_on_overflow_repair_or_wrong_prefix(self):
        live = Live(max_options=2)
        live.step(row(7))
        with self.assertRaisesRegex(ValueError, 'over-budget'):
            live.step(row(7))
        for key, wrong in [('trace', [[0]]), ('digests', ['0'*64]),
                           ('ends', [dict(i=0, winner=None)])]:
            live = Live()
            live.step(row(7))
            with self.assertRaises(ValueError):
                live.history.finish({**live.evidence(), key: wrong})
        live = Live()
        live.hashes[0].update(b'wrong')
        with self.assertRaisesRegex(ValueError, 'prefix'):
            live.step(row(7))
        labeled = row(7)
        labeled[-1] = 2
        with self.assertRaisesRegex(ValueError, 'labeled'):
            Live().step(labeled)


if __name__ == '__main__':
    unittest.main()
