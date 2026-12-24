import base64
from contextlib import redirect_stdout
import hashlib
import io
import json
import subprocess
import unittest
from unittest.mock import call, patch

from mirror_release import COPY_BUDGET_SECONDS, SKOPEO, SOURCE, RegistryFailure, copy_image, mirror
from push_release import IMAGE_REPOSITORY
from registry_usage import CATALOG, REGISTRY, ROOT, pending_cleanup, registry_read_only


MANIFEST = b'{"schemaVersion":2,"manifests":[]}'
DIGEST = "sha256:" + hashlib.sha256(MANIFEST).hexdigest()
REGISTRY_AUTH = base64.b64encode(b"writer:test-credential").decode("ascii")
CONFIG = json.dumps({"auths": {
    "registry.digitalocean.com": {"auth": REGISTRY_AUTH},
    "elsewhere.invalid": {"auth": "secret-from-another-registry"},
}})
OK = subprocess.CompletedProcess([], 0)
FAILED = subprocess.CompletedProcess([], 1)
VERIFIED = subprocess.CompletedProcess([], 0, MANIFEST)
QUOTA = subprocess.CompletedProcess([], 1, stderr=(
    b"writing blob: initiating layer upload: denied: exceeds your storage quota\n::error::untrusted"))


class MirrorTests(unittest.TestCase):
    def setUp(self):
        lock = patch("mirror_release.registry_read_only", return_value=False)
        self.read_only = lock.start()
        self.addCleanup(lock.stop)

    @patch("registry_usage.read_registry")
    def test_lock_requires_the_named_registry_and_a_boolean(self, read):
        for name, flag, expected in [(REGISTRY, True, True), (REGISTRY, False, False),
                                     ("other", True, None), (REGISTRY, "true", None), (REGISTRY, 1, None)]:
            read.return_value = {"registry": {"name": name, "read_only": flag}}
            self.assertIs(registry_read_only(b"writer"), expected)
            self.assertEqual(read.call_args, call(ROOT, b"writer"))
        read.side_effect = TimeoutError()
        self.assertIsNone(registry_read_only(b"writer"))

    @patch("mirror_release.pending_cleanup", return_value=True)
    @patch("mirror_release.time.sleep")
    @patch("mirror_release.subprocess.run")
    def test_collection_between_quota_attempts_pauses_writes_and_keeps_the_same_digest(self, run, sleep, pending):
        now = [0]
        def wait(seconds):
            now[0] += seconds
        sleep.side_effect = wait
        self.read_only.side_effect = [False] + [True] * 17 + [False]
        run.side_effect = [OK, QUOTA, OK, VERIFIED]
        with patch("mirror_release.time.monotonic", side_effect=lambda: now[0]), redirect_stdout(io.StringIO()):
            mirror(IMAGE_REPOSITORY, DIGEST, "builder", "job-token", CONFIG)
        self.assertEqual(now[0], 18 * 60)
        self.assertEqual(self.read_only.call_args_list, [call(b"test-credential")] * 19)
        pending.assert_called_once()
        _, first, last, verify = run.call_args_list
        self.assertEqual(first, last)
        self.assertIn("--raw", verify.args[0])

    @patch("mirror_release.time.sleep")
    @patch("mirror_release.run_skopeo")
    def test_lock_cannot_reset_the_total_budget_or_resume_on_unknown_state(self, run, sleep):
        self.read_only.return_value = True
        now = [0]
        def wait(seconds):
            now[0] += seconds
        sleep.side_effect = wait
        with patch("mirror_release.time.monotonic", side_effect=lambda: now[0]), redirect_stdout(io.StringIO()), \
                self.assertRaisesRegex(RuntimeError, "read-only"):
            copy_image(SOURCE, IMAGE_REPOSITORY, b"test-only", registry_password=b"writer")
        self.assertLessEqual(now[0], 3600)
        self.assertGreater(now[0], 3500)
        self.read_only.side_effect = [True, None]
        with redirect_stdout(io.StringIO()), self.assertRaisesRegex(RuntimeError, "writable"):
            copy_image(SOURCE, IMAGE_REPOSITORY, b"test-only", registry_password=b"writer")
        run.assert_not_called()

    @patch("registry_usage.read_registry")
    def test_gap_uses_all_manifests_and_counts_shared_layers_once(self, read):
        layer = {"digest": "sha256:" + "a" * 64, "compressed_size_bytes": 10485760}
        def manifest(char):
            digest = "sha256:" + char * 64
            return dict(registry_name=REGISTRY, repository="netrunner", digest=digest, tags=[],
                        blobs=[layer, {"digest": digest, "compressed_size_bytes": 500}])

        a, b = manifest("b"), manifest("c")
        a["tags"] = ["release"]
        root = dict(registry=dict(name=REGISTRY, storage_usage_bytes=12582912),
                    subscription=dict(tier=dict(included_repositories=1, included_storage_bytes=13107200)))
        catalog = dict(manifests=[a, b], meta={"total": 2})

        def check():
            read.side_effect = [root, catalog]
            with redirect_stdout(io.StringIO()):
                return pending_cleanup(b"writer")

        self.assertTrue(check())
        self.assertEqual(read.call_args_list, [call(ROOT, b"writer"), call(CATALOG, b"writer")])
        for item, updates in [
            (root["registry"], {"name": "other"}), (root["registry"], {"storage_usage_bytes": 10486760}),
            (root["subscription"]["tier"], {"included_repositories": 2}), (catalog, {"meta": {"total": 3}}),
            (catalog, {"links": {"pages": {"next": "https://elsewhere.invalid"}}}),
            (catalog, {"manifests": [a, a]}), (b, {"blobs": [layer]}),
            (b, {"blobs": [dict(layer, compressed_size_bytes=2), b["blobs"][1]]}),
            (b, {"repository": "other"}), (b, {"blobs": None}),
        ]:
            with self.subTest(updates=updates), patch.dict(item, updates):
                self.assertFalse(check())
        read.side_effect = TimeoutError()
        self.assertFalse(pending_cleanup(b"writer"))

    @patch("registry_usage.http.client.HTTPSConnection")
    def test_meter_does_not_forward_credentials_on_redirect(self, connect):
        conn = connect.return_value
        conn.getresponse.return_value.status = 302
        self.assertFalse(pending_cleanup(b"disposable"))
        connect.assert_called_once_with("api.digitalocean.com", timeout=8)
        conn.request.assert_called_once_with("GET", ROOT, headers={"Authorization": b"Bearer disposable"})
        conn.close.assert_called_once()

    @patch("mirror_release.pending_cleanup", return_value=True)
    @patch("mirror_release.time.sleep")
    @patch("mirror_release.subprocess.run")
    def test_quota_with_unreferenced_storage_reuses_pin_and_requires_readback(self, run, sleep, evidence):
        now = [0]
        def wait(seconds):
            now[0] += seconds
        sleep.side_effect = wait
        run.side_effect = [OK, QUOTA, QUOTA, QUOTA, OK, VERIFIED]
        with patch("mirror_release.time.monotonic", side_effect=lambda: now[0]), redirect_stdout(io.StringIO()) as log:
            self.assertEqual(mirror(IMAGE_REPOSITORY, DIGEST, "builder", "job-token", CONFIG),
                             IMAGE_REPOSITORY + "@" + DIGEST)
        self.assertEqual(evidence.call_args_list, [call(b"test-credential")] * 3)
        self.assertEqual(sleep.call_args_list, [call(60), call(120), call(180)])
        _, first, second, third, last, verify = run.call_args_list
        self.assertEqual([second, third, last], [first] * 3)
        self.assertIn("--raw", verify.args[0])
        self.assertNotIn("untrusted", log.getvalue())
        self.assertNotIn("job-token", log.getvalue())
        self.assertNotIn("test-credential", log.getvalue())
        run.side_effect = [OK, QUOTA, OK, subprocess.CompletedProcess([], 0, MANIFEST + b"\n")]
        with redirect_stdout(io.StringIO()), self.assertRaisesRegex(RuntimeError, "manifest differs"):
            mirror(IMAGE_REPOSITORY, DIGEST, "builder", "job-token", CONFIG)

    @patch("mirror_release.time.sleep")
    @patch("mirror_release.run_skopeo")
    @patch("mirror_release.pending_cleanup", return_value=False)
    def test_quota_needs_both_destination_evidence_and_pending_deletions(self, pending, run, sleep):
        run.return_value = QUOTA
        with self.assertRaisesRegex(RegistryFailure, "QUOTA_EXCEEDED, DENIED"):
            copy_image(SOURCE, IMAGE_REPOSITORY, b"test-only", registry_password=b"writer")
        pending.assert_called_once_with(b"writer")
        pending.reset_mock()
        pending.return_value = True
        for detail in [b"writing manifest: HTTP 403 denied", b"reading blob at ghcr.io: quota exceeded",
                       b"writing blob: HTTP 401 quota exceeded", b"writing manifest: quota exceeded: invalid token",
                       b"writing blob: quota exceeded: insufficient_scope", b"writing blob: quota exceeded: rate limited",
                       b"at destination: denied: quota exceeded\nnew level=fatal msg=unauthorized"]:
            with self.subTest(detail=detail), self.assertRaises(RegistryFailure):
                run.return_value = subprocess.CompletedProcess([], 1, stderr=detail)
                copy_image(SOURCE, IMAGE_REPOSITORY, b"test-only", registry_password=b"writer")
        pending.assert_not_called()
        sleep.assert_not_called()

    @patch("mirror_release.pending_cleanup", side_effect=[True, False])
    @patch("mirror_release.time.sleep")
    @patch("mirror_release.run_skopeo", return_value=QUOTA)
    def test_new_quota_rejection_stops_when_the_meter_catches_up(self, run, sleep, pending):
        with redirect_stdout(io.StringIO()), self.assertRaises(RegistryFailure):
            copy_image(SOURCE, IMAGE_REPOSITORY, b"test-only", registry_password=b"writer")
        self.assertEqual(run.call_count, 2)
        sleep.assert_called_once_with(60)

    @patch("mirror_release.QUOTA_BUDGET_SECONDS", 400)
    @patch("mirror_release.pending_cleanup", return_value=True)
    @patch("mirror_release.time.sleep")
    @patch("mirror_release.run_skopeo")
    def test_interleaved_quota_and_maintenance_cannot_reset_the_clock(self, run, sleep, pending):
        locked = subprocess.CompletedProcess([], 1, stderr=b"writing manifest: registry in maintenance")
        run.side_effect = [QUOTA, locked, QUOTA, QUOTA, QUOTA]
        now = [0]
        def wait(seconds):
            now[0] += seconds
        sleep.side_effect = wait
        with patch("mirror_release.time.monotonic", side_effect=lambda: now[0]), redirect_stdout(io.StringIO()), \
                self.assertRaisesRegex(RuntimeError, "quota outlasted"):
            copy_image(SOURCE, IMAGE_REPOSITORY, b"test-only", registry_password=b"writer")
        self.assertEqual(sleep.call_args_list, [call(60), call(30), call(120), call(180)])
        self.assertEqual(run.call_args.kwargs["timeout"], 10)

    @patch("mirror_release.subprocess.run")
    def test_cold_mirror_pins_the_image_and_scopes_credentials(self, run):
        run.side_effect = [FAILED, OK, OK, VERIFIED]
        with redirect_stdout(io.StringIO()) as log:
            self.assertEqual(mirror(IMAGE_REPOSITORY, DIGEST, "builder", "job-token", CONFIG),
                             IMAGE_REPOSITORY + "@" + DIGEST)
        for phase in ("Prepare", "Copy", "Read and verify"):
            self.assertRegex(log.getvalue(), rf"(?m)^{phase} .*: \d+\.\d+s$")
        for secret in ("job-token", REGISTRY_AUTH, "secret-from-another-registry"):
            self.assertNotIn(secret, log.getvalue())
        lookup, pull, copy, verify = run.call_args_list
        self.assertEqual(lookup.args[0], ["docker", "image", "inspect", SKOPEO])
        self.assertEqual(pull.args[0], ["docker", "pull", SKOPEO])
        self.assertNotIn("input", lookup.kwargs)
        self.assertNotIn("input", pull.kwargs)
        destination = "docker://" + IMAGE_REPOSITORY + ":" + DIGEST.replace(":", "-")
        self.assertEqual(copy.args[0][-7:], [
            "copy", "--all", "--preserve-digests", "--retry-times", "3",
            "docker://" + SOURCE + "@" + DIGEST, destination,
        ])
        self.assertEqual(verify.args[0][-5:], ["inspect", "--retry-times", "3", "--raw", destination])
        for invocation in [copy, verify]:
            self.assertEqual(invocation.args[0][:2], ["docker", "run"])
            self.assertIn(SKOPEO, invocation.args[0])
            self.assertIn("--pull=never", invocation.args[0])
            self.assertNotIn("job-token", str(invocation.args))
            self.assertNotIn(REGISTRY_AUTH, str(invocation.args))
        dest_auth = {"registry.digitalocean.com": {"auth": REGISTRY_AUTH}}
        self.assertEqual(json.loads(copy.kwargs["input"]), {"auths": {
            "ghcr.io": {"auth": base64.b64encode(b"builder:job-token").decode("ascii")}, **dest_auth}})
        self.assertEqual(json.loads(verify.kwargs["input"]), {"auths": dest_auth})

    def test_registry_errors_return_only_known_status_and_labels(self):
        for stderr, expected in [
            (None, "unclassified registry error"),
            (b"invalid status code from registry 403 (Forbidden): quota exceeded", "HTTP 403, QUOTA_EXCEEDED, DENIED"),
            (b'{"code":"TOOMANYREQUESTS","detail":"job-token"}', "TOOMANYREQUESTS"),
            (b"unauthorized: authentication required", "UNAUTHORIZED"),
            (b"received unexpected HTTP status: 503 Service Unavailable", "HTTP 503, UNAVAILABLE"),
            (b"writing manifest: 507 Insufficient Storage", "HTTP 507, QUOTA_EXCEEDED"),
            (b"unexpected status code: 413", "HTTP 413"),
            (b"HTTP/1.1 404: MANIFEST_UNKNOWN", "HTTP 404, MANIFEST_UNKNOWN"),
            (b"StatusCode: 400, BLOB_UPLOAD_INVALID", "HTTP 400, BLOB_UPLOAD_INVALID"),
            (b'level=warning msg="HTTP 503 Service Unavailable"\ntime=t level=fatal msg="i/o timeout"',
             "TIMEOUT"),
            (b"server returned arbitrary text 4294967295 and \xff::warning::bad", "unclassified registry error"),
        ]:
            with self.subTest(expected=expected):
                self.assertEqual(str(RegistryFailure("Copy failed", stderr)), f"Copy failed ({expected}).")

    @patch("mirror_release.time.sleep")
    @patch("mirror_release.subprocess.run")
    def test_resumes_copy_after_maintenance_then_checks_actual_digest(self, run, sleep):
        failure = subprocess.CompletedProcess([], 1, stderr=b"writing manifest: registry is temporarily read-only")
        run.side_effect = [OK, failure, OK, VERIFIED]
        with redirect_stdout(io.StringIO()):
            self.assertEqual(mirror(IMAGE_REPOSITORY, DIGEST, "builder", "job-token", CONFIG),
                             IMAGE_REPOSITORY + "@" + DIGEST)
        sleep.assert_called_once_with(30)
        _, before, after, verify = run.call_args_list
        self.assertEqual(before.args[0][-7:], after.args[0][-7:])
        self.assertEqual(before.kwargs["input"], after.kwargs["input"])
        self.assertIn("--raw", verify.args[0])
        run.side_effect = [OK, failure, OK, subprocess.CompletedProcess([], 0, MANIFEST + b"\n")]
        with redirect_stdout(io.StringIO()), self.assertRaisesRegex(RuntimeError, "manifest differs"):
            mirror(IMAGE_REPOSITORY, DIGEST, "builder", "job-token", CONFIG)

    @patch("mirror_release.time.sleep")
    @patch("mirror_release.run_skopeo")
    def test_only_explicit_destination_maintenance_allows_another_copy(self, run, sleep):
        for detail in [
            b"writing manifest: HTTP 403 Forbidden",
            b"at destination: HTTP 503 Service Unavailable",
            b"writing blob: HTTP 405 Method Not Allowed",
            b"writing blob: open cache: read-only file system",
            b"at destination: provided registry credential is read-only",
            b"writing manifest: registry read-only access token",
            b"reading manifest at ghcr.io: registry is under maintenance",
            b"writing manifest: registry is read-only: insufficient_scope",
            b"writing manifest: registry is read-only: token expired",
            b"writing manifest: registry is read-only: exceeded storage quota",
            b"writing manifest: HTTP 401: registry is read-only",
            b'level=warning msg="writing blob: registry is read-only"\ntime=t level=fatal msg="denied"',
        ]:
            with self.subTest(detail=detail):
                run.reset_mock()
                run.return_value = subprocess.CompletedProcess([], 1, stderr=detail)
                with self.assertRaises(RegistryFailure):
                    copy_image(SOURCE, IMAGE_REPOSITORY, b"test-only")
                run.assert_called_once()
                sleep.assert_not_called()

    @patch("mirror_release.time.monotonic", side_effect=[0, 215, 245, 275])
    @patch("mirror_release.time.sleep")
    @patch("mirror_release.run_skopeo")
    def test_maintenance_retries_share_one_wall_clock_budget(self, run, sleep, _clock):
        run.return_value = subprocess.CompletedProcess([], 1, stderr=(
            b"writing blob: HTTP 403 denied: garbage collection in progress\n::error::untrusted"
        ))
        with redirect_stdout(io.StringIO()) as log, self.assertRaisesRegex(RuntimeError, "maintenance outlasted"):
            copy_image(SOURCE, IMAGE_REPOSITORY, b"test-only")
        sleep.assert_called_once_with(30)
        self.assertNotIn("untrusted", log.getvalue())
        self.assertEqual(len(run.call_args_list), 2)
        for call, remaining in zip(run.call_args_list, [COPY_BUDGET_SECONDS, 55]):
            self.assertEqual(call.args[0][:2], ["--command-timeout", f"{remaining}s"])
            self.assertEqual(call.kwargs["timeout"], remaining)

    @patch("mirror_release.time.sleep")
    @patch("mirror_release.run_skopeo")
    def test_client_timeout_is_sanitized_and_stops_the_copy(self, run, sleep):
        run.side_effect = subprocess.TimeoutExpired("sensitive subprocess details", COPY_BUDGET_SECONDS)
        with self.assertRaisesRegex(RuntimeError, "^The registry copy exceeded its time budget\\.$"):
            copy_image(SOURCE, IMAGE_REPOSITORY, b"test-only")
        sleep.assert_not_called()

    @patch("mirror_release.subprocess.run")
    def test_registry_failures_identify_phase_without_emitting_credentials_or_server_response(self, run):
        body = (b"HTTP/1.1 401: UNAUTHORIZED\nAuthorization: Bearer job-token\n"
                b"Location: https://elsewhere.invalid/?secret=" + REGISTRY_AUTH.encode()
                + b'\n::error::attacker supplied text')
        failed = subprocess.CompletedProcess([], 1, b"server-provided bytes", body)
        for phase, results in [("pull the pinned Skopeo image from GHCR", [FAILED, failed]),
                               ("copy the tested image", [OK, failed]),
                               ("read back the mirrored manifest", [OK, OK, failed])]:
            with self.subTest(phase=phase):
                run.reset_mock()
                run.side_effect = results
                with redirect_stdout(io.StringIO()) as log, self.assertRaises(RuntimeError) as caught:
                    mirror(IMAGE_REPOSITORY, DIGEST, "builder", "job-token", CONFIG)
                self.assertEqual(str(caught.exception), f"Unable to {phase} (HTTP 401, UNAUTHORIZED).")
                self.assertEqual(run.call_count, len(results))
                self.assertEqual(run.call_args.kwargs["stderr"], subprocess.PIPE)
                for private in ["job-token", REGISTRY_AUTH, "::error::", "elsewhere.invalid", "server-provided"]:
                    self.assertNotIn(private, log.getvalue())

    @patch("mirror_release.subprocess.run")
    def test_rejects_other_registries_repositories_and_tags_before_transfer(self, run):
        for repo, digest in [(IMAGE_REPOSITORY.replace("trace-seven-production", "other"), DIGEST),
                             ("registry.digitalocean.com.example.invalid/trace-seven-production/netrunner", DIGEST),
                             (IMAGE_REPOSITORY, "sha256:latest"), (IMAGE_REPOSITORY, DIGEST.upper())]:
            with self.subTest(repo=repo, digest=digest), self.assertRaises(ValueError):
                mirror(repo, digest, "builder", "job-token", CONFIG)
        run.assert_not_called()
