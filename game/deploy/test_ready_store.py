from pathlib import Path
import subprocess
import unittest
from unittest.mock import patch

from bundle_image import BundleError
from media_store import ENDPOINT, PRIVATE, PUBLIC, READY_KEY, READY_LIMIT, Store
from ready_record import ReadyWriteUncertain


class ReadyStoreTests(unittest.TestCase):
    def setUp(self):
        self.store = Store.__new__(Store)
        self.store.bucket = PRIVATE
        self.store.config = b'user = "fixture:fixture"\n'
        curl = patch("media_store.subprocess.run")
        self.run = curl.start()
        self.addCleanup(curl.stop)

    def respond(self, status, body=b"", etag=None, exit_code=0):
        def execute(args, *, input, **kwargs):
            self.assertEqual(args[-1], f"{ENDPOINT}/{PRIVATE}/{READY_KEY}")
            self.assertEqual(input, self.store.config)
            Path(args[args.index("--output") + 1]).write_bytes(body)
            info = str(status).encode() + (b"\n" + etag if etag is not None else b"")
            return subprocess.CompletedProcess(args, exit_code, info)
        self.run.side_effect = execute

    def test_authenticated_read_returns_exact_bytes_and_strong_etag_or_absence(self):
        self.respond(200, b'{"n":1}\n', b'"opaque-1"')
        self.assertEqual(self.store.read_ready(), (b'{"n":1}\n', '"opaque-1"'))
        self.assertIn("%{http_code}\n%header{etag}", self.run.call_args.args[0])
        self.respond(404)
        self.assertEqual(self.store.read_ready(), (None, None))
        self.respond(200, b'x' * (READY_LIMIT + 1), b'"valid"')
        with self.assertRaises(BundleError):
            self.store.read_ready()

    def test_conditional_create_replace_and_lost_race(self):
        for tag, condition in ((None, "If-None-Match: *"), ('"a:b"', 'If-Match: "a:b"')):
            for status in (200, 412):
                with self.subTest(tag=tag, status=status):
                    self.respond(status)
                    self.assertEqual(self.store.put_ready(b"record", tag), status == 200)
                    args = self.run.call_args.args[0]
                    self.assertEqual([a for a in args if a.startswith("If-")], [condition])
                    self.assertIn("Cache-Control: private, no-store", args)
                    self.assertIn("Content-Type: application/json", args)
                    self.assertEqual(args[args.index("--retry") + 1], "0")

    def test_malformed_etags_and_invalid_uploads_fail_closed(self):
        for raw_tag in (b"", b'*', b'W/"abc"', b'"x","y"', b'"ok"\r\nX: injected',
                        b'"x\x7f"', b'"' + b'x' * 257 + b'"', b'\xff'):
            self.respond(200, b"record", raw_tag)
            with self.subTest(raw_tag=raw_tag), self.assertRaises(BundleError):
                self.store.read_ready()
            self.run.reset_mock()
            with self.assertRaises(BundleError):
                self.store.put_ready(b"record", raw_tag.decode("latin1"))
            self.run.assert_not_called()
        for raw in (b"", "text", b"x" * (READY_LIMIT + 1)):
            with self.assertRaises(BundleError):
                self.store.put_ready(raw, None)
        self.run.assert_not_called()

    def test_public_and_generic_access_cannot_target_the_recovery_object(self):
        for bucket in (PRIVATE, PUBLIC):
            self.store.bucket = bucket
            with self.assertRaises(BundleError):
                self.store.get(READY_KEY, READY_LIMIT)
            with self.assertRaises(BundleError):
                self.store.create(READY_KEY, b"record", "application/json")
            with self.assertRaises(BundleError):
                self.store.request("DELETE", READY_KEY, limit=64)
        with self.assertRaises(BundleError):
            self.store.read_ready()
        with self.assertRaises(BundleError):
            self.store.put_ready(b"record", None)
        self.run.assert_not_called()

    def test_uncertain_puts_require_readback_and_credentials_fail_directly(self):
        for status, result in ((503, 0), (408, 0), (0, 28), (200, 56)):
            self.respond(status, exit_code=result)
            with self.subTest(status=status, result=result), self.assertRaises(ReadyWriteUncertain):
                self.store.put_ready(b"record", None)
        self.run.side_effect = subprocess.TimeoutExpired("curl", 155)
        with self.assertRaises(ReadyWriteUncertain):
            self.store.put_ready(b"record", None)
        for status, result in ((403, 0), (401, 0), (400, 0), (0, 60)):
            self.respond(status, exit_code=result)
            with self.subTest(status=status, result=result), self.assertRaises(BundleError):
                self.store.put_ready(b"record", None)


if __name__ == "__main__":
    unittest.main()
