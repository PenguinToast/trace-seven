from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import source_assets as assets


ART = "game/public/heist-art/night.webp"
OTHER = "game/public/heist-art/day.webp"


class Sources(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.cache = self.root / "cache"
        cache = patch.object(assets, "CACHE", self.cache)
        cache.start()
        self.addCleanup(cache.stop)
        self.repo = self.root / "one"
        self.art = self.repo / ART
        self.art.parent.mkdir(parents=True)
        self.lock = self.repo / assets.LOCK
        self.lock.write_bytes(assets.encode({ART: assets.fingerprint(b"original")}))
        store = patch("source_assets.SourceStore")
        self.store = store.start()
        self.addCleanup(store.stop)
        self.store.return_value.get.return_value = b"original"

    def test_cache_is_shared_offline_and_edits_do_not_change_other_copies(self):
        self.assertEqual(assets.sync(self.repo, self.cache), 1)
        self.art.write_bytes(b"edited")
        other = self.root / "two"
        (other / "game").mkdir(parents=True)
        (other / assets.LOCK).write_bytes(self.lock.read_bytes())
        self.store.reset_mock()
        self.assertEqual(assets.sync(other, self.cache), 0)
        assets.verify(other)
        self.store.assert_not_called()
        with self.assertRaisesRegex(ValueError, "unpublished"):
            assets.sync(self.repo, self.cache)
        self.assertEqual(self.art.read_bytes(), b"edited")
        self.assertEqual((other / ART).read_bytes(), b"original")

    def test_corrupt_cache_or_download_never_installed(self):
        self.cache.mkdir()
        obj = self.cache / assets.fingerprint(b"original")["sha256"]
        obj.write_bytes(b"tampered")
        self.store.return_value.get.return_value = b"tampered"
        with self.assertRaisesRegex(ValueError, "before caching"):
            assets.sync(self.repo, self.cache)
        self.assertFalse(self.art.exists())
        self.assertFalse((self.repo / assets.STATE).exists())
        self.store.return_value.get.return_value = b"original"
        assets.sync(self.repo, self.cache)
        self.assertEqual(obj.read_bytes(), b"original")

    def test_failed_download_leaves_old_checkout_usable_and_interrupted_install_can_roll_back(self):
        assets.sync(self.repo, self.cache)
        old = self.lock.read_bytes()
        new = {ART: assets.fingerprint(b"changed"), OTHER: assets.fingerprint(b"other")}
        self.lock.write_bytes(assets.encode(new))

        def download(record):
            if record == new[OTHER]:
                raise OSError("interrupted")
            return b"changed"

        self.store.return_value.get.side_effect = download
        with self.assertRaises(OSError):
            assets.sync(self.repo, self.cache)
        self.assertEqual(self.art.read_bytes(), b"original")
        self.assertFalse((self.repo / OTHER).exists())
        # Interrupt a local install after replacing the first file.
        (self.repo / assets.PENDING).write_bytes(self.lock.read_bytes())
        self.art.write_bytes(b"changed")
        self.lock.write_bytes(old)
        assets.sync(self.repo, self.cache)
        self.assertFalse((self.repo / assets.PENDING).exists())
        assets.verify(self.repo)

    def test_ambiguous_rename_cannot_delete_the_existing_file(self):
        assets.sync(self.repo, self.cache)
        self.lock.write_bytes(assets.encode({ART.replace("night", "Night"): assets.fingerprint(b"original")}))
        with self.assertRaisesRegex(ValueError, "conflict"):
            assets.sync(self.repo, self.cache)
        self.assertEqual(self.art.read_bytes(), b"original")

    def test_switch_and_rollback_remove_only_unchanged_old_files(self):
        old = self.lock.read_bytes()
        assets.sync(self.repo, self.cache)
        self.lock.write_bytes(assets.encode({OTHER: assets.fingerprint(b"original")}))
        self.art.write_bytes(b"local")
        with self.assertRaisesRegex(ValueError, "unpublished"):
            assets.sync(self.repo, self.cache)
        self.assertFalse((self.repo / OTHER).exists())
        self.art.write_bytes(b"original")
        assets.sync(self.repo, self.cache)
        self.assertFalse(self.art.exists())
        self.lock.write_bytes(old)
        assets.sync(self.repo, self.cache)
        self.assertFalse((self.repo / OTHER).exists())
        assets.verify(self.repo)

    def test_publish_deduplicates_and_keeps_lock_on_failure(self):
        assets.sync(self.repo, self.cache)
        original = self.lock.read_bytes()
        self.art.write_bytes(b"new")
        (self.repo / OTHER).write_bytes(b"new")
        publish = self.store.return_value.publish
        publish.side_effect = ValueError("failed readback")
        with self.assertRaisesRegex(ValueError, "failed readback"):
            assets.publish(self.repo)
        self.assertEqual(self.lock.read_bytes(), original)
        publish.reset_mock(side_effect=True)
        assets.publish(self.repo)
        publish.assert_called_once_with(assets.fingerprint(b"new"), b"new")
        assets.publish(self.repo)
        publish.assert_called_once()
        self.art.unlink()
        with self.assertRaisesRegex(ValueError, "missing sources"):
            assets.publish(self.repo)
        assets.publish(self.repo, remove=True)
        self.assertEqual(set(assets.read_lock(self.repo)), {OTHER})

    def test_no_outside_writes_or_unrelated_publication(self):
        for name in ["game/public/heist-art/../x.webp", "game/public/voice/a1-12345678.mp3",
                     "game/public/voice/audition-1.mp3", "game/design/demo.mp3",
                     "library/README.md", "game/server/releaseNotes.json", "reference/../secret.json"]:
            with self.subTest(name=name), self.assertRaises(ValueError):
                assets.validate({name: assets.fingerprint(b"x")})
        self.assertFalse(self.art.exists())

    def test_directory_link_cannot_redirect_sync(self):
        self.art.parent.rmdir()
        try:
            self.art.parent.symlink_to(self.root, target_is_directory=True)
        except OSError:
            self.skipTest("Directory symlinks unavailable")
        with self.assertRaisesRegex(ValueError, "Refusing link"):
            assets.sync(self.repo, self.cache)
        self.store.assert_not_called()
