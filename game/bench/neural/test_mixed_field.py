"""Offline mixed field admission and publication with synthetic learner receipts."""
from io import BytesIO
import json
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mixed_field as field
from mixed_field import controls, grid, mixed_restore, plan, single
from response_plan import ACTIVE, ROUNDS, canonical, digest
from test_mixed_grid import panel, pin, registration, write


class MixedField(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.attempt = root/'deployment'/'attempt'
        self.attempt.mkdir(parents=True)
        self.enterContext(patch.object(plan, 'TARGET', self.attempt.parent))
        self.enterContext(patch.object(field, 'ROOT', root/'mixed'))
        self.enterContext(patch.object(controls, 'ROOT', root/'original'))
        self.enterContext(patch.object(controls, 'reference', return_value=root))
        rows = [registration(i) for i in range(144)]
        keys = sorted((tuple(x[:-2] for x in labels), (ids, lists)) for labels, ids, lists in rows)
        self.enterContext(patch.object(single, 'ORDER', single.support.digest(rows)))
        self.enterContext(patch.object(single.support, 'GRID', single.support.digest(keys)))
        self.enterContext(patch.object(single, 'DRAWS', 128))

        original, self.mixed, verified, baseline = {}, {}, {}, {}
        for name in ACTIVE:
            original[name], self.mixed[name], verified[name] = panel(name, name == 'b1')
            spec, cells = original[name]
            pins = {'parent-vs-'+r: digest(canonical(cells['parent', r])) for r in single.RUNNERS}
            baseline[name] = dict(spec=grid._shared(spec), cells=pins)
        self.original = write(controls.ROOT, original)
        controls.fixed_file(controls.ROOT/'controls.json', baseline)
        self.enterContext(patch.object(grid, 'CONTROLS', digest(canonical(baseline))))
        self.inputs = self.enterContext(patch.object(controls, 'inputs', side_effect=lambda k: baseline[k]['spec']))

        actors = dict(a0='parenta0', a1='r1', b0='r2', b1='parentb1')
        self.enterContext(patch.object(field, 'parents', return_value={
            k: dict(checkpoint=pin(v)) for k, v in actors.items()}))
        with tarfile.open(plan.TARGET/'inputs.tar.gz', 'w:gz', format=tarfile.GNU_FORMAT) as package:
            for key, data in [('bun', b'unused'), *((plan.STUDY+k+'.pt', v.encode()) for k, v in actors.items())]:
                item = tarfile.TarInfo(key)
                item.mode, item.size = (0o700 if key == 'bun' else 0o600), len(data)
                package.addfile(item, BytesIO(data))

        self.receipt = dict(plan=plan.LAUNCH, controls=grid.CONTROLS, games=69120, learners={})
        recovered = {}
        for job, (origin, replica) in mixed_restore.PAIRS.items():
            (self.attempt/(job+'.tar.gz')).write_bytes(job.encode())
            recovered[job] = dict(verified[origin][replica], name=job, count=40, terminal=True,
                                  marker_sha256=pin(job+'marker'))
            self.receipt['learners'][job] = dict(recovered[job], archive=pin(job))

        def restore(archive, inputs, name, count, kind, destination):
            self.assertEqual((archive.name, inputs, count, kind),
                             (name+'.tar.gz', plan.TARGET/'inputs.tar.gz', ROUNDS, 'complete'))
            origin, replica = mixed_restore.PAIRS[name]
            destination.mkdir()
            (destination/'0039.pt').write_bytes(f'mixed-corp-{origin}-{replica}'.encode())
            return recovered[name]
        self.restore = self.enterContext(patch.object(mixed_restore, 'restore', side_effect=restore))

        def play(folder, weights, source, through, pairs):
            self.assertEqual((folder.parent, source, through, pairs), (field.ROOT, root, ROUNDS, grid.CELLS))
            spec, records = self.mixed[folder.name]
            self.assertEqual(json.loads((folder/'inputs-40.json').read_bytes()), dict(spec=spec))
            for key in spec['pins'].values():
                self.assertEqual(digest((weights/(key+'.pt')).read_bytes()), key)
            for pair in pairs:
                controls.fixed_file(folder/('-vs-'.join(pair)+'.json'), records[pair])
        self.play = self.enterContext(patch.object(controls, 'play', side_effect=play))

    def run_grid(self):
        (self.attempt/'mixed.verified.json').write_bytes(canonical(self.receipt))
        return field.from_archive(self.attempt, self.original)

    def test_reverse_worker_order_maps_to_m0_then_m1_and_preserves_original(self):
        result = self.run_grid()
        self.assertEqual(result['original']['manifest_sha256'], self.original)
        self.assertEqual((result['physical_games'], result['new_games']), (4320, 1728))
        self.assertEqual(self.restore.call_count, 4)
        self.assertEqual(self.play.call_count, 2)
        self.assertEqual(digest((field.ROOT/'grid.json').read_bytes()), result['manifest_sha256'])
        self.assertFalse(list(field.ROOT.rglob('*.pt')))
        self.assertEqual(self.run_grid(), result)
        self.assertFalse(list(controls.ROOT.rglob('m?-vs-*.json')))

    def test_reject_partial_swapped_or_unverified_learner_before_any_games(self):
        row = self.receipt['learners']['mixed-b1-1']
        for edit in (dict(terminal=False), dict(count=39), dict(archive=pin('different')),
                     dict(name='mixed-b1-0'), dict(checkpoint=pin('different')), dict(marker_sha256=pin('changed'))):
            with self.subTest(edit=edit), patch.dict(row, edit), self.assertRaises(ValueError):
                self.run_grid()
        self.play.assert_not_called()
        self.assertFalse((field.ROOT/'grid.json').exists())
        self.assertFalse(list(field.ROOT.rglob('*.pt')))

    def test_reject_control_and_actor_changes_before_restoring(self):
        self.inputs.side_effect = lambda name: dict(grid._shared(self.mixed[name][0]), temperature=.3)
        with self.assertRaisesRegex(ValueError, 'evaluator'):
            self.run_grid()
        with patch.object(grid, 'CONTROLS', pin('wrong')), self.assertRaisesRegex(ValueError, 'controls'):
            self.run_grid()
        self.restore.assert_not_called()
        self.play.assert_not_called()
