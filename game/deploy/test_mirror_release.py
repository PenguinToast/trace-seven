import base64
from contextlib import redirect_stdout
import hashlib
import io
import json
import subprocess
import unittest
from unittest.mock import patch

from mirror_release import COPY_BUDGET_SECONDS, SKOPEO, SOURCE, RegistryFailure, copy_image, mirror
from push_release import IMAGE_REPOSITORY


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


class MirrorTests(unittest.TestCase):
    @patch("mirror_release.time.monotonic", side_effect=[0, 6, 6, 6, 9.5, 9.5, 10.75])
    @patch("mirror_release.subprocess.run")
    def test_cold_mirror_times_each_phase_and_scopes_credentials(self, run, _clock):
        run.side_effect = [FAILED, OK, OK, VERIFIED]
        with redirect_stdout(io.StringIO()) as log:
            self.assertEqual(mirror(IMAGE_REPOSITORY, DIGEST, "builder", "job-token", CONFIG),
                             IMAGE_REPOSITORY + "@" + DIGEST)
        self.assertEqual(log.getvalue().splitlines(), [
            "Pulling pinned Skopeo image", "Prepare pinned Skopeo image: 6.00s",
            "Copy tested image to DigitalOcean: 3.50s", "Read and verify destination manifest: 1.25s",
        ])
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
            self.assertIn(SKOPEO, invocation.args[0])
            self.assertIn("--pull=never", invocation.args[0])
            self.assertNotIn("job-token", str(invocation.args))
            self.assertNotIn(REGISTRY_AUTH, str(invocation.args))
        dest_auth = {"registry.digitalocean.com": {"auth": REGISTRY_AUTH}}
        self.assertEqual(json.loads(copy.kwargs["input"]), {"auths": {
            "ghcr.io": {"auth": base64.b64encode(b"builder:job-token").decode("ascii")}, **dest_auth}})
        self.assertEqual(json.loads(verify.kwargs["input"]), {"auths": dest_auth})

    @patch("mirror_release.subprocess.run")
    def test_stops_on_pull_copy_inspect_or_digest_failure(self, run):
        different_bytes = subprocess.CompletedProcess([], 0, MANIFEST + b"\n")
        for results, error in [
            ([FAILED, FAILED], "pull the pinned"),
            ([OK, FAILED], "copy the tested image"),
            ([OK, OK, FAILED], "read back the mirrored manifest"),
            ([OK, OK, different_bytes], "manifest differs"),
        ]:
            with self.subTest(error=error):
                run.reset_mock()
                run.side_effect = results
                with redirect_stdout(io.StringIO()), self.assertRaisesRegex(RuntimeError, error):
                    mirror(IMAGE_REPOSITORY, DIGEST, "builder", "job-token", CONFIG)
                self.assertEqual(run.call_count, len(results))
                if results[0] is OK:
                    self.assertEqual(run.call_args_list[1].args[0][:2], ["docker", "run"])

    def test_registry_errors_return_only_known_status_and_labels(self):
        for stderr, expected in [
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
