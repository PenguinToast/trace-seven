"""E1375 reuses only new development controls and rechecks every publication."""
from dataclasses import replace
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import fork_redraw as r


def games():
    return [SimpleNamespace(families=divmod(i, 12), identities=(i, i), lists=(2*i, 2*i+1),
                            labels=(str(i), str(i+1))) for i in range(144)]


class ReplicationTest(unittest.TestCase):
    def test_ignore_deal_order_but_require_each_physical_pair(self):
        rows = games()
        expected = r.lineup(rows)
        self.assertEqual(expected, r.lineup(list(reversed(rows))))
        rows[1].lists = (10, 11)
        self.assertNotEqual(expected, r.lineup(rows))
        with self.assertRaises(ValueError):
            r.lineup([rows[0], *rows[:-1]])

    def test_reject_cache_or_result_reuse(self):
        a, b = r.GRIDS
        keys = {a: set('0123'), b: set('4567')}
        new = {k: dict(enumerate(v)) for k, v in keys.items()}
        old = {k: {i: x+'old' for i, x in row.items()} for k, row in new.items()}
        r.disjoint(keys, new, old)
        with self.assertRaises(ValueError):
            r.disjoint(dict(keys, **{b: keys[a]}), new, old)
        old[a][0] = new[b][1]
        with self.assertRaises(ValueError):
            r.disjoint(keys, new, old)

    def test_first_control_cache_publishes_only_after_full_validation(self):
        with TemporaryDirectory() as folder:
            app = replace(r.panels.study(traverse=True), root=Path(folder).resolve())
            name = next(iter(r.GRIDS.values()))
            row = dict(games=games())
            target = app.root/name
            calls = []

            def fake(job, points, ref, play, field):
                calls.append(play)
                if play:
                    self.assertNotEqual(field.root, app.root)
                    (field.root/job).mkdir()
                    (field.root/job/'fixture').touch()
                else:
                    self.assertTrue((target/'fixture').exists())
                return {}, {('lane0', 0): row}

            with patch.object(r.panels, 'grid', fake), patch.object(r.redraw, 'cache_files', return_value={}):
                with self.assertRaisesRegex(ValueError, 'lists'):
                    r.cold(app, name, None, 'ref', {}, True)
                self.assertFalse(target.exists())
                for play in (True, True, False):
                    r.cold(app, name, None, 'ref', r.lineup(games()), play)
                self.assertEqual(calls, [True, True, False, False, False])

    def test_each_stage_waits_for_its_own_scorer_milestone(self):
        with TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            grants = [p for p in r.LABELS]
            calls = []

            def gate(stage):
                self.assertEqual(stage, grants[len(calls)])
                return root/stage

            def tick(seconds):
                self.assertEqual(seconds, 30)
                (root/grants[len(calls)]).touch()

            def score(stage, play):
                self.assertTrue(play and (root/stage).is_file())
                calls.append(stage)
                (root/(stage+'.json')).touch()

            with patch.object(r, 'ROOT', root), patch.object(r, 'milestone', gate), \
                    patch.object(r.time, 'sleep', tick), patch.object(r, 'evaluate', score):
                r.follow()
            self.assertEqual(calls, grants)


if __name__ == '__main__':
    unittest.main()
