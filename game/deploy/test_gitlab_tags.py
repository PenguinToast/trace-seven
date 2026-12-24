import base64
import hashlib
import json
from types import SimpleNamespace
import unittest
from unittest.mock import call, patch

from gitlab_tags import INDEX, Pins


AUTH = base64.b64encode(b"writer:private").decode()
CONFIG = json.dumps({"auths": {"registry.gitlab.com": {"auth": AUTH}, "other": {"auth": "unused"}}})
TOKEN = "test.access.token"
PROJECT = "penguintoast/trace-seven-registry"
PATH = f"/v2/{PROJECT}/manifests/"
RAW = json.dumps({"schemaVersion": 2, "mediaType": INDEX, "manifests": [
    {"digest": "sha256:" + "a" * 64}, {"digest": "sha256:" + "b" * 64},
]}, indent=2).encode() + b"\n"
DIGEST = "sha256:" + hashlib.sha256(RAW).hexdigest()
OTHER = "sha256:" + hashlib.sha256(RAW.strip()).hexdigest()


def response(status, raw=b"", digest=None, media=INDEX):
    headers = {"Content-Type": media, "Docker-Content-Digest": digest, "Location": "https://other.invalid"}
    return SimpleNamespace(status=status, read=lambda limit: raw[:limit], getheader=headers.get)


LOGIN = response(200, json.dumps({"token": TOKEN}).encode())
EXISTING = response(200, RAW, DIGEST)
SAVED = response(201, digest=DIGEST)


class GitLabPinTests(unittest.TestCase):
    def setUp(self):
        https = patch("gitlab_tags.http.client.HTTPSConnection")
        sleep = patch("gitlab_tags.time.sleep")
        self.connect = https.start()
        self.addCleanup(https.stop)
        self.sleep = sleep.start()
        self.addCleanup(sleep.stop)
        self.conn = self.connect.return_value

    def test_scoped_auth_and_exact_existing_index_are_used_for_all_four_pins(self):
        pins = Pins(CONFIG)
        self.conn.getresponse.side_effect = [LOGIN] + [EXISTING, SAVED, EXISTING] * 4
        calls = [call("GET", f"/jwt/auth?service=container_registry&scope=repository:{PROJECT}:pull,push",
                      body=None, headers={"Authorization": "Basic " + AUTH})]
        bearer = {"Authorization": "Bearer " + TOKEN}
        for tag in ("pin-live", "pin-rollback", "pin-pending", "pin-pending-next"):
            self.assertIsNone(pins.set(tag, DIGEST))
            calls.extend([
                call("GET", PATH + DIGEST, body=None, headers={**bearer, "Accept": INDEX}),
                call("PUT", PATH + tag, body=RAW, headers={**bearer, "Content-Type": INDEX}),
                call("GET", PATH + tag, body=None, headers={**bearer, "Accept": INDEX}),
            ])
        self.assertEqual(self.connect.call_args_list, [call("gitlab.com", timeout=12)]
                         + [call("registry.gitlab.com", timeout=12)] * 12)
        self.assertEqual(self.conn.request.call_args_list, calls)
        self.assertEqual(self.conn.close.call_count, len(calls))

    def test_unsupported_references_and_bad_credentials_make_no_requests(self):
        pins = Pins(CONFIG)
        for tag in ("latest", "pin-live/../sha", "pin-live\n", DIGEST, "main-456-" + "a" * 40):
            with self.assertRaises(ValueError):
                pins.read(tag)
            with self.assertRaises(ValueError):
                pins.set(tag, DIGEST)
        for digest in ("pin-pending", DIGEST.upper(), DIGEST + "/blobs", "sha256:123"):
            with self.assertRaises(ValueError):
                pins.set("pin-live", digest)
        for config in ("private", CONFIG.replace(AUTH, "private!"), CONFIG.replace("registry.gitlab.com", "other")):
            with self.assertRaisesRegex(ValueError, "^Invalid GitLab registry credentials\\.$"):
                Pins(config)
        self.connect.assert_not_called()

    def test_only_verified_indexes_from_this_repository_can_be_written(self):
        for item in [
            response(404), response(307), response(200, RAW, None), response(200, RAW, OTHER),
            response(200, RAW.strip(), OTHER), response(200, RAW, DIGEST, "application/json"),
            response(200, b"{}", "sha256:" + hashlib.sha256(b"{}").hexdigest()),
            response(200, b"x" * 1_048_577),
        ]:
            self.conn.reset_mock()
            self.conn.getresponse.side_effect = [LOGIN, item]
            with self.assertRaises(RuntimeError):
                Pins(CONFIG).set("pin-live", DIGEST)
            self.assertEqual([c.args[0] for c in self.conn.request.call_args_list], ["GET", "GET"])
        self.sleep.assert_not_called()

    def test_failed_or_uncertain_write_is_never_repeated_and_readback_is_mandatory(self):
        for replies in [
            [response(307)], [response(503)], [TimeoutError("private")],
            [SAVED, response(404)], [SAVED, response(200, RAW.strip(), OTHER)],
            [response(201, digest=OTHER), EXISTING],
        ]:
            self.conn.reset_mock()
            self.conn.getresponse.side_effect = [LOGIN, EXISTING, *replies]
            with self.assertRaises(RuntimeError) as failure:
                Pins(CONFIG).set("pin-pending-next", DIGEST)
            self.assertNotIn("private", str(failure.exception))
            self.assertEqual(sum(c.args[0] == "PUT" for c in self.conn.request.call_args_list), 1)
        self.sleep.assert_not_called()

    def test_missing_pins_bad_auth_and_redirects_fail_closed_without_logging_secrets(self):
        for replies in [
            [response(302)], [response(401, b"private")], [response(200, b'{"token":"private\\n"}')],
            [response(200, b"private")], [response(200, b"x" * 65_537)],
            [LOGIN, response(404)], [LOGIN, response(307)], [LOGIN, OSError("private")],
        ]:
            self.conn.reset_mock()
            self.conn.getresponse.side_effect = replies
            with self.assertRaises(RuntimeError) as failure:
                Pins(CONFIG).read("pin-rollback")
            self.assertEqual(self.conn.request.call_count, len(replies))
            for secret in ("private", TOKEN, AUTH, "other.invalid"):
                self.assertNotIn(secret, str(failure.exception))
        self.sleep.assert_not_called()

    @patch("gitlab_tags.time.monotonic", side_effect=[0, 301, 302])
    def test_only_transient_reads_retry_and_long_rollouts_refresh_authorization(self, _):
        pins = Pins(CONFIG)
        self.conn.getresponse.side_effect = [LOGIN, response(429), TimeoutError(), EXISTING,
                                             LOGIN, EXISTING, *[response(503)] * 3]
        self.assertEqual(pins.read("pin-live"), DIGEST)
        self.assertEqual(pins.read("pin-live"), DIGEST)
        with self.assertRaisesRegex(RuntimeError, "HTTP 503"):
            pins.read("pin-live")
        self.assertEqual(self.sleep.call_args_list, [call(1), call(2)] * 2)
        self.assertEqual([c.args[0] for c in self.connect.call_args_list].count("gitlab.com"), 2)
