"""Guard E802's development grid, held-out rival and read-only contrasts."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import anchor_panels as study


class Panels(unittest.TestCase):
    def setUp(self):
        self.points = {name: study.Point(name, {arm: Path(name)/arm for arm in 'ab'},
                                         {arm: f'{name}:{arm}' for arm in 'ab'})
                       for name in study.STAGES}
        self.fields = {arm: dict(pool='dev', deals=study.Grid.deals(arm),
                                 checkpoint='original', controls={x: arm+x for x in study.panels.FINAL})
                       for arm in 'ab'}

    def test_cannot_reuse_endpoint_in_other_group_or_as_evaluation_opponent(self):
        def expected(path):
            return self.points[path.parent.name].hashes[path.name]
        with patch.object(study.panels.training, 'digest', side_effect=expected):
            study.verify(self.points)
            for copy in (study.panels.PAST_SHA, self.points['control'].hashes['a']):
                self.points['anchor'].hashes['b'] = copy
                with self.assertRaisesRegex(ValueError, 'repeated endpoint'):
                    study.verify(self.points)

    def test_dry_run_uses_one_cached_development_field_for_each_arm(self):
        planned = {k: self.points[k] for k in ('control', 'parent')}
        with (patch.object(study, 'setup', return_value=(planned, {}, self.fields)) as setup,
              patch.object(study.panels, 'evaluate') as play):
            commands = study.report(check=True)['commands']
            setup.assert_called_once_with(anchor=False, launch=True)
            play.assert_not_called()
        for i, arm in enumerate('ab'):
            control, parent = (commands[name][i] for name in ('control', 'parent'))
            self.assertEqual(control[control.index('--past'):], parent[parent.index('--past'):])
            self.assertEqual(control[control.index('--deals')+1], f'seat-e638-{arm}-dev')
            self.assertEqual(Path(control[control.index('--control-cache')+1]),
                             study.Grid.cache(arm).resolve())
            self.assertNotEqual(control[3], parent[3])

    def test_final_report_pairs_identical_games_and_rejects_changed_receipts(self):
        games = {point.panel(a): [name, a] for name, point in self.points.items() for a in 'ab'}
        changed = {}

        def match(folder, original):
            name, arm = games[folder]
            self.assertEqual(original, study.Grid.panel(arm))
            ref = self.fields[arm]
            spec = dict(ref, checkpoint=self.points[name].hashes[arm])
            if name == 'anchor' and arm == 'b':
                spec.update(changed)
            return 'checkpoint', spec, ref, games[folder], []

        def compare(rows, before, after):
            for role in (before, after):
                for a in 'ab':
                    self.assertIs(rows[role][a], games[self.points[role].panel(a)])
            return before, after

        with (patch.object(study, 'setup', return_value=(self.points, {}, self.fields)),
              patch.object(study.panels, 'evaluate') as play,
              patch.object(study.panels.training, 'matched_panels', side_effect=match) as read,
              patch.object(study, 'seconds', return_value=1.),
              patch.object(study, 'compare', side_effect=compare)):
            saved = study.report()
            self.assertEqual(read.call_count, 6)
            self.assertEqual(saved['parent_to_anchor'], ('parent', 'anchor'))
            self.assertEqual(saved['control_to_anchor'], ('control', 'anchor'))
            for field in ('checkpoint', 'controls', 'pool', 'deals'):
                changed = {field: 'other'}
                with self.subTest(field=field), self.assertRaisesRegex(ValueError, 'mismatched field'):
                    study.report()
            play.assert_not_called()


if __name__ == '__main__':
    unittest.main()
