"""Paired synthetic grids for the equal-budget comparison. No policy or game loads."""
from copy import deepcopy
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mixed_grid as report
from mixed_grid import grid
from response_plan import canonical, digest
from test_response_grid import fixture, pin, registration


def panel(name, reverse):
    source, cells = fixture(name, report.EVAL[name]-1, reverse)
    source['through'] = report.ROUNDS
    for entry in source['training'].values():
        entry.update(seed=report.TRAIN[name], workload=report.WORKLOAD[name], updates=report.ROUNDS)
    controls = []
    for i in (0, 1):
        training = dict(source['training']['c1'], second_runner=source['pins']['r2'], replicate=i,
                        schedule_sha256=report.mix.schedule_hash(report.TRAIN[name], i),
                        receipt=pin(f'mixed-receipt-{name}-{i}'))
        controls.append(dict(smoke=False, counts=dict(games=17280), training=training,
                             checkpoint=pin(f'mixed-corp-{name}-{i}')))
    spec = report.spec(source, controls)
    mixed = {}
    for c, r in report.CELLS:
        # M0 equals the parent and M1 gains the first family. This makes the
        # mean halfway between parent and response on every affected opening.
        cell = deepcopy(cells['parent' if c == 'm0' else 'c1', r]['cell'])
        cell['link'] = grid.cross_games.bind(spec, spec['runtime'], c, r, cell['link']['config'])
        mixed[c, r] = dict(cell=cell, sha256=grid.cross_games.identity(cell))
    return (source, cells), (spec, mixed), controls


def write(root, origins):
    manifest = {}
    for name, (spec, records) in origins.items():
        (root/name).mkdir(parents=True, exist_ok=True)
        pins = {}
        for pair, record in records.items():
            label = '-vs-'.join(pair)
            raw = canonical(record)
            (root/name/(label+'.json')).write_bytes(raw)
            pins[label] = digest(raw)
        manifest[name] = dict(spec=spec, cells=pins)
    data = canonical(manifest)
    (root/'grid.json').write_bytes(data)
    return digest(data)


