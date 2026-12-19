"""E423 routes only masked Corp seats to the clone, including TS repairs."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import Trajectory
from corp_lag import Opponent
from corp_lag_proof import verify_rotation
from model import Policy
from native import _prepare_credit
from native_audit import replace_games
import native_forward
from test_lagged_proof import INITIAL, PRIOR, receipt
from test_native_forward import SPEC, request
from test_paired_actor import sample


def dispatch(corp):
    slots = [None] * 8
    slots[corp] = 'corp'
    return sha256(json.dumps(slots, separators=(',', ':')).encode()).hexdigest()


class CorpLag(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def setUp(self):
        directory = TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        root = Path(directory.name)
        self.args = SimpleNamespace(output=root, checkpoint=root/'parent.pt', corp_rival_only=True,
                                    rival_lag=8, seed=491, epochs=2, stream_audit=True, audit_workers=1,
                                    repair_mismatches=True, reference=False, transfer=False, resident=True,
                                    current_links=True, forced_passes=True, packed_rollout=True)
        spec = dict(SPEC, profile='manual-compact-9-pass')
        self.model = Policy(spec, width=16, depth=1).eval()
        self.state = dict(model=self.model.state_dict(), metadata=dict(teacher_free=True),
                          config=self.model.config, catalog_hash=self.model.catalog_hash, schema=spec)
        torch.save(self.state, self.args.checkpoint)
        self.initial = sha256(self.args.checkpoint.read_bytes()).hexdigest()

    def actor(self):
        return Opponent(self.args, self.model, None, True, self.initial)

    def test_recovered_actor_assignment_and_exclusions_are_distinct(self):
        actor = self.actor()
        # The masked Runner at 4 and Corp at 6 become retry slots 0 and 1.
        opening = actor.begin(0, 8)
        self.assertEqual(opening['dispatch_sha256'], dispatch(6))
        forwards = []
        actor.rival.register_forward_pre_hook(lambda _, x: forwards.append(x[0][:, 0].tolist()))
        jobs = [dict(index=i, corp='net', runner='net') for i in range(8)]
        missing = [4, 6]

        def simulate(sim, jobs, nets, record_order):
            self.assertTrue(record_order)
            forward = native_forward.Forward(nets['net'], None, len(jobs), optimized=True)
            forwards_before = len(forwards)
            for side in ('corp', 'runner'):
                forward.step([request(i, side, 3, 2) for i in range(len(jobs))], bf16=False)
            self.assertEqual(forwards[forwards_before:], [[0]])
            results, tapes = [], []
            for i, job in enumerate(jobs):
                retired = sim.retry is None and job['index'] in missing
                pair, info, moves, digests = sample()
                results.append(dict(i=i, winner=None if retired else 'corp'))
                sim.trace.append([] if retired else moves[0])
                sim.digests.append(None if retired else digests[0])
                if not retired:
                    for seq, meta in zip(pair, info, strict=True):
                        t = Trajectory(i)
                        t.extend((row, *b) for row, b in zip(seq.rows, seq.behavior, strict=True))
                        t.prior_counts = meta.prior_counts
                        tapes.append(t)
            return results, tapes

        sim = SimpleNamespace(trace=[], digests=[], retry=None)
        retry = SimpleNamespace(trace=[], digests=[], retry=missing)
        with patch('corp_lag.play', simulate):
            results, primary = actor.play(sim, jobs, {'net': self.model})
            recovered, fresh = actor.play(retry, [jobs[i] for i in missing], {'net': self.model})
        tapes = replace_games(results, primary, sim, recovered, fresh, retry)
        self.assertEqual([i for i, t in enumerate(tapes) if t.corp_clone], [12])
        full = _prepare_credit(results, tapes, 8, False, None)
        tapes[9].corp_clone = True
        with self.assertRaisesRegex(ValueError, 'dispatch'):
            actor.credit(full, results, tapes, sim)
        tapes[9].corp_clone = False
        kept, _, _, _, decisions, info = actor.credit(full, results, tapes, sim)
        self.assertEqual(decisions, 35)
        self.assertEqual([id(s.rows[0]) for s in kept],
                         [id(t[0][0]) for i, t in enumerate(tapes) if i not in (9, 12)])
        self.assertEqual(info['rotation']['seats']['runner']['excluded'], 1)
        self.assertEqual(info['rotation']['seats']['corp']['excluded'], 4)

    def test_restored_learner_and_older_clone_must_both_be_corp_only(self):
        args = self.args
        opening = self.actor().begin(0, 8)
        saved = dict(self.state, step=2, metadata=dict(**opening, source=str(args.checkpoint),
                                                       teacher_free=True, games=8))
        log = receipt('older', 0)
        log[-4]['rotation'].update(opening)
        argv = ['deals', str(args.output), '--seed', '491', '--rival-lag', '8', '--corp-rival-only']
        identity = dict(initial=self.initial, args=argv)

        def commit():
            path = args.output/'0000.pt'
            torch.save(saved, path)
            marker = dict(log=log, files={'.pt': sha256(path.read_bytes()).hexdigest()}, identity=identity)
            (args.output/'0000.ready.json').write_text(json.dumps(marker))

        commit()
        # A restored learner is newer than the rival during warm-up.
        self.assertEqual(self.actor().begin(1, 8)['rival_version'], 0)
        actor = self.actor()
        actor.begin(0, 8)
        actor.roles = None  # finished an update in this process
        self.assertEqual(actor.begin(9, 8)['rival_version'], 1)
        saved['metadata']['corp_rival_only'] = False
        commit()
        with self.assertRaisesRegex(ValueError, 'checkpoint'):
            self.actor().begin(1, 8)
        actor.roles = None
        with self.assertRaisesRegex(ValueError, 'checkpoint'):
            actor.begin(9, 8)
        argv.pop()
        commit()
        with self.assertRaisesRegex(ValueError, 'identity'):
            self.actor().begin(1, 8)
        args.corp_rival_only = False
        with self.assertRaisesRegex(ValueError, 'Corp-only'):
            self.actor()

    def test_proof_rejects_a_symmetric_or_reassigned_dispatch(self):
        for label in ('control', 'older'):
            args = label, 9, 491, 8, INITIAL, PRIOR
            log = receipt(label, 9, cuda=True)
            with self.assertRaises(ValueError):
                verify_rotation(*args, log)
            info = log[-4]['rotation']
            info.update(corp_rival_only=True, dispatch_sha256=dispatch(6))
            info['seats']['corp']['excluded'] = 4
            info['all_decisions'] += 3
            original = deepcopy(log)
            result = verify_rotation(*args, log)
            self.assertEqual(original, log)
            self.assertEqual((result['rival_decisions'], result['current_excluded_decisions']), (4, 1))
            for key, altered in (('dispatch_sha256', info['roles_sha256']), ('dispatch_sha256', dispatch(7)),
                                 ('corp_rival_only', 1), ('roles_sha256', dispatch(6)), ('rival_version', 2)):
                with self.subTest(key=key), patch.dict(info, {key: altered}), self.assertRaises(ValueError):
                    verify_rotation(*args, log)


if __name__ == '__main__':
    unittest.main()
