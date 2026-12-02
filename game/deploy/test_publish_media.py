import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

from bundle_image import BundleError
from media_handoff import bounded_file, fingerprint, git_path, manifest, pack, read_handoff
from media_store import Store
from publish_media import checkout_missing, inspect, manifest_key, register, update


CANDIDATE = "sha256:" + "1" * 64


def entry(path, body):
    return {"path": path, "sha256": hashlib.sha256(body).hexdigest(), "size": len(body)}


def key(item):
    return item["sha256"] + "." + item["path"].rsplit(".", 1)[1]


def encode(items):
    return (json.dumps({"version": 1, "assets": items}, separators=(",", ":")) + "\n").encode()


class Fake:
    def __init__(self):
        self.files, self.puts, self.gets = {}, [], []

    def create(self, path, body, mime):
        self.puts.append(path)
        self.files.setdefault(path, body)

    def get(self, path, _, **kwargs):
        self.gets.append(path)
        return self.files[path]

    def catalog(self):
        return {k[6:]: (len(v), fingerprint(v)) for k, v in self.files.items() if k.startswith("media/")}


class MediaTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        base = Path(self.tmp.name)
        self.repo, self.handoff = base/"repo", base/"handoff"
        (self.repo/"game/public").mkdir(parents=True)
        self.voice, self.face = entry("/voice/r1-a.mp3", b"voice"), entry("/system/face.svg", b"<svg/>")
        path = self.repo/git_path(self.voice)
        path.parent.mkdir()
        path.write_bytes(b"voice")
        self.raw = encode([self.face, self.voice])
        (base/"export/objects").mkdir(parents=True)
        (base/"export/media-manifest.json").write_bytes(self.raw)
        (base/"export/objects"/key(self.voice)).write_bytes(b"voice")
        (base/"export/objects"/key(self.face)).write_bytes(b"<svg/>")
        pack(base/"export", self.handoff, self.repo, {git_path(self.voice)})
        self.assets = manifest(self.raw)
        _, _, self.index = read_handoff(self.handoff)

    def test_manifest_does_not_allow_external_paths_or_duplicates(self):
        for bad in ("https://elsewhere/p.png", "/../private.png", "/../.git/key.png",
                    "/input*\n/other.png", "//host/p.png", "/x%2f.png", "/../player.save"):
            with self.subTest(bad=bad), self.assertRaises(BundleError):
                manifest(encode([dict(self.voice, path=bad)]))
        with self.assertRaises(BundleError):
            manifest(encode([self.voice, self.voice]))
        self.assertEqual(list((self.handoff/"generated").iterdir()), [self.handoff/"generated"/key(self.face)])

    def test_source_may_not_escape_checkout_through_a_symlink(self):
        outside = self.repo.parent/"outside.mp3"
        outside.write_bytes(b"voice")
        named = self.repo/git_path(self.voice)
        named.unlink()
        try:
            named.symlink_to(outside)
        except OSError:
            self.skipTest("This host cannot create symlinks")
        with self.assertRaisesRegex(BundleError, "non-regular"):
            bounded_file(self.repo, git_path(self.voice), 5)

    def test_seed_then_reuse_without_upload_or_body_reads(self):
        store = Fake()
        missing = inspect(store, self.assets, self.index, [])
        self.assertEqual(len(missing), 2)
        update(store, self.raw, self.assets, self.index, missing, self.handoff, self.repo, 112, 2, CANDIDATE)
        self.assertEqual(store.puts[:2], [manifest_key(CANDIDATE), f"media-candidates/112-2-{CANDIDATE[7:]}.json"])
        self.assertEqual(json.loads(store.files[store.puts[1]])["manifest_sha256"],
                         hashlib.sha256(self.raw).hexdigest())
        self.assertEqual(sum(k.startswith("media/") for k in store.gets), 2)
        store.gets.clear()
        self.assertEqual(inspect(store, self.assets, self.index, [self.raw]), [])
        self.assertEqual(store.gets, [])
        self.assertEqual(inspect(store, self.assets, self.index, []), [])
        self.assertEqual(len(store.gets), 2)

    def test_restore_retired_body_and_refuse_unexpected_existing_bytes(self):
        store = Fake()
        obj = "media/" + key(self.voice)
        store.files["retired/" + obj] = b"voice"
        missing = inspect(store, self.assets, self.index, [])
        update(store, self.raw, self.assets, self.index, missing, self.handoff, self.repo, 114, 1, CANDIDATE)
        self.assertEqual(store.files[obj], b"voice")
        self.assertIn("retired/"+obj, store.files)
        store.files[obj] = b"bad!!"
        with self.assertRaisesRegex(BundleError, "differ"):
            inspect(store, self.assets, self.index, [self.raw])
        original = list(store.puts)
        (self.repo/git_path(self.voice)).write_bytes(b"bad!!")
        with self.assertRaisesRegex(BundleError, "differ"):
            update(store, self.raw, self.assets, self.index, [key(self.voice)], self.handoff, self.repo, 115, 1, CANDIDATE)
        self.assertEqual(store.puts, original)

    def test_candidate_registration_is_immutable_and_precedes_body_publication(self):
        store = Fake()
        marker = f"media-candidates/112-1-{CANDIDATE[7:]}.json"
        register(store, 112, 1, CANDIDATE, self.raw)
        original = store.files.copy()
        register(store, 112, 1, CANDIDATE, self.raw)
        self.assertEqual(store.files, original)
        store.files[marker] = b"{}"
        with self.assertRaisesRegex(BundleError, "differs"):
            update(store, self.raw, self.assets, self.index, list(self.assets), self.handoff, self.repo, 112, 1, CANDIDATE)
        self.assertFalse(any(k.startswith("media/") for k in store.files))

    def test_catalog_is_paginated_and_rejects_repeated_token(self):
        k, k2 = "media/"+key(self.voice), "media/"+key(self.face)
        def listing(k, more):
            return (f'<ListBucketResult xmlns="urn:s3"><Prefix>media/</Prefix><Contents><Key>{k}</Key>'
                    f'<Size>42</Size><ETag>"xyz"</ETag></Contents><IsTruncated>{str(more).lower()}</IsTruncated>'
                    f'<NextContinuationToken>+/=</NextContinuationToken></ListBucketResult>').encode()
        store = Store.__new__(Store)
        pages = [listing(k, True), listing(k2, False)]
        tokens = []
        def request(_m, _k, **kwargs):
            tokens.append(kwargs["query"].get("continuation-token"))
            return 200, pages.pop(0)
        store.request = request
        self.assertEqual(set(store.catalog()), {key(self.face),key(self.voice)})
        self.assertEqual(tokens, [None, "+/="])
        pages.extend([listing(k, True),listing(k2, True)])
        with self.assertRaisesRegex(BundleError, "pagination"):
            store.catalog()

    def test_sparse_checkout_checks_revision_and_fetches_only_declared_git_paths(self):
        def git(*args):
            return subprocess.check_output(["git", "-C", str(self.repo), *args], stderr=subprocess.DEVNULL)
        git("init", "-q")
        git("remote", "add", "origin", "https://github.com/PenguinToast/netrunner")
        unrelated = self.repo/"game/public/stale.mp3"
        unrelated.write_bytes(b"excluded")
        scripts = self.repo/"game/deploy"
        scripts.mkdir()
        (scripts/"client.py").write_bytes(b"")
        git("add", ".")
        git("-c", "user.name=fixture", "-c", "user.email=test@invalid", "-c", "commit.gpgsign=false",
            "commit", "-qm", "fixture")
        sha = git("rev-parse", "HEAD").decode().strip()
        git("sparse-checkout", "set", "--no-cone", "/game/deploy/")
        plan = {"missing": [key(self.voice),key(self.face)]}
        with self.assertRaisesRegex(BundleError, "expected"):
            checkout_missing(self.repo, self.handoff, plan, "0"*40, "unused")
        checkout_missing(self.repo, self.handoff, plan, sha, "unused-offline-test")
        self.assertEqual((self.repo/git_path(self.voice)).read_bytes(), b"voice")
        self.assertTrue(scripts.is_dir())
        self.assertFalse(unrelated.exists())
        self.assertNotIn(b"unused-offline-test", git("config", "--local", "--list"))
        git("remote", "set-url", "origin", "https://example.invalid/other")
        with self.assertRaisesRegex(BundleError, "expected"):
            checkout_missing(self.repo, self.handoff, plan, sha, "unused")
