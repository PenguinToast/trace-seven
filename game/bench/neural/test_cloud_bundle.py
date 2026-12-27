import io
from pathlib import Path
import tarfile
import tempfile
import unittest

from unittest.mock import patch

from cloud_bundle import allowed, check_referee, pack, sources


class CloudBundleTests(unittest.TestCase):
    def test_identical_source_bytes_ignore_local_order_and_archive_metadata(self):
        files = {'engine.ts': b'entry', 'bench/neural/native.py': b'trainer', 'data/cards.json': b'[]'}
        a, b = io.BytesIO(), io.BytesIO()
        pack(files, a)
        pack(dict(reversed(files.items())), b)
        self.assertEqual(a.getvalue(), b.getvalue())
        with tarfile.open(fileobj=io.BytesIO(a.getvalue()), mode='r:gz') as archive:
            self.assertEqual(archive.getnames(), sorted(files))
            for member in archive:
                self.assertTrue(member.isreg())
                self.assertEqual((member.mode, member.uid, member.gid, member.mtime), (0o644, 0, 0, 0))
                self.assertEqual(archive.extractfile(member).read(), files[member.name])

    def test_reject_controller_user_data_backend_and_escape_paths(self):
        for name in ('server.ts', 'ui/board.ts', 'server/main.ts', 'bench/neural/cloud_bundle.py',
                     'bench/neural/checkpoint_archive.py', 'bench/neural/cloud_controller.py',
                     '.env', '.git/config', '.neural/example.pt', 'data/private.json', 'engine/.env',
                     'bench/neural/../../server.ts', 'bench/rust/target/release/trace7-sim',
                     'rust/entropy/src/keys.rs', 'rust/entropy/src/ffi.rs', 'rust/server/Cargo.toml',
                     '/engine.ts', 'C:\\engine.ts'):
            with self.subTest(name=name):
                self.assertFalse(allowed(name))
                with self.assertRaises(ValueError):
                    pack({name: b'should never be sent'}, io.BytesIO())

    def test_retired_simulator_stops_bundle_before_scanning_or_launching(self):
        with patch('cloud_bundle.subprocess.Popen') as launch:
            with self.assertRaisesRegex(RuntimeError, 'retired TypeScript simulator.*fc21b43f7'):
                sources('bun')
            launch.assert_not_called()

    def test_existing_experiment_needs_its_own_referee_before_rental(self):
        scripts = {'bench/neural/sim.ts': b'simulator', 'bench/rust/policy.ts': b'policy',
                   'bench/rust/audit.ts': b'referee'}
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'source.tar.gz'
            for name in scripts:
                with path.open('wb') as out:
                    pack({**scripts, name: b''}, out)
                with self.assertRaisesRegex(ValueError, 'Incomplete archived referee'):
                    check_referee(path)
            with path.open('wb') as out:
                pack(scripts, out)
            check_referee(path)
