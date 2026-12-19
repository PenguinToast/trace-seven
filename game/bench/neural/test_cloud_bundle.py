import io
import shutil
import tarfile
import unittest

from cloud_bundle import GAME, LOCAL_BUN, allowed, pack, sources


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
                     '/engine.ts', 'C:\\engine.ts'):
            with self.subTest(name=name):
                self.assertFalse(allowed(name))
                with self.assertRaises(ValueError):
                    pack({name: b'should never be sent'}, io.BytesIO())

    @unittest.skipUnless(LOCAL_BUN.is_file() or shutil.which('bun'), 'Requires the local Bun scanner')
    def test_closure_includes_resumption_audit_and_repair_without_the_snapshot_tree(self):
        files = sources(LOCAL_BUN if LOCAL_BUN.is_file() else 'bun')
        names = set(files)
        for name in ('bench/neural/native.py', 'bench/neural/native_resume.py', 'bench/neural/native_audit.py',
                     'bench/neural/benchmark_prefill.py', 'bench/neural/robust_actor.py', 'bench/neural/turn_memory.py', 'bench/neural/native_schedule.py',
                     'bench/neural/native_forward.py', 'bench/neural/native_cohorts.py', 'bench/neural/resident.py',
                     'bench/neural/board_layout.py', 'bench/neural/latent_fork.py', 'bench/neural/lists_wire.py',
                     'bench/neural/relation_fork.py', 'bench/neural/relations.py',
                     'bench/neural/sim.ts', 'bench/rust/audit.ts', 'bench/rust/policy.ts', 'bench/rust/tensor.ts',
                     'bench/rust/Cargo.toml', 'bench/rust/Cargo.lock', 'bench/rust/preview.json',
                     'bench/rust/compact_titles.json', 'bench/rust/reactions_registry.json', 'engine/reactions.ts', 'engine/eventWindow.ts', 'cardAnimations.ts', 'data/cards.json', 'data/decks.json'):
            self.assertIn(name, names)
            self.assertEqual(files[name], (GAME / name).read_bytes())
        for path in (GAME / 'bench/rust/src').rglob('*.rs'):
            self.assertIn(path.relative_to(GAME).as_posix(), names)
        self.assertTrue(all(allowed(name) for name in files))
        for unused in ('bench/neural/lists_bench.py', 'bench/rust/oracle.ts', 'bench/neural/cloud_bundle.py', 'server.ts', 'engine/playback.ts'):
            self.assertNotIn(unused, names)
