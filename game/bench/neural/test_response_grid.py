"""E1187. Controlled binary grids for signs, paired uncertainty and admission."""
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import response_grid as grid


def pin(text):
    return sha256(text.encode()).hexdigest()


def registration(i):
    a, b = divmod(i, 12)
    labels = [f'dev-corp-{a+1}-a', f'dev-runner-{b+1}-b']
    return labels, (f'corp-{a}', f'runner-{b}'), [pin(label)[:16] for label in labels]


def fixture(name='a0', seed=1700, reverse=False):
    """Synthetic identities and openings. Tests supply independent grid pins."""
    pins = {k: pin(k if k in ('r1', 'r2') else k+name) for k in grid.CORPS+grid.RUNNERS}
    pins['r3'] = pin('parent'+('b1' if name == 'a0' else 'a0'))
    training = {c: dict(parent=pins['parent'], runner=pins[r], teacher_free=True, updates=24,
                        seed=seed, receipt=pin('receipt'+c+name), workload=pin('course'+name))
                for c, r in zip(('c1', 'c2'), ('r1', 'r2'))}
    runtime = dict(torch='test', threads=1, bun=dict(version='1.4.4', sha256=grid.support.BUN))
    spec = dict(pins=pins, training=training, runtime=runtime, study=pin('study'), reference=pin('engine'),
                actor=grid.player_id(), games=144, through=24, seed=seed+1, temperature=.6,
                deals=f'response-e1187-{name}-dev')
    cfg = dict(pool='dev', seed=spec['deals'], parallel=144, maxSteps=24000, workers=4,
               runtime='bun', version=2, headless=True, manual=True, binary=True,
               temperature=1., deterministic=True, groups=1)
    records = {}
    for c, r in grid.CELLS:
        games = []
        for i in range(144):
            labels, (corp, runner), lists = registration(i)
            # All six non-parent matchups improve in family one. The
            # paired contrast for the reversed origin is exactly negative.
            won = (i < 12 and c != 'parent') != reverse
            games.append(dict(i=i, winner='corp' if won else 'runner', steps=123, reason='points',
                              schedule=labels, corp=corp, runner=runner, lists=lists))
        link = grid.cross_games.bind(spec, runtime, c, r, cfg)
        cell = dict(games=games, seconds=1., link=link)
        records[c, r] = dict(cell=cell, sha256=grid.cross_games.identity(cell))
    return spec, records


