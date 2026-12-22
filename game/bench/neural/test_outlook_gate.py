"""E1351. Compare real compact target tables with the per-seat reference."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_unroll_memory import paired_histories
from test_shared_epoch import marker
import opening_advantage
import outlook_credit
import outlook_gate
import queue_outlook


class Worker(unittest.TestCase):
    def test_forced_rows_reactions_skipped_rounds_cross_game_bounds_and_tail(self):
        for full in (True, False):
            cache = paired_histories(full)
            original = cache.targets.clone()
            baseline = outlook_credit.labels(cache, False)
            self.assertEqual(baseline['changed'], 0)
            self.assertTrue(torch.equal(cache.targets, original))
            applied = outlook_credit.labels(cache, True)
            self.assertEqual(applied['blend_sha256'], baseline['blend_sha256'])
            self.assertEqual(applied['applied_sha256'], baseline['blend_sha256'])
            self.assertNotEqual(applied['applied_sha256'], baseline['applied_sha256'])
            with self.assertRaisesRegex(ValueError, 'repeated'):
                outlook_credit.labels(cache, True)
            n = opening_advantage.apply(cache.sequences, 2, 'opening', .25)
            self.assertEqual(applied['roots'], n)
            self.assertEqual(n, 9 if full else 7)
            self.assertEqual(applied['terminals'], 5 if full else 3)
            np.testing.assert_array_equal(cache.targets[:, 3].numpy(),
                                          np.concatenate([s.advantages for s in cache.sequences]))
            self.assertTrue(torch.equal(cache.targets[:, :3], original[:, :3]))

    def test_verified_credit_hash_and_real_pass_order_are_required(self):
        log = marker()
        log[-4].update(iteration=0, games=432, teacher_free=True, rollout_sha256='0'*64, behavior_sha256='4'*64)
        for device in (0, 1):
            pair = []
            for slot in (0, 1):
                enabled = outlook_gate.assignment(device, slot)
                proof = dict(outlook_credit.labels(paired_histories(True), enabled),
                             device=device, slot=slot, enabled=enabled, iteration=0,
                             blocks=log[-1]['shared']['blocks'], passes=['c'*64, 'd'*64],
                             rollout_sha256='0'*64, behavior_sha256='4'*64)
                outlook_gate.verify(proof, device, 0, False, slot=slot, log=log)
                pair.append(proof)
                for error in (dict(applied_sha256='c'*64), dict(enabled=not enabled), dict(roots=0),
                              dict(changed=-1), dict(behavior_sha256='2'*64), dict(passes=['a'*64]),
                              dict(terminals=865), dict(games=True), dict(extra='unreviewed')):
                    with self.assertRaises(ValueError):
                        outlook_gate.verify(proof | error, device, 0, False, slot=slot, log=log)
            queue_outlook.match_opening(*pair)
            for error in (dict(passes=['e'*64, 'd'*64]), dict(blend_sha256='b'*64), dict(terminals=2)):
                with self.assertRaises(ValueError):
                    queue_outlook.match_opening(pair[0], pair[1] | error)

    def test_replay_rejects_stale_labels_and_duplicate_blocks(self):
        net, opt = object(), object()
        a, b = object(), object()
        group = [(a, 0), (b, 0)]
        cache = SimpleNamespace(sequences=[a, b], targets=torch.zeros((2, 4)),
                                index={(id(a), 0): 0, (id(b), 0): 1})
        plan = SimpleNamespace(layout=SimpleNamespace(cache=cache), update=lambda *a: None)
        ordered = SimpleNamespace(plan=plan, finish=lambda: True,
                                  run=lambda *a, **kw: plan.update(net, opt, group))
        proof = dict(blocks=2, passes=[])
        wrapper = outlook_credit.Passes(ordered, cache, proof)
        args = (None, net, opt, cache.sequences, None, None)
        wrapper.run(*args, rl=True, resident=cache)
        with self.assertRaises(ValueError):
            wrapper.finish()
        with patch.object(ordered, 'run', lambda *a, **kw: plan.update(net, opt, group[1:]*2)):
            with self.assertRaisesRegex(ValueError, 'Repeated'):
                wrapper.run(*args, rl=True, resident=cache)
        group.reverse()
        wrapper.run(*args, rl=True, resident=cache)
        self.assertTrue(wrapper.finish())
        self.assertNotEqual(*proof['passes'])
        stale = outlook_credit.Passes(ordered, cache, dict(blocks=2, passes=[]))
        cache.targets[1, 3] = .5
        with self.assertRaisesRegex(ValueError, 'Changed'):
            stale.run(*args, rl=True, resident=cache)


if __name__ == '__main__':
    unittest.main()
