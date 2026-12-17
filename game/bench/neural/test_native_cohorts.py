"""The two pipes share no slots or step counters, only a rollout schedule."""
import hashlib
from io import BytesIO
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import MagicMock, patch

from native import END, HEADER, POLICY_LIMIT, POLICY_MAGIC, ROW
from native_cohorts import Cohorts
from test_native import observation


def frame(rows, terminals=()):
    body = b''.join(END.pack(*end) + (1).to_bytes(4, 'little') for end in terminals)
    for i, side in rows:
        obs = observation(side)
        body += ROW.pack(i, len(obs)) + obs.tobytes()
    # v7 shadow with forced passes. One pass in every terminal record.
    return HEADER.pack(POLICY_MAGIC+20+2+1, len(body), len(rows), len(terminals)) + body


def process(wire):
    proc = MagicMock()
    proc.__enter__.return_value = proc
    proc.stdin, proc.stdout = BytesIO(), BytesIO(wire)
    proc.poll.return_value = None

    def wait(timeout):
        proc.poll.return_value = 0
        return 0

    proc.wait.side_effect = wait
    return proc


class CohortTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.file = Path(folder.name) / '0000.json'
        self.spec = dict(games=6, parallel=4, seed='round/3', pairs=[['a', 'b'], ['c', 'd']],
                         mode='policy', warmup=0, forced_passes=True, live_ice=True,
                         subroutines=True, captions=True, run_history=True, corp_text=True)
        self.file.write_text(json.dumps(self.spec))
        self.config = dict(version=2, workers=2, groups=2, seed='round/3', parallel=4, maxSteps=POLICY_LIMIT)
        self.jobs = [dict(index=i, corp='net', runner='net') for i in range(6)]
        self.first = frame([(0, 0), (1, 1)])
        env = patch.dict(os.environ, TRACE7_POLICY_THREADS='2')
        env.start()
        self.addCleanup(env.stop)

    def test_outstanding_frames_refill_retirement_and_audit_use_global_ids(self):
        # Three games per shard and a two-pair schedule. Shard two starts
        # with the second registration, even on the first refill.
        wire = self.first + frame([(2, 1), (1, 0)], [(0, 2, 2)]) + frame([], [(2, 0, 2), (1, 1, 3)])
        children = [process(wire), process(wire)]
        audit = MagicMock()
        sim = Cohorts(self.file, 'rust', audit=audit, defer_hashes=True)
        with patch('native_cohorts.subprocess.Popen', side_effect=children) as popen:
            with sim([], self.config, self.jobs, None) as d:
                self.assertEqual(d.remaining, [3, 3])
                self.assertTrue(d.defer_hashes)
                for w, call in enumerate(popen.call_args_list):
                    exe, mode, file, seeds = call.args[0]
                    ids = range(3*w, 3*w+3)
                    self.assertEqual((exe, mode), ('rust', 'replay-policy'))
                    self.assertEqual(call.kwargs['env']['TRACE7_POLICY_THREADS'], '1')
                    self.assertEqual(json.loads(seeds.read_bytes()), [f'round/3/{i}' for i in ids])
                    self.assertEqual(json.loads(file.read_bytes()),
                                     dict(self.spec, games=3, parallel=2, seed='frozen-replay',
                                          pairs=[self.spec['pairs'][i % 2] for i in ids]))
                self.assertEqual(os.environ['TRACE7_POLICY_THREADS'], '2')
                for w in (1, 0):
                    packet = d.receive(w)
                    self.assertEqual([r['i'] for r in packet['batch']], [3*w, 3*w+1])
                    self.assertRaises(RuntimeError, d.receive, w)
                d.drain_hashes()
                d.drain_hashes()
                self.assertRaises(ValueError, d.send, 0, [1, 2])
                self.assertRaises(ValueError, d.send, -1, [0, 1])
                d.send(0, [0, 1])
                d.send(1, [1, 0])
                for w in (0, 1):
                    packet = d.receive(w)
                    self.assertEqual([r['i'] for r in packet['batch']], [3*w+2, 3*w+1])
                    self.assertEqual(packet['results'], [dict(i=3*w, winner=None, steps=2, forced_passes=1)])
                    d.drain_hashes()
                self.assertEqual(d.remaining, [2, 2])
                d.send(1, [1, 1])
                d.send(0, [0, 0])
                for w in (1, 0):
                    self.assertEqual([r['i'] for r in d.receive(w)['results']], [3*w+2, 3*w+1])
                self.assertEqual(d.remaining, [0, 0])
                self.assertIsNone(sim.trace)
        self.assertEqual(sim.spec, self.spec)
        self.assertEqual(sim.trace, [[0], [1, 0], [0], [1], [0, 1], [1]])
        self.assertEqual([c.args for c in audit.submit.call_args_list], [(i, sim.trace[i]) for i in (5, 4, 2, 1)])
        for i, choices in enumerate(sim.trace):
            h = hashlib.sha256()
            sides = ([0], [1, 0], [1])[i % 3]
            for side, choice in zip(sides, choices, strict=True):
                data = observation(side).tobytes()
                h.update(len(data).to_bytes(4, 'little') + data + choice.to_bytes(4, 'little'))
            self.assertEqual(sim.digests[i], h.hexdigest())
        self.assertEqual(list(self.file.parent.iterdir()), [self.file])

    def test_failure_kills_both_shards_and_keeps_only_unverified_prefixes(self):
        children = [process(self.first), process(self.first)]
        sim = Cohorts(self.file, 'rust')
        with patch('native_cohorts.subprocess.Popen', side_effect=children):
            with self.assertRaises(EOFError):
                with sim([], self.config, self.jobs, None) as d:
                    d.receive(0)
                    d.receive(1)
                    d.send(1, [1, 0])
                    d.receive(1)
        for child in children:
            child.kill.assert_called_once()
        self.assertIsNone(sim.trace)
        self.assertIsNone(sim.digests)
        prefix = self.file.with_suffix('.failed.json')
        self.assertEqual(json.loads(prefix.read_bytes()), [[], [], [], [1], [0], []])
        other = process(self.first)
        with patch('native_cohorts.subprocess.Popen', side_effect=[other, OSError('spawn')]):
            with self.assertRaisesRegex(OSError, 'spawn'):
                with sim([], self.config, self.jobs, None):
                    self.fail('partial startup')
        other.kill.assert_called_once()
        self.assertEqual(json.loads(prefix.read_bytes()), [[], [], [], [1], [0], []])
        self.assertEqual(set(self.file.parent.iterdir()), {self.file, prefix})

    def test_publish_only_after_both_pipes_drain_and_close_cleanly(self):
        wire = self.first + frame([(2, 1)], [(0, 1, 2), (1, 0, 2)]) + frame([], [(2, 1, 2)])
        for trailing, reason in [(b'', 'not fully drained'), (b'extra', 'close cleanly')]:
            sim = Cohorts(self.file, 'rust')
            children = [process(wire), process(wire + trailing)]
            with patch('native_cohorts.subprocess.Popen', side_effect=children), self.assertRaisesRegex(RuntimeError, reason):
                with sim([], self.config, self.jobs, None) as d:
                    for w in (0, 1):
                        d.receive(w)
                        d.send(w, [0, 1])
                        d.receive(w)
                        if not w or trailing:
                            d.send(w, [1])
                            d.receive(w)
            self.assertIsNone(sim.trace)
            self.assertIsNone(sim.digests)

    def test_refuses_unsupported_splits_before_launch(self):
        sim = Cohorts(self.file, 'rust')
        for change in (dict(games=5), dict(parallel=3), dict(parallel=8), dict(mode='random'),
                       dict(ordinals=list(range(6))), dict(seeds=None), dict(seed='frozen-replay')):
            self.file.write_text(json.dumps(dict(self.spec, **change)))
            self.assertRaises(ValueError, Cohorts, self.file, 'rust')
        self.file.write_text(json.dumps(self.spec))
        with patch('native_cohorts.subprocess.Popen') as popen:
            for cfg, jobs, threads in [(self.config, self.jobs, t) for t in ('1', '3', '66', '2x')] + [
                    (dict(self.config, workers=1), self.jobs, '2'), (dict(self.config, groups=1), self.jobs, '2'),
                    (dict(self.config, seed='other'), self.jobs, '2'), (self.config, self.jobs[::-1], '2')]:
                with patch.dict(os.environ, TRACE7_POLICY_THREADS=threads), self.assertRaises(ValueError):
                    with sim([], cfg, jobs, None):
                        self.fail('invalid split')
            popen.assert_not_called()


if __name__ == '__main__':
    unittest.main()
