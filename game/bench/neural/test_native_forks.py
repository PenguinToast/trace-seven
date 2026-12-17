"""A learning fork can change its optimizer only after the common first rollout."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from native_trial import check_prefix


class ForkTests(unittest.TestCase):
    def test_different_updates_require_identical_first_behavior_and_repaired_actions(self):
        with TemporaryDirectory() as tmp:
            a, b = [Path(tmp) / name for name in ('control', 'fork')]
            row = dict(iteration=0, rollout_sha256='accepted', behavior_sha256='policy',
                       teacher_free=True, decisions=5)
            for folder in (a, b):
                folder.mkdir()
                (folder / '0000.json').write_text('{}')
                (folder / '0000.choices.json').write_text('[[0,0]]')
                (folder / '0000.audit.json').write_text(json.dumps(dict(checked=[1], replayed=[0], disputed=[])))
                (folder / '0000.pt').write_text(folder.name)
                folder.with_suffix('.log').write_text(json.dumps(row))
            check_prefix(a, b, 1, identical_updates=False)
            with self.assertRaisesRegex(ValueError, 'checkpoint or optimizer'):
                check_prefix(a, b, 1, identical_updates=True)
            with self.assertRaisesRegex(ValueError, 'Rollout or PPO input mismatch'):
                check_prefix(a, b, 2, identical_updates=False)
            b.with_suffix('.log').write_text(json.dumps(dict(row, behavior_sha256='wrong')))
            with self.assertRaisesRegex(ValueError, 'Rollout or PPO input mismatch'):
                check_prefix(a, b, 1, identical_updates=False)
            b.with_suffix('.log').write_text(json.dumps(row))
            (b / '0000.choices.json').write_text('[[0,1]]')
            with self.assertRaisesRegex(ValueError, 'Different schedules or decisions'):
                check_prefix(a, b, 1, identical_updates=False)