class MixedGrid(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.original, cls.mixed, cls.verified = {}, {}, {}
        for name in ('a0', 'b1'):
            cls.original[name], cls.mixed[name], cls.verified[name] = panel(name, name == 'b1')

    def setUp(self):
        rows = [registration(i) for i in range(144)]
        keys = sorted((tuple(x[:-2] for x in labels), (ids, lists)) for labels, ids, lists in rows)
        self.enterContext(patch.object(grid, 'ORDER', grid.support.digest(rows)))
        self.enterContext(patch.object(grid.support, 'GRID', grid.support.digest(keys)))
        self.enterContext(patch.object(grid, 'DRAWS', 128))

    def test_specialization_is_separate_from_equal_exposure_and_held_transfer(self):
        wins = np.zeros((5, 3, 144), dtype=np.int8)
        wins[1, 0] = wins[2, 1] = 1
        wins[3, :] = 1
        wins[4, 2] = 1
        expected = dict(target_vs_mixed=.5, cross_vs_mixed=-.5, r1_r2_vs_mixed=0.,
                        r3_vs_mixed=-1., all_vs_mixed=-1/3, mixed_r1_r2_vs_parent=.5, mixed_r3_vs_parent=1.)
        result = report.effects(wins)
        self.assertEqual(set(result), set(expected))
        for name, value in expected.items():
            np.testing.assert_equal(result[name], value)
            np.testing.assert_equal(report.effects(1-wins)[name], -value)
            np.testing.assert_equal(report.effects(wins[[0, 1, 2, 4, 3]])[name], value)
        np.testing.assert_equal(grid.effects(wins[:3])['target_specific'], 1.)

    def test_unchanged_original_screen_common_draws_and_origin_cancellation(self):
        scored = report.score(self.original, self.mixed)
        json.dumps(scored, allow_nan=False)
        self.assertEqual(scored['original'], grid.score(self.original))
        self.assertEqual((scored['new_games'], scored['physical_games']), (1728, 4320))
        self.assertEqual(scored['training_games_per_arm'], 69120)
        first = scored['origins']['a0']
        self.assertEqual(first['corp_wins'], [[0]*3, [12]*3, [12]*3, [0]*3, [12]*3])
        for row in first['effects'].values():
            self.assertAlmostEqual(row['pp'], 100/24)
            self.assertEqual(row['leave_one_family_pp']['dev-corp-1'], 0.)
            self.assertGreater(row['crossed95_pp'][1], row['crossed95_pp'][0])
        for row in scored['pooled'].values():
            self.assertEqual(row['paired95_pp'], [0., 0.])
            self.assertEqual(row['crossed95_pp'], [0., 0.])

    def test_admission_rejects_partial_runs_identity_changes_and_exposed_r3(self):
        source = self.original['a0'][0]
        verified = self.verified['a0']
        with self.assertRaises(ValueError):
            report.spec(source, verified[::-1])
        for row, edit in ((verified[0], dict(smoke=True)), (verified[1]['counts'], dict(games=17279)),
                          (verified[0], dict(checkpoint=source['pins']['r3'])),
                          (verified[1]['training'], dict(receipt=source['training']['c1']['receipt']))):
            with patch.dict(row, edit), self.assertRaises(ValueError):
                report.spec(source, verified)
        for edit in (dict(teacher_free=False), dict(replicate=False), dict(runner=source['pins']['r3']),
                     dict(second_runner=source['pins']['r3']), dict(seed=99), dict(updates=39),
                     dict(schedule_sha256=pin('other mask')), dict(workload=pin('other matches'))):
            with self.subTest(edit=edit), patch.dict(verified[0]['training'], edit), self.assertRaises(ValueError):
                report.spec(source, verified)

    def test_mixed_candidates_must_share_evaluator_and_authenticated_order(self):
        first, records = self.mixed['a0']
        second = self.mixed['b1'][0]
        self.assertIsNot(first['runtime'], self.original['a0'][0]['runtime'])
        for obj, change in ((first, dict(deals='confirm')), (first, dict(temperature=1.)),
                            (first['runtime'], dict(threads=2)),
                            (second['pins'], dict(m0=first['pins']['m1'])),
                            (second['training']['m0'], dict(receipt=first['training']['m0']['receipt']))):
            with patch.dict(obj, change), self.assertRaises(ValueError):
                report.score(self.original, self.mixed)
        record = deepcopy(records['m0', 'r3'])
        cell = record['cell']
        cell['games'][1]['lists'] = cell['games'][0]['lists']
        record['sha256'] = grid.cross_games.identity(cell)
        with patch.dict(records, {('m0', 'r3'): record}), self.assertRaisesRegex(ValueError, 'physical'):
            report.score(self.original, self.mixed)
        with patch.dict(first['pins'], r3=pin('other holdout')), \
                patch.dict(self.original['a0'][0]['pins'], r3=first['pins']['r3']), self.assertRaisesRegex(ValueError, 'R3'):
            report.score(self.original, self.mixed)

    def test_both_manifest_pins_every_file_and_original_control_seal_are_required(self):
        with TemporaryDirectory() as folder:
            fixed = Path(folder).resolve()/'response'
            added = fixed.with_name('mixed')
            left, right = write(fixed, self.original), write(added, self.mixed)
            controls = {}
            for name, (spec, cells) in self.original.items():
                baseline = deepcopy(spec)
                del baseline['training'], baseline['pins']['c1'], baseline['pins']['c2']
                hashes = {'parent-vs-'+r: digest(canonical(cells['parent', r])) for r in grid.RUNNERS}
                controls[name] = dict(spec=baseline, cells=hashes)
            with self.assertRaisesRegex(ValueError, 'original controls'):
                report.report(fixed, left, added, right)
            with patch.object(report, 'CONTROLS', digest(canonical(controls))):
                result = report.report(fixed, left, added, right)
                self.assertEqual(result['original']['manifest_sha256'], left)
                self.assertEqual(result['manifest_sha256'], right)
                for a, b in ((left, pin('wrong')), (pin('wrong'), right)):
                    with self.assertRaisesRegex(ValueError, 'grid.json'):
                        report.report(fixed, a, added, b)
                for path in (fixed/'a0/c2-vs-r1.json', added/'b1/m0-vs-r3.json'):
                    original = path.read_bytes()
                    path.write_bytes(original+b' ')
                    with self.assertRaisesRegex(ValueError, path.name):
                        report.report(fixed, left, added, right)
                    path.write_bytes(original)


if __name__ == '__main__':
    unittest.main()
