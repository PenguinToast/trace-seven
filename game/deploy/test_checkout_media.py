import subprocess
import tempfile
import unittest
from pathlib import Path

from checkout_media import checkout


class CheckoutMediaTest(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name).resolve()
        self.cache = self.root / "cache"
        self.cache.mkdir()
        self.source = self.root / "source"
        self.source.mkdir()
        self.git(self.source, "init", "-q")
        self.git(self.source, "config", "uploadpack.allowFilter", "true")
        self.git(self.source, "config", "uploadpack.allowAnySHA1InWant", "true")
        self.art = Path("game/public/heist-art")
        (self.source / self.art).mkdir(parents=True)
        (self.source / "game/example.ts").write_text("export const example = 42")
        (self.source / self.art / "scene.webp").write_bytes(b"night\0")
        (self.source / self.art / "alias.webp").write_bytes(b"night\0")
        (self.source / self.art / "other.webp").write_bytes(b"sunset")
        self.commit()

    @staticmethod
    def git(repo, *args):
        return subprocess.check_output(["git", *args], cwd=repo).decode().strip()

    def commit(self):
        self.git(self.source, "add", ".")
        self.git(self.source, "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                 "commit", "-qm", "Media fixture")
        self.sha = self.git(self.source, "rev-parse", "HEAD")

    def clone(self, name):
        self.git(self.root, "clone", "-qn", "--depth=1", "--filter=blob:none", self.source.as_uri(), name)
        repo = self.root / name
        self.git(repo, "sparse-checkout", "set", "--no-cone", "/game/", "!/game/public/heist-art/")
        self.git(repo, "checkout", "-q")
        self.assertTrue((repo / "game/example.ts").is_file())
        self.assertFalse((repo / self.art).exists())
        return repo

    def test_clean_runner_can_reuse_verified_blobs_offline_and_repair_damage(self):
        self.assertEqual(checkout(self.clone("cold"), self.sha, self.cache), 2)
        warm = self.clone("warm")
        self.git(warm, "remote", "remove", "origin")
        self.assertEqual(checkout(warm, self.sha, self.cache), 0)
        for path in (self.source / self.art).iterdir():
            self.assertEqual((warm / self.art / path.name).read_bytes(), path.read_bytes())

        files = list(self.cache.glob("v1/*/*"))
        self.assertEqual(len(files), 2)
        files[0].write_bytes(b"damage")
        target = self.root / "unrelated"
        target.write_bytes(b"unrelated")
        files[1].unlink()
        files[1].symlink_to(target)
        self.assertEqual(checkout(self.clone("repair"), self.sha, self.cache), 2)
        self.assertEqual(target.read_bytes(), b"unrelated")
        self.assertEqual(checkout(self.clone("repaired"), self.sha, self.cache), 0)

    def test_only_new_content_is_fetched_and_removed_paths_stay_absent(self):
        self.assertEqual(checkout(self.clone("first"), self.sha, self.cache), 2)
        art = self.source / self.art
        (art / "other.webp").unlink()
        (art / "scene.webp").write_bytes(b"morning")
        self.commit()
        second = self.clone("second")
        self.assertEqual(checkout(second, self.sha, self.cache), 1)
        self.assertFalse((second / self.art / "other.webp").exists())
        self.assertEqual((second / self.art / "scene.webp").read_bytes(), b"morning")
        self.assertEqual((second / self.art / "alias.webp").read_bytes(), b"night\0")
        self.assertEqual(checkout(self.clone("no-cache"), self.sha, None), 2)
