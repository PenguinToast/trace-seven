"""Never launch the CPU scorer from an unverified freeze or a single learner pair."""
from pathlib import Path
import sys
import unittest
from tempfile import TemporaryDirectory
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_panels as panels
from circuit_panels import ready


class Scoring(unittest.TestCase):
    def test_milestone_requires_both_pairs_and_even_learner_count(self):
        partial = ['circuit-a backed up 1 240 hash 1', 'circuit-b backed up 1 239 hash 2']
        self.assertTrue(ready(partial, 0))
        self.assertFalse(ready(partial, 120))
        self.assertFalse(ready(partial+['frozen circuit-b 2 300 bytes 5'], 120))
        self.assertFalse(ready(partial+['circuit-b backed up 2 250'], 120))
        self.assertTrue(ready(partial+['circuit-b backed up 2 250 hash 6'], 120))
        final = ['circuit-a completed 3 480 hash 8', 'circuit-b completed 4 480 hash 9']
        self.assertTrue(ready(final, 240))
        with self.assertRaises(RuntimeError):
            ready(partial+['worker exit circuit-a 1 22'], 120)

    def test_recovered_publication_supersedes_failed_worker(self):
        lines = ['worker exit circuit-a 1 22', 'circuit-b completed 1 480 abc 23']
        self.assertTrue(ready(lines+['circuit-a completed 4 0 def 25'], 240))
        old = ['circuit-a backed up 1 260 abc 21']
        self.assertFalse(ready(old+lines+['circuit-a backed up 2 238 def 25'], 120))

    def test_midpoint_keeps_exact_verified_generations_during_replacement(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            a, b = [root/(k+'.tar.gz') for k in panels.SEEDS]
            a.write_bytes(b'first')
            b.write_bytes(b'second')
            journal = root/'campaign.log'
            journal.write_text(f'circuit-a backed up 3 242 {panels.digest(a)} 45\n'
                               f'circuit-b completed 4 480 {panels.digest(b)} 46\n')
            with patch.object(panels, 'FIELD', root):
                with panels.generations(root, 120) as frozen:
                    a.write_bytes(b'replacement')
                    self.assertEqual((frozen/a.name).read_bytes(), b'first')
                    self.assertEqual((frozen/b.name).read_bytes(), b'second')
                self.assertFalse(frozen.exists())
                with patch('time.sleep'), self.assertRaisesRegex(ValueError, 'Unpublished'):
                    with panels.generations(root, 120):
                        self.fail('unreceipted replacement')


    def test_zero_new_markers_only_authenticate_a_complete_matching_generation(self):
        import published_window as windows
        from types import SimpleNamespace
        with TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            path = root/'circuit-a.tar.gz'
            path.write_bytes(b'committed')
            checksum = panels.digest(path)
            journal = root/'campaign.log'
            for terminal, sha, accepted in [(True, checksum, True), (False, checksum, False),
                                            (True, '0'*64, False)]:
                manifest = dict(terminal=terminal, count=480 if terminal else 250)
                verb = 'completed' if terminal else 'backed up'
                journal.write_text(f'circuit-a {verb} 3 0 {sha} 102\n')
                data = {'window.json': windows.window_archive.encode(manifest)}
                validator = SimpleNamespace(validate=lambda *_: manifest)
                with patch.object(windows, 'window_validator', return_value=validator), \
                        patch.object(windows.heads, 'read_archive', return_value=(data, {})):
                    if accepted:
                        self.assertEqual(windows.read(root, dict(name='circuit-a')), (data, manifest, sha))
                    else:
                        with self.assertRaisesRegex(ValueError, 'Unpublished'):
                            windows.read(root, dict(name='circuit-a'))


if __name__ == '__main__':
    unittest.main()
