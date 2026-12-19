"""CPU comparison of stream replay with the ordinary packed self-play path."""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import random
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_compact import _CPU
from arena import play
from model import Policy
from native import END, HEADER, Manual, POLICY_LIMIT, POLICY_MAGIC, ROW, _prepare_credit
from stream_actor import StreamActor
from test_actor_speed import frame, linked
from test_belief_loss import SPEC


def wire():
    """Two seats per game, changing batch order and one eager overflow."""
    data = bytearray()
    magic = POLICY_MAGIC + 4*(9-2) + 2 + 1
    for batch in ([linked(0, False, 31), frame(1, True, 8, 1)],
                  [linked(1, False, 32), frame(0, True, 7, 5)],
                  [frame(0, False, 7, 65), frame(1, True, 6, 4)],
                  [frame(1, True, 5, 3), frame(0, False, 6, 3)]):
        body = b''.join(ROW.pack(x['i'], len(x['row'])//2)+x['row'] for x in batch)
        data += HEADER.pack(magic, len(body), len(batch), 0)+body
    ends = b''.join(END.pack(i, i, 5)+(1).to_bytes(4, 'little') for i in range(2))
    return data+HEADER.pack(magic, len(ends), 0, 2)+ends


class StreamActorTests(unittest.TestCase):
    def setUp(self):
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled(),
                        warn_only=torch.is_deterministic_algorithms_warn_only_enabled())
        torch.use_deterministic_algorithms(True)
        self.enterContext(torch.random.fork_rng(devices=[]))
        torch.random.default_generator.manual_seed(601)
        self.net = Policy(dict(SPEC, profile='manual-compact-9-pass'), width=192, depth=1).eval()
        self.path = Path(self.enterContext(TemporaryDirectory()))/'a0-0000.json'
        launch = self.enterContext(patch('native.subprocess.Popen'))
        proc = launch.return_value.__enter__.return_value
        proc.wait.return_value = 0
        proc.stdout, proc.stdin = BytesIO(wire()), BytesIO()
        files = {}

        def save(suffix, data):
            raw = json.dumps(data).encode()
            self.path.with_suffix(suffix).write_bytes(raw)
            files[suffix] = sha256(raw).hexdigest()

        config = dict(seed='opening', parallel=2, maxSteps=POLICY_LIMIT)
        save('.json', dict(config, games=2, forced_passes=True, live_ice=True, subroutines=True,
                           captions=True, run_history=True, access_links=True, current_links=True, mode='policy'))
        sim = Manual(self.path, 'unused', shadow=True, defer_hashes=True)
        jobs = [dict(index=i, runner='net', corp='net') for i in range(2)]
        stock = _CPU(self.net)
        stock.bf16 = False
        results, trajectories = play(config, jobs, {'net': self.net}, sample=True, record=True, simulator=sim,
                                     graphs={'net': stock}, packed_rollout=True)
        self.expected, _, rollout, behavior, decisions, _ = _prepare_credit(results, trajectories, 2, False, None)
        checked = [dict(deal=i, digest=sim.digests[i], steps=r['steps'], winner=r['winner'],
                        passes=r['forced_passes']) for i, r in enumerate(results)]
        save('.choices.json', sim.trace)
        save('.audit.json', dict(checked=checked, replayed=[], disputed=[]))
        log = [dict(graphs=len(stock.entries), replays=3, dynamic=stock.fallback, oom=0),
               dict(games=2, iteration=0, decisions=decisions, teacher_free=True,
                    rollout_sha256=rollout.hexdigest(), behavior_sha256=behavior.hexdigest())]
        save('.ready.json', dict(identity=dict(args=['--seed', '601']), log=log, files=files))
        proc.stdout, proc.stdin = BytesIO(wire()), BytesIO()
        self.actor = StreamActor(self.path, 'unused', self.net, 601)

    def test_warm_and_threaded_replay_are_stock_including_credit(self):
        rng, py_rng = torch.get_rng_state(), random.getstate()
        proof, sequences = self.actor.warmup(with_sequences=True)
        self.assertEqual((proof['frames'], proof['graphs'], proof['rows']), ([2, 1, 1], 2, 8))
        for seq, ref in zip(sequences, self.expected, strict=True):
            self.assertEqual(seq.result, ref.result)
            self.assertEqual(seq.advantages.tobytes(), ref.advantages.tobytes())
            self.assertEqual(seq.behavior[-1][2].tobytes(), ref.behavior[-1][2].tobytes())
        barrier = []
        expected = self.actor.memory._history.clone()
        self.actor.memory._history.fill_(17)
        with (patch('torch.cuda.synchronize', side_effect=AssertionError('device-wide sync')),
              ThreadPoolExecutor(max_workers=1) as pool):
            timed = pool.submit(self.actor.run, before_verify=lambda: barrier.append(True)).result()
        self.assertEqual(barrier, [True])
        self.assertTrue(torch.equal(self.actor.memory._history, expected))
        self.assertEqual(timed['wall_s'], timed['end']-timed['start'])
        self.assertEqual(proof['behavior_sha256'], timed['behavior_sha256'])
        self.assertTrue(torch.equal(rng, torch.get_rng_state()))
        self.assertEqual(py_rng, random.getstate())

    def test_missing_graph_fails_before_recapture(self):
        with self.assertRaisesRegex(ValueError, 'warm up'):
            self.actor.run()
        self.actor.warmup()
        self.actor.memory.fast.entries.clear()
        with self.assertRaisesRegex(ValueError, 'missing prewarmed'):
            self.actor.run()
        self.assertFalse(self.actor.memory.fast.entries)

    def test_declines_corrupt_tape_or_changed_sampling_or_credit(self):
        with self.assertRaisesRegex(ValueError, 'policy seed'):
            StreamActor(self.path, 'unused', self.net, 42)
        self.path.with_suffix('.choices.json').write_text('[]')
        with self.assertRaisesRegex(ValueError, 'changed tape'):
            StreamActor(self.path, 'unused', self.net, 601)
        self.actor.warmup()
        with patch('arena._sample', side_effect=lambda menu, *args: [0]*len(menu)):
            with self.assertRaisesRegex(ValueError, 'sampled trajectory'):
                self.actor.run()
        self.actor.expected['behavior_sha256'] = '0'*64
        with self.assertRaisesRegex(ValueError, 'behavior_sha256'):
            self.actor.run()


if __name__ == '__main__':
    torch.set_num_threads(1)
    unittest.main()
