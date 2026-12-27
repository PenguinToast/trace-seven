import hashlib
import io
import json
import os
import shutil
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch

from browser_files import LAZY_LIMITS, NOTES, PACK_LIMITS
from bundle_image import Bundle, BundleError, manifest_proof
from check_media_layers import check as check_layers
from checkout_media import git
from media_handoff import bounded_file, checkout_path, fingerprint, manifest, pack, read_handoff
from media_store import PRIVATE, PUBLIC, PUBLIC_CACHE, Store
from publish_media import (ORIGIN_RELEASE, checkout_missing, inspect, main,
                           manifest_key, register, release_assets, update)


CANDIDATE = "sha256:" + "1" * 64
ORIGIN = ORIGIN_RELEASE["digest"]


def entry(path, body):
    return {"path": path, "sha256": hashlib.sha256(body).hexdigest(), "size": len(body)}


def key(item):
    return item["sha256"] + "." + item["path"].rsplit(".", 1)[1]


def encode(items):
    return (json.dumps({"version": 1, "assets": items}, separators=(",", ":")) + "\n").encode()


class Fake:
    def __init__(self):
        self.files, self.puts, self.gets = {}, [], []
        self.types = {}
        self.heads = []

    def create(self, path, body, mime):
        self.puts.append(path)
        self.files.setdefault(path, body)
        self.types.setdefault(path, mime)

    def verified_head(self, path, size, digest, etag):
        self.heads.append(path)
        return False  # Legacy object without a stored SHA-256.

    def get(self, path, _, *, optional=False):
        self.gets.append(path)
        return self.files.get(path) if optional else self.files[path]

    def catalog(self):
        return {k[7:]: (len(v), fingerprint(v)) for k, v in self.files.items() if k.startswith("static/")}


class MediaTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        base = Path(self.tmp.name)
        self.repo, self.handoff = base/"repo", base/"media-handoff"
        (self.repo/"game/public").mkdir(parents=True)
        self.voice, self.face = entry("/voice/r1-12345678.mp3", b"voice"), entry("/system/face.svg", b"<svg/>")
        path = self.repo/checkout_path(self.voice)
        path.parent.mkdir()
        path.write_bytes(b"voice")
        self.media_raw = encode([self.face, self.voice])
        self.proof = hashlib.sha256(self.media_raw).hexdigest().encode("ascii") + b"\n"
        self.export = base/"export"
        self.export.mkdir()
        (self.export/"media-manifest.json").write_bytes(self.media_raw)
        (self.export/"index.json").write_text(json.dumps({
            key(self.voice): {"git": True, "etag": fingerprint(b"voice")},
            key(self.face): {"git": False, "etag": fingerprint(b"<svg/>")}}))
        self.archive = self.handoff/"generated.tar.xz"
        self.pack(set(), {key(self.face): b"<svg/>"})
        self.bundles = [Bundle("game." + ext, hashlib.sha256(content).hexdigest(), content)
                        for ext, content in (("js", b"game()"), ("css", b"body{}"))]
        self.raw, self.assets, self.index, self.bundle_bytes = release_assets(
            self.handoff, CANDIDATE, lambda _: (self.proof, self.bundles))
        self.controls = Fake()

    def pack(self, present, expected):
        # Make only the requested bytes readable. A warm handoff cannot
        # inspect or copy the complete object tree, even by accident.
        objects = self.export/"objects"
        if objects.exists():
            shutil.rmtree(objects)
        if self.handoff.exists():
            shutil.rmtree(self.handoff)
        if expected:
            objects.mkdir()
            for name, body in expected.items():
                (objects/name).write_bytes(body)
        pack(self.export, self.handoff, present, {checkout_path(self.voice)})

    def update(self, public, missing, run=112, attempt=2):
        update(public, self.controls, self.raw, self.assets, self.index, missing, self.handoff, self.repo,
               run, attempt, CANDIDATE, self.bundle_bytes)

    def test_manifest_does_not_allow_external_paths_or_duplicates(self):
        for bad in ("https://elsewhere/p.png", "/../private.png", "/../.git/key.png",
                    "/input*\n/other.png", "//host/p.png", "/x%2f.png", "/../player.save"):
            with self.subTest(bad=bad), self.assertRaises(BundleError):
                manifest(encode([dict(self.voice, path=bad)]))
        with self.assertRaises(BundleError):
            manifest(encode([self.voice, self.voice]))

    def test_code_only_handoff_skips_bodies_but_absent_object_blocks_registration(self):
        self.pack({key(self.face)}, {})
        self.assertFalse(self.archive.exists())
        store = Fake()
        missing = inspect(store, self.assets, self.index, [self.raw])
        with self.assertRaisesRegex(BundleError, "Rerun all jobs"):
            self.update(store, missing)
        self.assertFalse(self.controls.puts or store.puts)
        store.files["static/" + key(self.face)] = b"<svg/>"
        self.update(store, inspect(store, self.assets, self.index, [self.raw]))
        self.assertNotIn("static/" + key(self.face), store.gets + store.puts)

    def test_changed_face_packs_only_the_new_identity_and_verifies_both_ends(self):
        other = entry("/historical/en/00001.svg", b"other")
        old = entry(self.face["path"], b"old")
        _, _, index = read_handoff(self.handoff)
        index[key(other)] = {"git": False, "etag": fingerprint(b"other")}
        (self.export/"index.json").write_text(json.dumps(index))
        (self.export/"media-manifest.json").write_bytes(encode([other, self.face, self.voice]))
        present = {key(other), key(old)}
        with self.assertRaisesRegex(BundleError, "differ"):
            self.pack(present, {key(self.face): b"wrong!"})
        self.pack(present, {key(self.face): b"<svg/>"})
        with tarfile.open(self.archive) as tar:
            self.assertEqual(tar.getnames(), [key(self.face)])
        with tarfile.open(self.archive, "w:xz") as tar:
            member = tarfile.TarInfo(key(self.face))
            member.size = 6
            tar.addfile(member, io.BytesIO(b"wrong!"))
        store = Fake()
        with self.assertRaisesRegex(BundleError, "differ"):
            self.update(store, [key(self.face)])
        self.assertFalse(self.controls.puts or store.puts)

    def test_decoder_must_exit_cleanly_after_exactly_the_missing_bytes(self):
        target = self.repo.parent / "streamed"
        tracked = {checkout_path(self.voice)}
        popen = subprocess.Popen
        # Exercise the real pipe contract without requiring Node or card data
        # on the runner hosting the deployment-client tests.
        script = ("import json, sys; assert json.load(sys.stdin) == ['/system/face.svg']; "
                  "sys.stdout.write(sys.argv[1]); sys.exit(int(sys.argv[2]))")
        def decoder(cmd, **kwargs):
            return popen([sys.executable, "-c", script, body, str(status)], **kwargs)

        with patch("media_handoff.subprocess.Popen", side_effect=decoder) as child:
            pack(self.export, self.repo.parent / "warm", {key(self.face)}, tracked, stream=True)
            child.assert_not_called()
            for body, status in (("short", 0), ("wrong!", 0), ("<svg/>extra", 0), ("<svg/>", 1)):
                with self.subTest(body=body, status=status), self.assertRaises(BundleError):
                    pack(self.export, target, set(), tracked, stream=True)
                self.assertFalse(target.exists())
            body, status = "<svg/>", 0
            pack(self.export, target, set(), tracked, stream=True)
        with tarfile.open(target / "generated.tar.xz") as tar:
            self.assertEqual(tar.getnames(), [key(self.face)])
            self.assertEqual(tar.extractfile(key(self.face)).read(), b"<svg/>")

    def test_incompatible_retention_worker_blocks_planning(self):
        env = {"RUNNER_TEMP": str(self.repo.parent), "GITHUB_WORKSPACE": str(self.repo),
               "GITHUB_RUN_NUMBER": "112", "GITHUB_RUN_ATTEMPT": "2", "RELEASE_DIGEST": CANDIDATE}
        # Rebuilding the real process environment drops empty Git config
        # values on Windows. Keep the simulated runner entirely in Python.
        with patch.object(os, "environ", env), patch("publish_media.Store"), \
                patch("publish_media.release_client", return_value=(None, None)), \
                patch("publish_media.release_digests", return_value=[CANDIDATE]), \
                patch("publish_media.bridge_selection", return_value=(False, None, None)), \
                patch("publish_media.release_assets", return_value=(self.raw, self.assets, self.index, self.bundle_bytes)), \
                patch("publish_media.subprocess.run", return_value=subprocess.CompletedProcess([], 1)) as worker:
            with self.assertRaisesRegex(BundleError, "retention worker"):
                main("plan")
            self.assertEqual(worker.call_args.kwargs["input"], self.raw)
            self.assertEqual(worker.call_args.kwargs["env"], {})
            self.assertFalse((self.repo.parent/"media-plan.json").exists())

    def test_archive_rejects_unrequested_paths_and_links_before_registration(self):
        for name, kind in (("../escape", tarfile.REGTYPE), (key(self.face), tarfile.SYMTYPE)):
            with self.subTest(name=name):
                with tarfile.open(self.archive, "w:xz") as tar:
                    info = tarfile.TarInfo(name)
                    info.type = kind
                    tar.addfile(info)
                store = Fake()
                with self.assertRaisesRegex(BundleError, "Unexpected generated"):
                    self.update(store, [key(self.face)])
                self.assertFalse(self.controls.puts or store.puts)

    def test_source_may_not_escape_checkout_through_a_symlink(self):
        outside = self.repo.parent/"outside.mp3"
        outside.write_bytes(b"voice")
        named = self.repo/checkout_path(self.voice)
        named.unlink()
        try:
            named.symlink_to(outside)
        except OSError:
            self.skipTest("This host cannot create symlinks")
        with self.assertRaisesRegex(BundleError, "non-regular"):
            bounded_file(self.repo, checkout_path(self.voice), 5)

    def test_seed_then_reuse_without_upload_or_body_reads(self):
        store = Fake()
        missing = inspect(store, self.assets, self.index, [])
        self.assertEqual(len(missing), 4)
        self.update(store, missing)
        self.assertEqual(self.controls.puts[:2], [manifest_key(CANDIDATE), f"static-candidates/112-2-{CANDIDATE[7:]}.json"])
        self.assertEqual(json.loads(self.controls.files[self.controls.puts[1]])["manifest_sha256"],
                         hashlib.sha256(self.raw).hexdigest())
        self.assertEqual(sum(k.startswith("static/") for k in store.gets), 4)
        store.gets.clear()
        self.assertEqual(inspect(store, self.assets, self.index, [self.raw]), [])
        self.assertEqual(store.gets, [])
        self.assertEqual(inspect(store, self.assets, self.index, []), [])
        self.assertEqual(len(store.gets), 4)
        self.assertTrue(all(k.startswith("static/") for k in store.files))
        self.assertTrue(all(not k.startswith("static/") for k in self.controls.files))
        self.assertEqual(self.controls.files[manifest_key(CANDIDATE)], self.raw)
        self.assertEqual([e["path"] for e in json.loads(self.raw)["assets"]],
                         ["/game.css", "/game.js", self.face["path"], self.voice["path"]])

    def test_image_proof_commits_to_exact_handoff_bytes(self):
        for bad in (self.proof.upper(), self.proof.rstrip(), self.media_raw):
            with self.subTest(proof=bad), self.assertRaisesRegex(BundleError, "handoff differs"):
                release_assets(self.handoff, CANDIDATE, lambda _: (bad, self.bundles))
        (self.handoff / "media-manifest.json").write_bytes(self.media_raw + b" ")
        with self.assertRaisesRegex(BundleError, "handoff differs"):
            release_assets(self.handoff, CANDIDATE, lambda _: (self.proof, self.bundles))

    def test_upgrade_publishes_only_missing_lazy_files_as_flat_verified_objects(self):
        store = Fake()
        self.update(store, list(self.assets))
        prior = self.raw
        store.gets.clear()
        store.puts.clear()
        lazy = []
        for name in ("catalog.js", *PACK_LIMITS):
            body = json.dumps(name).encode()
            lazy.append(Bundle(name, hashlib.sha256(body).hexdigest(), body))
        candidate = "sha256:" + "2" * 64
        raw, assets, index, bodies = release_assets(
            self.handoff, candidate, lambda _: (self.proof, self.bundles + lazy))
        missing = inspect(store, assets, index, [prior])
        self.assertEqual(store.gets, [])
        self.assertEqual(set(missing), {item.key for item in lazy})
        update(store, self.controls, raw, assets, index, missing, self.handoff, self.repo,
               113, 1, candidate, bodies)
        paths = {"static/" + item.key for item in lazy}
        self.assertCountEqual(store.puts, paths)
        self.assertCountEqual(store.gets, paths)
        for item in lazy:
            path = "static/" + item.key
            self.assertRegex(path, r"^static/[a-f0-9]{64}\.(js|json)$")
            self.assertEqual(assets[item.key]["path"], "/" + item.name)
            self.assertEqual(store.files[path], item.body)
            mime = "text/javascript; charset=utf-8" if item.name.endswith(".js") else "application/json"
            self.assertEqual(store.types[path], mime)
        store.gets.clear()
        self.assertEqual(inspect(store, assets, index, [raw]), [])
        self.assertEqual(store.gets, [])
        pack = next(item for item in lazy if item.name == "packs/locale-ca.json")
        store.files["static/" + pack.key] = b"!" * len(pack.body)
        with self.assertRaisesRegex(BundleError, "differ"):
            inspect(store, assets, index, [raw])
        self.assertEqual(store.gets, ["static/" + pack.key])

    def bridge_fixture(self):
        def image(version):
            bundles = []
            for name in ("game.js", "game.css", *LAZY_LIMITS):
                body = name.encode() if name == "game.css" else (name + version).encode()
                bundles.append(Bundle(name, hashlib.sha256(body).hexdigest(), body))
            return bundles

        old = image("296")
        # The outgoing release had a different media catalog. Reconstruct
        # its media-only proof from its own immutable manifest, not this build.
        self.origin_raw = encode([entry("/game.css", old[1].body), entry("/game.js", old[0].body), self.voice])
        self.controls.files[manifest_key(ORIGIN)] = self.origin_raw
        self.images = {ORIGIN: (manifest_proof(encode([self.voice])), old),
                       CANDIDATE: (self.proof, image("new"))}
        self.public = Fake()
        self.plan = self.repo.parent / "media-plan.json"

    def phase(self, phase, run, ready, digests, *, pending=None, attempt=1, digest=CANDIDATE):
        record = json.dumps({"version": 1, "ready": ready, "pending": pending}).encode()
        self.controls.read_ready = lambda: (record, '"receipt"') if ready or pending else (None, None)
        env = {"RUNNER_TEMP": str(self.repo.parent), "GITHUB_WORKSPACE": str(self.repo),
               "GITHUB_RUN_NUMBER": str(run), "GITHUB_RUN_ATTEMPT": str(attempt), "RELEASE_DIGEST": digest,
               "GITHUB_OUTPUT": str(self.repo.parent / "output")}
        with patch.object(os, "environ", env), patch("publish_media.Store", side_effect=[self.public, self.controls]), \
                patch("publish_media.release_client", return_value=(None, None)), \
                patch("publish_media.release_digests", return_value=digests), \
                patch("publish_media.read_static_files", side_effect=self.images.__getitem__) as read, \
                patch("publish_media.check_retention"):
            main(phase)
        return [call.args[0] for call in read.call_args_list]

    def test_failed_inventory_blocks_planning_and_publication_requires_a_fresh_listing(self):
        self.bridge_fixture()
        digests = [ORIGIN, CANDIDATE]
        with patch.object(self.public, "catalog", side_effect=BundleError("missing page")):
            with self.assertRaisesRegex(BundleError, "missing page"):
                self.phase("plan", 297, ORIGIN_RELEASE, digests)
        self.assertFalse(self.plan.exists() or self.controls.puts or self.public.puts)

        with patch.object(self.public, "catalog", return_value={}) as listing:
            self.phase("plan", 297, ORIGIN_RELEASE, digests)
            listing.assert_called_once()
            with self.assertRaisesRegex(BundleError, "final inventory"):
                self.phase("publish", 297, ORIGIN_RELEASE, digests)
            self.assertEqual(listing.call_count, 2)

    def test_selected_retry_reuses_only_ready_objects_with_matching_inventory(self):
        self.bridge_fixture()
        ready = {"run": 320, "commit": "a" * 40, "digest": "sha256:" + "a" * 64}
        pending = {"run": 321, "commit": "b" * 40, "digest": CANDIDATE}
        self.phase("plan", 321, ready, [ready["digest"], CANDIDATE])
        self.phase("publish", 321, ready, [ready["digest"], CANDIDATE])
        raw = self.controls.files[manifest_key(CANDIDATE)]
        # The old Ready release shared everything except the new voice clip.
        self.controls.files[manifest_key(ready["digest"])] = encode(
            [i for i in json.loads(raw)["assets"] if i != self.voice])
        self.public.gets.clear()
        self.public.heads.clear()
        self.phase("plan", 321, ready, [CANDIDATE], pending=pending, attempt=2)
        self.assertEqual(self.public.heads, ["static/" + key(self.voice)])
        self.assertEqual(self.public.gets, self.public.heads)
        self.assertEqual(json.loads(self.plan.read_bytes())["missing"], [])
        self.public.heads.clear()
        self.phase("plan", 321, pending, [CANDIDATE], attempt=3)
        self.assertEqual(self.public.heads, [])
        # An earlier Ready receipt must never hide a subsequent change.
        self.public.files["static/" + key(self.face)] = b"broken"
        with self.assertRaisesRegex(BundleError, "differ"):
            self.phase("plan", 321, ready, [CANDIDATE], pending=pending, attempt=4)

    def test_catalog_rollout_reuses_prior_manifests_without_reading_old_images(self):
        self.bridge_fixture()
        ready = {"run": 320, "commit": "a" * 40, "digest": "sha256:" + "a" * 64}
        pending = {"run": 321, "commit": "b" * 40, "digest": "sha256:" + "b" * 64}
        digests = [ready["digest"], pending["digest"], CANDIDATE]
        # Both old releases used game.js for data pins. Keep identical
        # browser files across the upgrade to isolate the 13 new flat URLs.
        old = self.images[CANDIDATE]
        raw, _, _, bodies = release_assets(self.handoff, ready["digest"], lambda _: old)
        for prior in digests[:-1]:
            self.controls.files[manifest_key(prior)] = raw
        self.public.files = {"static/" + key: body for key, body in bodies.items()}
        extra = [Bundle(name, hashlib.sha256(name.encode()).hexdigest(), name.encode())
                 for name in ("catalog.js", *NOTES.values())]
        self.images = {CANDIDATE: (self.proof, old[1] + extra)}
        for phase in ("plan", "publish"):
            self.assertEqual(self.phase(phase, 322, ready, digests, pending=pending), [CANDIDATE])
        new = {"static/" + item.key for item in extra}
        self.assertEqual({k for k in self.public.puts if k.endswith((".js", ".css", ".json"))}, new)
        self.assertTrue(all(self.controls.files[manifest_key(d)] == raw for d in digests[:-1]))
        self.public.heads.clear()
        selected = {"run": 322, "commit": "c" * 40, "digest": CANDIDATE}
        self.assertEqual(self.phase("plan", 322, ready, [CANDIDATE], pending=selected, attempt=2), [CANDIDATE])
        self.assertCountEqual(self.public.heads, new)

    def test_provider_checksum_avoids_body_downloads_and_errors_stop_publication(self):
        store = Fake()
        objects = ["static/" + k for k in self.assets]
        with patch.object(store, "verified_head", return_value=True) as head:
            self.update(store, list(self.assets))
            self.assertCountEqual([call.args[0] for call in head.call_args_list], objects)
            head.reset_mock()
            self.assertEqual(inspect(store, self.assets, self.index, []), [])
            self.assertCountEqual([call.args[0] for call in head.call_args_list], objects)
        self.assertEqual(store.gets, [])
        with patch.object(store, "verified_head", side_effect=BundleError("bad checksum")):
            with self.assertRaisesRegex(BundleError, "bad checksum"):
                self.update(store, [key(self.voice)])
        self.assertEqual(store.gets, [])

    def test_unready_replacement_and_its_successful_rerun_keep_the_outgoing_browser(self):
        self.bridge_fixture()
        failed = {"run": 297, "commit": "a" * 40, "digest": "sha256:" + "a" * 64}
        replacement = {"run": 298, "commit": "b" * 40, "digest": CANDIDATE}
        # A failed rollout already replaced both the intent and Deployment.
        digests = [failed["digest"], CANDIDATE]
        self.assertEqual(self.phase("plan", 298, ORIGIN_RELEASE, digests, pending=failed), [CANDIDATE, ORIGIN])
        self.assertEqual(json.loads(self.plan.read_bytes())["previous"], ORIGIN)
        # Even a late Ready receipt between phases cannot change the plan.
        self.assertEqual(self.phase("publish", 298, failed, digests), [CANDIDATE, ORIGIN])
        combined = self.controls.files[manifest_key(CANDIDATE)]
        records = json.loads(combined)["assets"]
        self.assertEqual(len(records), 2 + 68 * 2)
        previous = {i["path"]: i for i in records if i["path"].startswith("/previous/")}
        self.assertEqual(len(previous), 68)
        for bundle in self.images[ORIGIN][1]:
            self.assertEqual(key(previous["/previous/" + bundle.name]), bundle.key)
            self.assertEqual(self.public.files["static/" + bundle.key], bundle.body)
        self.assertEqual(len(self.public.puts), len(records) - 1)  # shared CSS
        self.public.puts.clear()
        for phase in ("plan", "publish"):
            self.assertEqual(self.phase(phase, 298, replacement, [CANDIDATE], attempt=2), [CANDIDATE, ORIGIN])
        self.assertEqual(self.controls.files[manifest_key(CANDIDATE)], combined)
        self.assertEqual(self.controls.files[manifest_key(ORIGIN)], self.origin_raw)
        self.assertNotIn(manifest_key(ORIGIN), self.controls.puts)
        self.assertEqual(self.public.puts, [])

        # A later ordinary deployment has no dependency on the old image or manifest.
        next_digest = "sha256:" + "c" * 64
        self.images = {next_digest: self.images[CANDIDATE]}
        self.controls.gets.clear()
        for phase in ("plan", "publish"):
            self.assertEqual(self.phase(phase, 299, replacement, [CANDIDATE, next_digest],
                                        digest=next_digest), [next_digest])
        self.assertNotIn(manifest_key(ORIGIN), self.controls.gets)
        self.assertNotIn(b"/previous/", self.controls.files[manifest_key(next_digest)])

    def test_bridge_refuses_missing_or_altered_original_static_manifest_before_upload(self):
        self.bridge_fixture()
        digests = [ORIGIN, CANDIDATE]
        for path in ("/game.js", "/game.css", self.voice["path"]):
            rows = json.loads(self.origin_raw)["assets"]
            self.controls.files[manifest_key(ORIGIN)] = encode([
                dict(row, sha256="0" * 64) if row["path"] == path else row for row in rows])
            with self.subTest(path=path), self.assertRaisesRegex(BundleError, "differ"):
                self.phase("plan", 297, ORIGIN_RELEASE, digests)
        del self.controls.files[manifest_key(ORIGIN)]
        with self.assertRaisesRegex(BundleError, "Missing immutable"):
            self.phase("plan", 297, ORIGIN_RELEASE, digests)
        self.assertFalse(self.plan.exists() or self.controls.puts or self.public.puts)

    def test_initial_bridge_rechecks_the_pinned_image_before_registration(self):
        self.bridge_fixture()
        digests = [ORIGIN, CANDIDATE]
        self.assertEqual(self.phase("plan", 297, ORIGIN_RELEASE, digests), [CANDIDATE, ORIGIN])
        proof, files = self.images[ORIGIN]
        for invalid in ((self.proof, files), (proof, files[:-1])):
            self.images[ORIGIN] = invalid
            with self.assertRaises(BundleError):
                self.phase("publish", 297, ORIGIN_RELEASE, digests)
        self.assertFalse(self.controls.puts or self.public.puts)
        self.images[ORIGIN] = proof, files
        self.assertEqual(self.phase("publish", 297, ORIGIN_RELEASE, digests), [CANDIDATE, ORIGIN])
        self.assertIn(b'"/previous/game.js"', self.controls.files[manifest_key(CANDIDATE)])
        self.controls.files[manifest_key(CANDIDATE)] = self.raw
        with self.assertRaisesRegex(BundleError, "candidate differs"):
            self.phase("plan", 297, ORIGIN_RELEASE, digests, attempt=2)

    def test_bridge_supersession_and_changes_to_the_required_generation_fail_closed(self):
        self.bridge_fixture()
        newer = {"run": 297, "commit": "b" * 40, "digest": "sha256:" + "b" * 64}
        self.assertEqual(self.phase("plan", 297, ORIGIN_RELEASE, []), [])
        self.assertEqual(self.phase("plan", 297, ORIGIN_RELEASE, [ORIGIN, CANDIDATE],
                                    pending=dict(newer, run=298)), [])
        for invalid in (None, dict(ORIGIN_RELEASE, run=295), dict(ORIGIN_RELEASE, digest=newer["digest"])):
            with self.subTest(ready=invalid), self.assertRaisesRegex(BundleError, "recovery record"):
                self.phase("plan", 297, invalid, [ORIGIN, CANDIDATE])
        self.assertFalse(self.plan.exists())
        self.phase("plan", 298, newer, [newer["digest"], CANDIDATE])
        self.assertIsNone(json.loads(self.plan.read_bytes())["previous"])
        with self.assertRaisesRegex(BundleError, "Replan"):
            self.phase("publish", 298, newer, [ORIGIN, CANDIDATE])
        self.assertFalse(self.controls.puts or self.public.puts)

    def test_layer_audit_checks_image_binding_and_absence_of_media_bytes(self):
        def archive(items):
            output = io.BytesIO()
            with tarfile.open(fileobj=output, mode="w") as tar:
                for name, body in items.items():
                    item = tarfile.TarInfo(name)
                    item.size = len(body)
                    tar.addfile(item, io.BytesIO(body))
            return output.getvalue()

        def audit(items):
            path = self.repo.parent / "docker.tar"
            path.write_bytes(archive({"manifest.json": b'[{"Layers":["layer"]}]', "layer": archive(items)}))
            return check_layers(path, self.handoff / "media-manifest.json")

        proof = "srv/netrunner/game/media-manifest.sha256"
        legacy = "srv/netrunner/game/media-manifest.json"
        self.assertEqual(audit({proof: self.proof}), (1, 2))
        self.assertEqual(audit({legacy: self.media_raw}), (1, 2))
        for invalid in ({}, {proof: b"0" * 64 + b"\n"}, {proof: self.proof, legacy: self.media_raw},
                        {proof: self.proof, "hidden": b"<svg/>"}):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                audit(invalid)

    def test_restore_retired_body_and_refuse_unexpected_existing_bytes(self):
        store = Fake()
        obj = "static/" + key(self.voice)
        self.controls.files["retired/" + obj] = b"voice"
        missing = inspect(store, self.assets, self.index, [])
        self.update(store, missing, 114, 1)
        self.assertEqual(store.files[obj], b"voice")
        self.assertIn("retired/"+obj, self.controls.files)
        store.files[obj] = b"bad!!"
        with self.assertRaisesRegex(BundleError, "differ"):
            inspect(store, self.assets, self.index, [self.raw])
        original = list(store.puts)
        (self.repo/checkout_path(self.voice)).write_bytes(b"bad!!")
        with self.assertRaisesRegex(BundleError, "differ"):
            self.update(store, [key(self.voice)], 115, 1)
        self.assertEqual(store.puts, original)

    def test_candidate_registration_is_immutable_and_precedes_body_publication(self):
        store = Fake()
        marker = f"static-candidates/112-1-{CANDIDATE[7:]}.json"
        register(self.controls, 112, 1, CANDIDATE, self.raw)
        original = self.controls.files.copy()
        register(self.controls, 112, 1, CANDIDATE, self.raw)
        self.assertEqual(self.controls.files, original)
        self.controls.files[marker] = b"{}"
        with self.assertRaisesRegex(BundleError, "differs"):
            self.update(store, list(self.assets), 112, 1)
        self.assertFalse(any(k.startswith("static/") for k in store.files))

    def test_store_separates_control_keys_from_public_bytes_and_sets_metadata(self):
        with patch.dict("os.environ", {"TRACE7_BUNDLES_ACCESS_KEY_ID": "a"*32,
                        "TRACE7_BUNDLES_SECRET_ACCESS_KEY": "p"*64, "TRACE7_STATIC_ACCESS_KEY_ID": "b"*32,
                        "TRACE7_STATIC_SECRET_ACCESS_KEY": "d"*64}):
            delivery, controls = Store(PUBLIC), Store(PRIVATE)
            with self.assertRaisesRegex(BundleError, "public delivery key"):
                delivery.create(manifest_key(CANDIDATE), b"{}", "application/json")
            with self.assertRaisesRegex(BundleError, "private release record"):
                controls.get("static/"+self.bundles[0].key, 12)
            body = self.bundles[0].body
            def curl(args, input, **kw):
                self.assertIn(b"d"*64, input)
                self.assertNotIn(b"p"*64, input)
                self.assertNotIn("d"*64, str(args))
                self.assertNotIn("p"*64, str(args))
                self.assertTrue(args[-1].endswith("/trace7-public-assets/static/" + self.bundles[0].key))
                self.assertIn("Cache-Control: public, max-age=31536000, immutable", args)
                self.assertIn("If-None-Match: *", args)
                self.assertIn("x-amz-content-sha256: " + self.bundles[0].digest, args)
                self.assertIn("Content-Type: text/javascript; charset=utf-8", args)
                self.assertEqual(Path(args[args.index("--upload-file")+1]).read_bytes(), body)
                return subprocess.CompletedProcess([], 0, b"412")
            with patch("media_store.subprocess.run", side_effect=curl):
                delivery.create("static/"+self.bundles[0].key, body, "text/javascript; charset=utf-8")
            for mime, caching in (("text/javascript; charset=utf-8", PUBLIC_CACHE),
                                  ("application/octet-stream", PUBLIC_CACHE),
                                  ("text/javascript; charset=utf-8", "no-store")):
                def read(args, **kw):
                    Path(args[args.index("--output")+1]).write_bytes(body)
                    return subprocess.CompletedProcess([], 0, f"200\n{mime}\n{caching}".encode())
                with patch("media_store.subprocess.run", side_effect=read):
                    if mime.startswith("text/javascript") and caching == PUBLIC_CACHE:
                        self.assertEqual(delivery.get("static/"+self.bundles[0].key, len(body)), body)
                    else:
                        with self.assertRaisesRegex(BundleError, "metadata"):
                            delivery.get("static/"+self.bundles[0].key, len(body))

    def test_catalog_is_paginated_and_rejects_repeated_token(self):
        k, k2 = "static/"+key(self.voice), "static/"+key(self.face)
        def listing(k, more):
            return (f'<ListBucketResult xmlns="urn:s3"><Prefix>static/</Prefix><Contents><Key>{k}</Key>'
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

    def test_public_inventory_accepts_flat_json_but_never_repairs_a_malformed_etag(self):
        name = key(entry("/packs/locale-ca.json", b"{}"))
        tag = fingerprint(b"{}")
        store = Store.__new__(Store)
        def listing(path, etag):
            xml = (f"<ListBucketResult><Prefix>static/</Prefix><IsTruncated>false</IsTruncated>"
                   f"<Contents><Key>static/{path}</Key><Size>2</Size><ETag>{etag}</ETag></Contents>"
                   "</ListBucketResult>")
            with patch.object(store, "request", return_value=(200, xml.encode())):
                return store.catalog()
        self.assertEqual(listing(name, f'"{tag}"'), {name: (2, tag)})
        for invalid in (f'"{tag}', f'""{tag}""', f'W/"{tag}"'):
            self.assertNotEqual(listing(name, invalid)[name], (2, tag))
        for unsafe in ("packs/" + name, name + ".js", name.upper(), name + "?v=1", name[:-4] + "html"):
            with self.subTest(unsafe=unsafe), self.assertRaisesRegex(BundleError, "media key"):
                listing(unsafe, f'"{tag}"')

    def test_recover_only_missing_pinned_sources_alongside_tracked_and_generated_files(self):
        git(self.repo, "init", "-q")
        git(self.repo, "remote", "add", "origin", "https://github.com/PenguinToast/trace-seven")

        voice = checkout_path(self.voice)
        (self.repo/voice).unlink()
        pin = {k: self.voice[k] for k in ("size", "sha256")}
        other = "game/public/voice/r1-abcdef12.mp3"
        files = {voice: pin, other: pin}
        lock = self.repo/"game/assets.lock.json"
        lock.write_bytes(json.dumps({"version": 1, "files": files}).encode())
        icon = entry("/favicon.ico", b"icon")
        (self.repo/checkout_path(icon)).write_bytes(b"icon")
        git(self.repo, "add", "game")
        git(self.repo, "-c", "user.name=fixture", "-c", "user.email=test@invalid", "-c", "commit.gpgsign=false",
            "commit", "-qm", "fixture")
        sha = git(self.repo, "rev-parse", "HEAD").decode().strip()
        _, _, index = read_handoff(self.handoff)
        index[key(icon)] = {"git": True, "etag": fingerprint(b"icon")}
        (self.handoff / "index.json").write_text(json.dumps(index))
        media = self.handoff / "media-manifest.json"
        media.write_bytes(encode([self.face, self.voice, icon]))
        raw, assets, index, bundles = release_assets(
            self.handoff, CANDIDATE, lambda _: (manifest_proof(media.read_bytes()), self.bundles))
        plan = {"missing": list(assets)}
        with patch("source_assets.SourceStore") as reader:
            reader.return_value.get.return_value = b"voice"
            with self.assertRaisesRegex(ValueError, "expected"):
                checkout_missing(self.repo, self.handoff, plan, "0"*40)
            checkout_missing(self.repo, self.handoff, {"missing": [key(icon)]}, sha)
            reader.assert_not_called()
            checkout_missing(self.repo, self.handoff, plan, sha)
            reader.return_value.get.assert_called_once_with(pin)
            self.assertFalse((self.repo/other).exists())
            store = Fake()
            update(store, self.controls, raw, assets, index, plan["missing"], self.handoff, self.repo,
                   112, 2, CANDIDATE, bundles)
            self.assertEqual(store.files["static/" + key(self.voice)], b"voice")

            # Neither an unpinned local copy nor a different release's bytes
            # may influence which objects the reader retrieves.
            reader.reset_mock()
            media.write_bytes(encode([self.face, dict(self.voice, size=7), icon]))
            with self.assertRaisesRegex(BundleError, "asset lock"):
                checkout_missing(self.repo, self.handoff, plan, sha)
            unknown = dict(self.voice, path="/voice/r1-99999999.mp3")
            (self.repo/checkout_path(unknown)).write_bytes(b"voice")
            media.write_bytes(encode([self.face, unknown, icon]))
            with self.assertRaisesRegex(BundleError, "Unpinned"):
                checkout_missing(self.repo, self.handoff, plan, sha)
            reader.assert_not_called()
