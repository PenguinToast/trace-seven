"""Small, synthetic E883 grids. No evaluator, training weights or game cache required."""
from contextlib import chdir, nullcontext, redirect_stdout
from hashlib import sha256
from io import StringIO
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cross_field as field
import cross_games as actor
import cross_results as results


class CrossPlay(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.enterContext(patch.object(field, 'ROOT', root))
        self.enterContext(patch.object(field.panels, 'FIELD', root))
        self.enterContext(patch.object(field, 'SIZE', 4))
        self.weights = root/'weights'
        self.weights.mkdir()
        pins, panels = {}, {}
        for key in {k for pair in field.suite(120) for k in pair}:
            side, age = key.split('-')
            pins[key] = sha256(key.encode()).hexdigest()
            (self.weights/(pins[key]+'.pt')).write_bytes(key.encode())
            lane = panels.setdefault('circuit-'+side[0], {})
            lane['lane'+side[1]+'-'+age] = dict(sha=pins[key])
        self.spec = dict(pins=pins, actor=field.player_id(), study=field.panels.plan.PLAN,
                         reference='test', games=field.SIZE, deals=field.DEALS, temperature=field.TEMP,
                         through=120, seed=field.SEED)
        (root/'inputs-120.json').write_text(json.dumps(dict(spec=self.spec, digest=field.fingerprint(self.spec))))
        (root/'through-120.json').write_text(json.dumps(dict(reference='test', panels=panels)))
        stub = root/'dummy'
        stub.write_bytes(b'dummy')
        self.bun = dict(version='1.4.4', executable=str(stub), sha256=sha256(b'dummy').hexdigest())
        runtime = dict(bun=self.bun, threads=1, torch=str(torch.__version__))
        cfg = dict(pool='dev', seed=field.DEALS, parallel=4, maxSteps=24000, workers=4, runtime='bun',
                   version=2, headless=True, manual=True, binary=True, temperature=1., deterministic=True, groups=1)
        for c, r in field.suite(120):
            cell = dict(link=actor.bind(self.spec, runtime, c, r, cfg), games=self.games())
            self.write(results.cell(c, r), cell)

    def games(self):
        return [dict(i=i, winner='corp', steps=100, schedule=[1, i], lists=['C', 'R'], corp='C', runner='R')
                for i in range(4)]

    def write(self, path, cell):
        path.write_text(json.dumps(dict(cell=cell, sha256=actor.identity(cell))))

    def test_seat_signs_and_opponent_interaction(self):
        # New Corp wins only against the old Runner. New Runner wins only against new Corp.
        e = results.effects(0, 1, 0, 0)
        self.assertEqual(e, dict(corp_vs_old=1, corp_vs_new=0, runner_vs_old=0, runner_vs_new=1,
                                 corp=.5, runner=.5, both=.5, corp_balance=0, interaction=-1))
        self.assertEqual(results.effects(1, 0, 1, 1)['both'], -.5)

    def test_paired_openings_cancel_even_when_each_rate_has_uncertainty(self):
        for c, r in field.suite(120):
            if c.endswith('-120') == r.endswith('-120'):
                continue
            path = results.cell(c, r)
            cell = json.loads(path.read_bytes())['cell']
            fast = c[:2] in ('a1', 'b0')
            for i, row in enumerate(cell['games']):
                corp_win = (fast == c.endswith('-120')) == (i < 3)
                row['winner'] = 'corp' if corp_win else 'runner'
            self.write(path, cell)
        scored = results.report(120)['change']['0-120']
        self.assertEqual(scored['pooled']['both'], [0, 0, 0])
        self.assertEqual(scored['difference']['both'][0], 50)
        self.assertLess(scored['fast']['both'][1], scored['fast']['both'][2])

    def test_rehashed_game_still_requires_matching_registration_policy_and_terminal(self):
        path = results.cell('b1-120', 'a0-0')
        original = path.read_bytes()
        for change, reason in [({'lists': ['C', 'other']}, 'opening'), ({'step_cap': True}, 'Invalid game'),
                               ({'schedule': [9, 8]}, 'opening'), ({'winner': None}, 'Invalid game')]:
            with self.subTest(change=change):
                cell = json.loads(original)['cell']
                cell['games'][1].update(change)
                self.write(path, cell)
                with self.assertRaisesRegex(ValueError, reason):
                    results.read(120)
        cell = json.loads(original)['cell']
        cell['link']['weights'].reverse()
        self.write(path, cell)
        with self.assertRaisesRegex(ValueError, 'evaluation conditions'):
            results.read(120)

    def test_worker_reuses_complete_cell_and_scales_both_players_once(self):
        def play(config, jobs, nets, **kwargs):
            self.assertEqual(config['temperature'], 1.)
            self.assertEqual(set(nets), {'net', 'past'})
            logits, value, hidden = torch.tensor([-.6, 1.2]), torch.tensor(.7), torch.ones(3)
            for policy in nets.values():
                scores, v, h = policy((logits, value, hidden))
                torch.testing.assert_close(scores, torch.tensor([-1., 2.]))
                self.assertIs(v, value)
                self.assertIs(h, hidden)
            return self.games(), []

        arena = Mock(play=Mock(side_effect=play))
        controls = Mock(runtime_identity=Mock(return_value=self.bun), reference_hash=Mock(return_value='test'))
        model = SimpleNamespace(schema=lambda *_: {},
                                load=lambda *_: (torch.nn.Identity(), dict(metadata=dict(teacher_free=True))))
        with (chdir(Path(__file__).resolve().parents[2]), patch.object(sys, 'path', sys.path.copy()),
              patch.dict(sys.modules, arena=arena, controls=controls, model=model,
                         workers=SimpleNamespace(WorkerPool=nullcontext)),
              patch.object(torch.cuda, 'is_available', return_value=False), patch.object(torch, 'manual_seed'),
              patch.object(torch, 'set_num_threads'), patch.object(torch, 'set_num_interop_threads'),
              patch.object(torch, 'use_deterministic_algorithms'), redirect_stdout(StringIO())):
            args = (field.ROOT, self.weights, 120, field.suite(120)[:1])
            actor.run(*args, smoke=False)
            arena.play.assert_not_called()
            actor.run(*args, smoke=True)
            arena.play.assert_called_once()


if __name__ == '__main__':
    unittest.main()