class Response(unittest.TestCase):
    def setUp(self):
        rows = [registration(i) for i in range(144)]
        keys = sorted((tuple(x[:-2] for x in labels), (ids, lists)) for labels, ids, lists in rows)
        for target, key, value in [(grid, 'ORDER', grid.support.digest(rows)),
                                   (grid.support, 'GRID', grid.support.digest(keys)), (grid, 'DRAWS', 128)]:
            override = patch.object(target, key, value)
            override.start()
            self.addCleanup(override.stop)

    def test_target_specialization_and_holdout_have_independent_signs(self):
        wins = np.zeros((3, 3, 144), dtype=np.int8)
        wins[1, 0] = wins[2, 1] = 1
        wins[0, 1] = wins[0, 2] = wins[2, 2] = 1
        actual = grid.effects(wins)
        expected = dict(target_specific=1., target_vs_parent=.5, cross_vs_parent=-.5, r3_vs_parent=-.5)
        for key, value in expected.items():
            np.testing.assert_equal(actual[key], value)
            np.testing.assert_equal(grid.effects(1-wins)[key], -value)
        swapped = grid.effects(wins[[0, 2, 1]])
        np.testing.assert_equal(swapped['target_specific'], -1.)
        np.testing.assert_equal(swapped['r3_vs_parent'], -.5)

    def test_specialization_alone_cannot_qualify_an_opponent(self):
        effects = dict(target_specific=dict(pp=20.), cross_vs_parent=dict(pp=1.), r3_vs_parent=dict(pp=2.))
        pooled = dict(r3_vs_parent=dict(paired95_pp=[.1, 4.]))
        arms = {'a0': dict(effects=effects)}
        self.assertFalse(grid.sparring_screen(arms, pooled))
        arms['b1'] = dict(effects={**effects, 'cross_vs_parent': dict(pp=0.)})
        self.assertFalse(grid.sparring_screen(arms, pooled))
        arms['b1']['effects']['cross_vs_parent']['pp'] = 1.
        self.assertTrue(grid.sparring_screen(arms, pooled))
        pooled['r3_vs_parent']['paired95_pp'][0] = 0.
        self.assertFalse(grid.sparring_screen(arms, pooled))

    def test_repeated_parent_and_origins_stay_paired(self):
        result = grid.score({'a0': fixture(), 'b1': fixture('b1', 1800, True)})
        json.dumps(result, allow_nan=False)
        self.assertEqual(result['physical_games'], 2592)
        first = result['origins']['a0']
        self.assertEqual(first['corp_wins'], [[0]*3, [12]*3, [12]*3])
        held = first['effects']['r3_vs_parent']
        self.assertAlmostEqual(held['pp'], 100/12)
        self.assertEqual(held['leave_one_family_pp']['dev-corp-1'], 0.)
        self.assertAlmostEqual(held['leave_one_family_pp']['dev-runner-4'], 100/12)
        self.assertGreater(held['paired95_pp'][1], held['paired95_pp'][0])
        for effect in result['pooled'].values():
            self.assertEqual(effect['paired95_pp'], [0., 0.])
            self.assertEqual(effect['crossed95_pp'], [0., 0.])

    def test_training_binding_and_role_separation(self):
        spec, records = fixture()
        fork, pins = spec['training']['c2'], spec['pins']
        for edit in (dict(runner=pins['r3']), dict(teacher_free=False), dict(seed=999),
                     dict(updates=25), dict(parent=pins['c1']), dict(workload=pin('other')),
                     dict(receipt=spec['training']['c1']['receipt'])):
            with self.subTest(edit=edit), patch.dict(fork, edit), self.assertRaises(ValueError):
                grid.score({'a0': (spec, records)})
        with patch.dict(pins, r3=pins['r1']), self.assertRaisesRegex(ValueError, 'repeated'):
            grid.score({'a0': (spec, records)})
        with self.assertRaisesRegex(ValueError, 'seed'):
            grid.score({'a0': (spec, records), 'b1': fixture('b1')})
        second, cells = fixture('b1', 1800)
        with patch.dict(second['pins'], r3=pins['c1']), self.assertRaisesRegex(ValueError, 'held Runner'):
            grid.score({'a0': (spec, records), 'b1': (second, cells)})

    def test_rehashed_wrong_deal_registration_or_confirmation_rejected(self):
        spec, records = fixture()
        record = records['parent', 'r1']
        cell = record['cell']
        last, first = cell['games'][-1], cell['games'][0]
        for obj, change in [(last, dict(schedule=first['schedule'])), (last, dict(lists=first['lists'])),
                            (last, dict(i=0)), (last, dict(winner=None)), (last, dict(step_cap=True)),
                            (cell['link']['config'], dict(pool='confirm')),
                            (cell['link']['config'], dict(seed='other-dev')),
                            (cell['link'], dict(weights=[spec['pins']['c1'], spec['pins']['r1']]))]:
            with self.subTest(change=change), patch.dict(obj, change), self.assertRaises(ValueError):
                record['sha256'] = grid.cross_games.identity(cell)
                grid.score({'a0': (spec, records)})
        del records['c2', 'r3']
        with self.assertRaisesRegex(ValueError, 'Incomplete'):
            grid.score({'a0': (spec, records)})

    def test_manifest_authenticates_every_cell_file(self):
        spec, records = fixture()
        with TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            (root/'a0').mkdir()
            pins = {}
            for (c, r), row in records.items():
                key = f'{c}-vs-{r}'
                data = json.dumps(row).encode()
                (root/'a0'/(key+'.json')).write_bytes(data)
                pins[key] = sha256(data).hexdigest()
            raw = json.dumps({'a0': dict(spec=spec, cells=pins)}).encode()
            (root/'grid.json').write_bytes(raw)
            digest = sha256(raw).hexdigest()
            self.assertEqual(grid.report(root, digest)['physical_games'], 1296)
            with self.assertRaisesRegex(ValueError, 'grid.json'):
                grid.report(root, '0'*64)
            (root/'a0/c2-vs-r3.json').write_bytes(b'{}')
            with self.assertRaisesRegex(ValueError, 'c2-vs-r3'):
                grid.report(root, digest)


if __name__ == '__main__':
    unittest.main()
