import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from checkout_media import checkout, git
from source_assets import LOCK, STATE


class CheckoutMediaTest(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name).resolve()
        self.repo = self.root / "repo"
        (self.repo / "game/public").mkdir(parents=True)
        git(self.repo, "init", "-q")
        git(self.repo, "config", "core.autocrlf", "false")
        git(self.repo, "remote", "add", "origin", "https://github.com/PenguinToast/trace-seven")
        self.art = "game/public/heist-art/scene.webp"
        self.font = "game/public/barlow-Barlow-Medium.ttf"
        (self.repo / self.font).write_bytes(b"font")
        entry = {"sha256": hashlib.sha256(b"night").hexdigest(), "size": 5}
        self.lock = self.repo / LOCK
        self.lock.write_bytes(json.dumps({"version": 1, "files": {self.art: entry}}).encode())
        git(self.repo, "add", ".")
        git(self.repo, "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
            "commit", "-qm", "Media fixture")
        self.sha = git(self.repo, "rev-parse", "HEAD").decode().strip()

    def test_verify_and_handoff_include_both_pinned_sources_and_git_files(self):
        with patch("source_assets.SourceStore") as store, patch("source_assets.CACHE", self.root / "cache"):
            store.return_value.get.return_value = b"night"
            checkout(self.repo, self.sha, self.root)
            store.return_value.get.assert_called_once()
        self.assertFalse((self.repo / STATE).exists())
        self.assertFalse((self.root / "cache").exists())
        self.assertEqual((self.repo / self.art).read_bytes(), b"night")
        self.assertEqual((self.root / "tracked-paths").read_bytes(), f"{self.font}\0{self.art}\0".encode())

    def test_changed_revision_origin_or_lock_fails_before_reading_private_storage(self):
        with patch("source_assets.sync") as sync:
            with self.assertRaisesRegex(ValueError, "expected"):
                checkout(self.repo, "0" * 40, self.root)
            raw = self.lock.read_bytes()
            self.lock.write_bytes(raw + b"\n")
            with self.assertRaisesRegex(ValueError, "expected"):
                checkout(self.repo, self.sha, self.root)
            self.lock.write_bytes(raw)
            git(self.repo, "remote", "set-url", "origin", "https://example.invalid/other")
            with self.assertRaisesRegex(ValueError, "expected"):
                checkout(self.repo, self.sha, self.root)
            sync.assert_not_called()

    def test_cross_job_reuse_and_repair_only_fetch_the_missing_or_corrupt_digest(self):
        volume = self.root / "ssd"
        cache = volume / "sources-v1"
        cache.mkdir(parents=True)
        obsolete = cache / ("a" * 64)
        obsolete.write_bytes(b"old")
        unrelated = volume / "v1"
        unrelated.mkdir()
        (unrelated / "old").write_bytes(b"old public file")
        cached = cache / hashlib.sha256(b"night").hexdigest()
        with patch("source_assets.SourceStore") as store:
            store.return_value.get.return_value = b"night"
            checkout(self.repo, self.sha, self.root, volume)
            store.return_value.get.assert_called_once()
            self.assertFalse(obsolete.exists())
            self.assertEqual((unrelated / "old").read_bytes(), b"old public file")
            self.assertEqual(cached.read_bytes(), b"night")
            (self.repo / self.art).unlink()
            store.reset_mock()
            checkout(self.repo, self.sha, self.root, volume)
            store.assert_not_called()
            (self.repo / self.art).unlink()
            cached.write_bytes(b"wrong")
            checkout(self.repo, self.sha, self.root, volume)
            store.return_value.get.assert_called_once()
            self.assertEqual(cached.read_bytes(), b"night")
            self.assertEqual((self.repo / self.art).read_bytes(), b"night")

    def test_full_cache_cannot_block_verified_install(self):
        with patch("source_assets.SourceStore") as store, \
                patch("source_assets.save_cached", side_effect=OSError("full")):
            store.return_value.get.return_value = b"night"
            checkout(self.repo, self.sha, self.root, self.root)
        self.assertEqual((self.repo / self.art).read_bytes(), b"night")

    def test_cache_link_is_never_read_or_replaced(self):
        cache = self.root / "sources-v1"
        cache.mkdir()
        outside = self.root / "outside"
        outside.write_bytes(b"night")
        link = cache / hashlib.sha256(b"night").hexdigest()
        try:
            link.symlink_to(outside)
        except OSError:
            self.skipTest("Symlinks unavailable")
        with patch("source_assets.SourceStore") as store:
            store.return_value.get.return_value = b"night"
            checkout(self.repo, self.sha, self.root, self.root)
            store.return_value.get.assert_called_once()
        self.assertTrue(link.is_symlink())
        self.assertEqual(outside.read_bytes(), b"night")

    def test_git_never_receives_bucket_credentials(self):
        with patch.dict(os.environ, TRACE7_SOURCE_R2="private"), \
                patch("checkout_media.subprocess.check_output", wraps=subprocess.check_output) as command:
            git(self.repo, "rev-parse", "HEAD")
        self.assertIsNone(command.call_args.kwargs["env"].get("TRACE7_SOURCE_R2"))

    def test_git_cannot_substitute_for_a_private_source(self):
        path = self.repo / self.art
        path.parent.mkdir()
        path.write_bytes(b"night")
        git(self.repo, "add", self.art)
        with self.assertRaisesRegex(ValueError, "tracked"):
            checkout(self.repo, self.sha, self.root)
