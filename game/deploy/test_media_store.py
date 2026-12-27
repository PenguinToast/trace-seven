from base64 import b64encode
import hashlib
import json
from pathlib import Path
import subprocess
import unittest
from unittest.mock import patch

from bundle_image import BundleError
from media_handoff import STATIC_MIME, fingerprint
from media_store import BROWSER_CACHE, ENDPOINT, PRIVATE, PUBLIC, PUBLIC_CACHE, Store, verify_public_metadata


class MediaStoreTests(unittest.TestCase):
    def setUp(self):
        self.store = Store.__new__(Store)
        self.store.bucket = PUBLIC
        self.store.config = b'user = "fixture:fixture"\n'
        curl = patch("media_store.subprocess.run")
        self.run = curl.start()
        self.addCleanup(curl.stop)
        self.body = b"fixture\x00\xff"
        self.digest = hashlib.sha256(self.body).hexdigest()
        self.checksum = b64encode(bytes.fromhex(self.digest)).decode("ascii")
        self.key = f"static/{self.digest}.png"
        self.etag = fingerprint(self.body)
        self.headers = {
            "content-length": [str(len(self.body))], "etag": [f'"{self.etag}"'],
            "content-type": ["image/png"], "cache-control": [PUBLIC_CACHE],
            "x-amz-checksum-sha256": [self.checksum],
        }

    def test_conditional_put_stores_a_checksum_only_for_public_objects(self):
        def upload(args, **kwargs):
            self.assertEqual(Path(args[args.index("--upload-file") + 1]).read_bytes(), self.body)
            self.assertIn("If-None-Match: *", args)
            self.assertIn("x-amz-content-sha256: " + self.digest, args)
            return subprocess.CompletedProcess(args, 0, b"412")
        self.run.side_effect = upload
        self.store.create(self.key, self.body, "image/png")
        self.assertIn("x-amz-checksum-sha256: " + self.checksum, self.run.call_args.args[0])
        self.store.bucket = PRIVATE
        self.store.create(f"static-manifests/{self.digest}.json", self.body, "application/json")
        self.assertFalse(any(a.startswith("x-amz-checksum-") for a in self.run.call_args.args[0]))

    def test_only_browser_uploads_allow_compression_and_keep_legacy_reads(self):
        self.run.return_value = subprocess.CompletedProcess([], 0, b"412")
        for ext, mime in STATIC_MIME.items():
            with self.subTest(ext=ext):
                key = f"static/{self.digest}.{ext}"
                policy = BROWSER_CACHE if ext in ("css", "js", "json") else PUBLIC_CACHE
                self.store.create(key, self.body, mime)
                self.assertIn("Cache-Control: " + policy, self.run.call_args.args[0])
                verify_public_metadata(key, mime.encode(), policy.encode())
                verify_public_metadata(key, mime.encode(), PUBLIC_CACHE.encode())
                with self.assertRaises(BundleError):
                    verify_public_metadata(key, mime.encode(), (policy + ", private").encode())
                if policy == PUBLIC_CACHE:
                    with self.assertRaises(BundleError):
                        verify_public_metadata(key, mime.encode(), BROWSER_CACHE.encode())

    def head(self, headers):
        # curl writes the final response's headers as arrays, including duplicates.
        info = b"200\r\n" + json.dumps(headers, indent=2).encode()
        self.run.return_value = subprocess.CompletedProcess([], 0, info)
        return self.store.verified_head(self.key, len(self.body), self.digest, self.etag)

    def test_head_accepts_provider_checksum_and_falls_back_only_when_missing(self):
        self.assertIs(self.head(self.headers), True)
        args = self.run.call_args.args[0]
        self.assertEqual(args[-1], f"{ENDPOINT}/{PUBLIC}/{self.key}")
        self.assertIn("--head", args)
        self.assertIn("%{http_code}\n%{header_json}", args)
        self.assertIn("x-amz-checksum-mode: ENABLED", args)
        self.assertIn("x-amz-content-sha256: " + hashlib.sha256(b"").hexdigest(), args)
        self.headers["x-amz-checksum-type"] = ["FULL_OBJECT"]
        self.assertIs(self.head(self.headers), True)
        del self.headers["x-amz-checksum-sha256"]
        self.headers["x-amz-meta-sha256"] = [self.digest]
        self.assertIs(self.head(self.headers), False)
        del self.headers["etag"]
        with self.assertRaises(BundleError):
            self.head(self.headers)

    def test_head_rejects_wrong_or_ambiguous_metadata(self):
        for name, values in (
            ("content-type", ["application/octet-stream"]), ("cache-control", ["no-store"]),
            ("content-length", ["1"]), ("etag", [self.etag]), ("etag", ['"' + "0" * 32 + '"']),
            ("x-amz-checksum-sha256", [""]), ("x-amz-checksum-sha256", [b64encode(bytes(32)).decode()]),
            ("x-amz-checksum-sha256", [self.checksum, self.checksum]), ("x-amz-checksum-type", ["COMPOSITE"]),
        ):
            with self.subTest(name=name, values=values), self.assertRaises(BundleError):
                self.head({**self.headers, name: values})

    def test_head_rejects_transport_errors_and_invalid_targets(self):
        for code, info in ((28, b"200\n{}"), (0, b"404"), (0, b"200\n{")):
            self.run.return_value = subprocess.CompletedProcess([], code, info)
            with self.subTest(code=code, info=info), self.assertRaises(BundleError):
                self.store.verified_head(self.key, len(self.body), self.digest, self.etag)
        self.run.reset_mock()
        for key in (self.key + "/bad", "static/" + "0" * 64 + ".png"):
            with self.assertRaises(BundleError):
                self.store.verified_head(key, len(self.body), self.digest, self.etag)
        self.store.bucket = PRIVATE
        with self.assertRaises(BundleError):
            self.store.verified_head(self.key, len(self.body), self.digest, self.etag)
        self.run.assert_not_called()


if __name__ == "__main__":
    unittest.main()
