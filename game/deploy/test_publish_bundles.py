import hashlib
from pathlib import Path
import subprocess
import unittest
from unittest.mock import patch

from bundle_image import verify_files
from publish_bundles import BUCKET, publish, r2_client, release_digests
from push_release import ApiError, IMAGE_REPOSITORY, INTENT

A = "sha256:" + "a" * 64
B = "sha256:" + "b" * 64


def files(js=b"console.log(1)\r\n", css=b"body{}\n"):
    script = hashlib.sha256(js).hexdigest()
    style = hashlib.sha256(css).hexdigest()
    html = f'<link rel="stylesheet" href="/game.css?v={style}"><script type="module" src="/game.js?v={script}"></script>'
    return {"index.html": html.encode(), "game.js": js, "game.css": css}


def control(intent=(7, A), deployed=(7, A), init=A):
    def request(method, path, token):
        assert method == "GET"
        if path == INTENT:
            return {"data": {"run": str(intent[0]), "digest": intent[1]}}
        return {
            "metadata": {"generation": 2, "annotations": {"trace7.net/release-run": str(deployed[0])}},
            "spec": {"replicas": 1, "template": {"spec": {
                "initContainers": [{"name": "init-schema", "image": IMAGE_REPOSITORY + "@" + init}],
                "containers": [{"name": "game", "image": IMAGE_REPOSITORY + "@" + deployed[1]}],
            }}},
            "status": {"observedGeneration": 2, "replicas": 1, "updatedReplicas": 1,
                       "readyReplicas": 1, "availableReplicas": 1},
        }
    return request


class BundleTests(unittest.TestCase):
    def test_html_must_reference_the_exact_image_bytes_on_the_same_host(self):
        good = files()
        self.assertEqual([b.body for b in verify_files(good)], [good["game.js"], good["game.css"]])
        for edited in (dict(good, **{"game.js": good["game.js"].replace(b"\r\n", b"\n")}),
                       dict(good, **{"index.html": good["index.html"].replace(b'"/game.css', b'"https://other/game.css')}),
                       dict(good, **{"index.html": good["index.html"].replace(b'<script ', b'<script integrity="wrong" ')}),
                       dict(good, **{"index.html": good["index.html"] * 2})):
            with self.assertRaises(ValueError):
                verify_files(edited)

    def test_refreshes_unchanged_content_and_protects_outgoing_and_candidate(self):
        js_only_change = {A: files(), B: files(js=b"console.log(2)")}
        stored = []
        self.assertEqual(publish([A, B], lambda d: verify_files(js_only_change[d]), stored.append), 3)
        self.assertEqual([x.name for x in stored].count("game.css"), 1)
        self.assertEqual({x.body for x in stored}, {b"body{}\n", b"console.log(1)\r\n", b"console.log(2)"})
        self.assertEqual(publish([A, B], lambda _: verify_files(files()), lambda _: None), 2)

    def test_no_writes_when_second_image_does_not_match_its_html(self):
        bad = dict(files(), **{"game.css": b"changed"})
        stored = []
        with self.assertRaises(ValueError):
            publish([A, B], lambda d: verify_files(files() if d == A else bad), stored.append)
        self.assertEqual(stored, [])

    def test_older_retry_skips_publication_and_each_active_run_uses_both_digests(self):
        self.assertEqual(release_digests(control(), "read", 6, B), [])
        self.assertEqual(release_digests(control(), "read", 8, B), [A, B])
        self.assertEqual(release_digests(control(), "read", 7, A), [A])
        with self.assertRaisesRegex(ValueError, "another digest"):
            release_digests(control(), "read", 7, B)
        with self.assertRaisesRegex(ValueError, "same approved digest"):
            release_digests(control(init=B), "read", 8, B)

    def test_bad_rollout_does_not_block_the_fix_and_pending_intent_is_refreshed(self):
        new = "sha256:" + "c" * 64
        def request(method, path, token):
            data = control(intent=(9, B))(method, path, token)
            data.pop("status", None)  # the previous game never became Ready
            return data
        self.assertEqual(release_digests(request, "read", 10, new), [A, B, new])
        with self.assertRaisesRegex(ValueError, "same release number"):
            release_digests(control(intent=(7, B)), "read", 8, new)
        with self.assertRaisesRegex(ValueError, "newer than the recorded intent"):
            release_digests(control(intent=(7, B), deployed=(9, A)), "read", 8, new)

    def test_transient_read_retries_but_auth_fails_immediately(self):
        for status in [503, 403]:
            calls = []
            def request(method, path, token):
                calls.append(path)
                if len(calls) == 1:
                    raise ApiError(status)
                return control()(method, path, token)
            with patch("publish_bundles.time.sleep"):
                if status == 503:
                    self.assertEqual(release_digests(request, "read", 8, B), [A, B])
                    self.assertEqual(calls.count(INTENT), 2)
                else:
                    with self.assertRaises(ApiError):
                        release_digests(request, "read", 8, B)
                    self.assertEqual(calls, [INTENT])

    def test_put_renews_each_object_and_readback_checks_the_actual_body(self):
        item = verify_files(files())[0]
        store = r2_client("a" * 32, "b" * 64)
        for body in (item.body, b"x" * len(item.body)):
            calls = []
            def curl(args, **kwargs):
                method = args[args.index("--request") + 1]
                calls.append(method)
                self.assertNotIn("b" * 64, repr(args))
                self.assertIn(b"b" * 64, kwargs["input"])
                self.assertEqual(args[-1], f"{BUCKET}/bundles/{item.digest}/{item.name}")
                if method == "PUT":
                    self.assertEqual(Path(args[args.index("--upload-file") + 1]).read_bytes(), item.body)
                    self.assertIn("x-amz-content-sha256: " + item.digest, args)
                else:
                    Path(args[args.index("--output") + 1]).write_bytes(body)
                return subprocess.CompletedProcess([], 0, b"200")
            with patch("publish_bundles.subprocess.run", side_effect=curl):
                if body != item.body:
                    with self.assertRaisesRegex(ValueError, "different bytes"):
                        store(item)
                else:
                    store(item)
            self.assertEqual(calls, ["PUT", "GET"])
