"""Only unused Cargo-generated simulator files may be pruned."""
import os
from pathlib import Path
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import prune_builds as builds


class DebugCaches(unittest.TestCase):
    def setUp(self):
        temp = self.enterContext(tempfile.TemporaryDirectory())
        self.root = Path(temp).resolve() / '.neural'
        self.root.mkdir()
        self.future = time.time() + 7200

    def profile(self, name):
        target = self.root / name / 'target'
        target.mkdir(parents=True)
        (target / 'CACHEDIR.TAG').write_bytes(builds.TAG)
        (target / '.rustc_info.json').write_text('{}')
        for path in ['debug/.fingerprint/trace7-sim-a/dep-test', 'debug/deps/test.rlib',
                     'debug/incremental/test/a.o', 'debug/.cargo-lock', 'debug/trace7_sim.pdb',
                     'debug/trace7-sim.exe', 'debug/libtrace7_sim.rlib', 'release/trace7-sim.exe']:
            f = target / path
            f.parent.mkdir(parents=True, exist_ok=True)
            f.write_bytes(b'test')
        return target

    def run_prune(self, apply=True):
        with patch.object(builds.time, 'time', return_value=self.future):
            return builds.prune(self.root, 1, apply)

    def test_keeps_pinned_builds_and_clears_only_debug_cache(self):
        self.profile('cloud-rate')
        root = self.profile('study')
        self.assertEqual(self.run_prune(False)['logical_bytes'], 20)
        self.assertTrue((root / 'debug/deps/test.rlib').exists())
        self.assertEqual(self.run_prune()['profiles'], 1)
        self.assertTrue((self.root / 'cloud-rate/target/debug/deps/test.rlib').exists())
        for path in ['debug/trace7-sim.exe', 'release/trace7-sim.exe', 'debug/.cargo-lock']:
            self.assertEqual((root / path).read_bytes(), b'test')
        self.assertFalse((root / 'debug/incremental/test/a.o').exists())
        self.assertEqual(self.run_prune()['profiles'], 0)

    def test_new_or_unrecognized_files_protect_the_whole_profile(self):
        (self.profile('data') / 'debug/deps/unexpected.pt').write_bytes(b'weights')
        (self.profile('source') / 'CACHEDIR.TAG').write_bytes(b'unknown')
        new = self.profile('busy') / 'debug/incremental/test/a.o'
        os.utime(new, (self.future, self.future))
        self.assertEqual(self.run_prune()['profiles'], 0)
        self.assertEqual(len(list(self.root.rglob('test.rlib'))), 3)
