"""Keep the original four scores and never silently replace an incomplete grid."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fork_panels as f


class PanelTest(unittest.TestCase):
    def test_own_midpoint_and_endpoint_against_corresponding_original(self):
        for wave in (0, 1):
            for job in f.fork_receipt.ORDER:
                original = SimpleNamespace(root=Path('original'))
                field = SimpleNamespace(root=Path(str(wave)))
                points = {(job, lane, age): (Path(str(age)), lane+str(age))
                          for age in f.panels.AGES for lane in f.LANES}
                starts = {(lane, 0): dict(sha=lane+'0') for lane in f.LANES}
                cache = {'previous': b'fixed'}
                controls = {'hard': 'control'}
                matches = []

                def play(_, name, folder, point, files, allow, check):
                    self.assertIs(files, cache)
                    self.assertEqual(name, job)
                    self.assertTrue(allow)
                    return check(folder)

                def verify(folder, baseline, sha, expected):
                    self.assertIs(expected, controls)
                    lane, age = folder.name.split('-')
                    self.assertEqual(folder.parent, field.root/job)
                    self.assertEqual(baseline, original.root/job/(lane+'-0'))
                    self.assertEqual(sha, lane+age)
                    matches.append((lane, int(age)))
                    return dict(sha=sha, seconds=1.)

                with patch.object(f.redraw, 'warm_panel', play), patch.object(f, 'candidate', verify):
                    rows = f.grid(wave, job, original, field, dict(controls={job: controls}),
                                  points, True, (starts, cache))
                self.assertEqual(matches, [(lane, age) for age in (120, 240) for lane in f.LANES])
                self.assertEqual(len(rows), 6)

    def test_resume_reads_completed_panel_without_replay(self):
        with TemporaryDirectory() as tmp:
            path, panel = Path(tmp)/'net', Path(tmp)/'panel'
            path.write_bytes(b'checkpoint')
            panel.mkdir()
            point = (path, f.digest(path))
            with patch.object(f.redraw.subprocess, 'run', side_effect=AssertionError('replayed')):
                self.assertEqual(f.redraw.warm_panel(None, 'job', panel, point, {}, True, str), str(panel))
                path.write_bytes(b'changed')
                with self.assertRaisesRegex(ValueError, 'Changed checkpoint'):
                    f.redraw.warm_panel(None, 'job', panel, point, {}, True, str)

    def test_only_retry_publication_races(self):
        with patch.object(f.time, 'sleep') as wait, patch.object(f.fork_progress, 'report') as read:
            read.side_effect = [ValueError('Unpublished snapshot'), dict(matched=list(range(4)))]
            f.check_first(1)
            wait.assert_called_once_with(5)
            read.side_effect = ValueError('Unmatched first training games')
            with self.assertRaisesRegex(ValueError, 'Unmatched'):
                f.check_first(0)
            self.assertEqual(read.call_count, 3)


if __name__ == '__main__':
    unittest.main()
