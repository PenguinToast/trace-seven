import base64
from contextlib import redirect_stdout
import hashlib
import io
import json
import os
import subprocess
import time
import unittest
from unittest.mock import call, patch

from mirror_release import MIRROR_BUDGET_SECONDS, SKOPEO, SOURCE, RegistryFailure, main, mirror, transfer
from push_release import IMAGE_REPOSITORY


MANIFEST = b'{"schemaVersion":2,"manifests":[]}'
DIGEST = "sha256:" + hashlib.sha256(MANIFEST).hexdigest()
COMMIT = "0123456789abcdef" * 2 + "01234567"
REGISTRY_AUTH = base64.b64encode(b"writer:test-credential").decode("ascii")
CONFIG = json.dumps({"auths": {
    "registry.gitlab.com": {"auth": REGISTRY_AUTH, "identitytoken": "discard"},
    "elsewhere.invalid": {"auth": "secret-from-another-registry"},
    "ghcr.io": {"auth": "discard"},
}, "credsStore": "discard"})
ENV = {
    "TRACE7_GITLAB_IMAGE_REPOSITORY": IMAGE_REPOSITORY, "RELEASE_DIGEST": DIGEST,
    "GITHUB_ACTOR": "builder", "GHCR_PULL_TOKEN": "job-token", "TRACE7_GITLAB_PUSH_JSON": CONFIG,
    "GITHUB_RUN_NUMBER": "456", "GITHUB_SHA": COMMIT, "GITHUB_RUN_ATTEMPT": "2",
}
OK = subprocess.CompletedProcess([], 0)
FAILED = subprocess.CompletedProcess([], 1)
VERIFIED = subprocess.CompletedProcess([], 0, MANIFEST)
MISSING = subprocess.CompletedProcess([], 1, stderr=b"reading manifest: manifest unknown")


def publish(repository=IMAGE_REPOSITORY, digest=DIGEST, *, run="456", commit=COMMIT):
    return mirror(repository, digest, "builder", "job-token", CONFIG, run=run, commit=commit)


class MirrorTests(unittest.TestCase):
    @patch("mirror_release.subprocess.run")
    def test_cold_mirror_pins_the_image_and_scopes_credentials(self, run):
        results = iter([FAILED, OK, MISSING, OK, VERIFIED, VERIFIED])

        def invoke(*args, **kwargs):
            self.assertNotIn("GHCR_PULL_TOKEN", os.environ)
            self.assertNotIn("TRACE7_GITLAB_PUSH_JSON", os.environ)
            return next(results)
        run.side_effect = invoke
        with patch.dict(os.environ, ENV, clear=True), redirect_stdout(io.StringIO()) as log:
            main()
        self.assertIn("Verified mirror: " + IMAGE_REPOSITORY + "@" + DIGEST, log.getvalue())
        for phase in ("Prepare", "Copy", "Read and verify"):
            self.assertRegex(log.getvalue(), rf"(?m)^{phase} .*: \d+\.\d+s$")
        for secret in ("job-token", REGISTRY_AUTH, "secret-from-another-registry"):
            self.assertNotIn(secret, log.getvalue())
        lookup, pull, preflight, copy, tag, digest = run.call_args_list
        self.assertEqual(lookup.args[0], ["docker", "image", "inspect", SKOPEO])
        self.assertEqual(pull.args[0], ["docker", "pull", SKOPEO])
        self.assertNotIn("input", lookup.kwargs)
        self.assertNotIn("input", pull.kwargs)
        destination = "docker://" + IMAGE_REPOSITORY + ":main-456-" + COMMIT
        self.assertEqual(copy.args[0][-7:], [
            "copy", "--all", "--preserve-digests", "--retry-times", "0",
            "docker://" + SOURCE + "@" + DIGEST, destination,
        ])
        dest_auth = {"registry.gitlab.com": {"auth": REGISTRY_AUTH}}
        self.assertEqual(json.loads(copy.kwargs["input"]), {"auths": {
            "ghcr.io": {"auth": base64.b64encode(b"builder:job-token").decode("ascii")}, **dest_auth}})
        pinned = "docker://" + IMAGE_REPOSITORY + "@" + DIGEST
        for invocation, ref in [(preflight, destination), (tag, destination), (digest, pinned)]:
            self.assertEqual(invocation.args[0][-5:], ["inspect", "--retry-times", "0", "--raw", ref])
            self.assertEqual(json.loads(invocation.kwargs["input"]), {"auths": dest_auth})
        for invocation in [preflight, copy, tag, digest]:
            args = invocation.args[0]
            self.assertEqual(args[:2], ["docker", "run"])
            for option in [SKOPEO, "--pull=never", "--read-only", "--tmpfs", "--cap-drop=ALL"]:
                self.assertIn(option, args)
            self.assertNotIn("job-token", str(args))
            self.assertNotIn(REGISTRY_AUTH, str(args))
            self.assertLessEqual(invocation.kwargs["timeout"], MIRROR_BUDGET_SECONDS)

    @patch("mirror_release.subprocess.run")
    def test_rejects_other_registries_repositories_and_tags_before_transfer(self, run):
        for repo, digest in [(IMAGE_REPOSITORY + "-other", DIGEST), (SOURCE, DIGEST),
                             ("registry.gitlab.com.example.invalid/project/image", DIGEST),
                             (IMAGE_REPOSITORY, "sha256:latest"), (IMAGE_REPOSITORY, DIGEST.upper())]:
            with self.subTest(repo=repo, digest=digest), self.assertRaises(ValueError):
                publish(repo, digest)
        for number in ["0", "01", "+1", "-1", "1\n", "latest", "9" * 19]:
            with self.subTest(number=number), self.assertRaises(ValueError):
                publish(run=number)
        for sha in [COMMIT[:7], COMMIT.upper(), COMMIT + "\n", "x" * 40, "main", DIGEST]:
            with self.subTest(sha=sha), self.assertRaises(ValueError):
                publish(commit=sha)
        run.assert_not_called()

    @patch("mirror_release.subprocess.run")
    def test_repeated_run_reuses_the_same_digest_and_never_overwrites_a_different_one(self, run):
        run.side_effect = [OK, VERIFIED, VERIFIED, VERIFIED]
        with redirect_stdout(io.StringIO()):
            self.assertEqual(publish(), IMAGE_REPOSITORY + "@" + DIGEST)
        _, preflight, tag, digest = run.call_args_list
        self.assertEqual(preflight.args[0][-1], tag.args[0][-1])
        self.assertTrue(digest.args[0][-1].endswith("@" + DIGEST))
        self.assertTrue(all("copy" not in invocation.args[0] for invocation in run.call_args_list))
        for response in [subprocess.CompletedProcess([], 0, b"different manifest"),
                         subprocess.CompletedProcess([], 1, stderr=b"HTTP 404 Not Found"),
                         subprocess.CompletedProcess([], 1, stderr=b"HTTP 403: MANIFEST_UNKNOWN"),
                         subprocess.CompletedProcess([], 1, stderr=b"HTTP 404: MANIFEST_UNKNOWN denied")]:
            with self.subTest(response=response):
                run.reset_mock()
                run.side_effect = [OK, response]
                with self.assertRaises(RuntimeError), redirect_stdout(io.StringIO()):
                    publish()
                self.assertEqual(run.call_count, 2)

    @patch("mirror_release.time.sleep")
    @patch("mirror_release.subprocess.run")
    def test_uncertain_write_rechecks_the_tag_before_any_repeat_copy(self, run, sleep):
        lost = subprocess.CompletedProcess([], 1, stderr=b"connection reset by peer")
        run.side_effect = [OK, MISSING, lost, VERIFIED, VERIFIED, VERIFIED]
        with redirect_stdout(io.StringIO()):
            self.assertEqual(publish(), IMAGE_REPOSITORY + "@" + DIGEST)
        sleep.assert_called_once_with(2)
        self.assertEqual(sum("copy" in invocation.args[0] for invocation in run.call_args_list), 1)
        run.reset_mock()
        run.side_effect = [OK, MISSING, lost, subprocess.CompletedProcess([], 0, b"different manifest")]
        with redirect_stdout(io.StringIO()), self.assertRaisesRegex(RuntimeError, "tag manifest differs"):
            publish()
        self.assertEqual(sum("copy" in invocation.args[0] for invocation in run.call_args_list), 1)

    @patch("mirror_release.subprocess.run")
    def test_missing_or_malformed_credentials_stop_before_docker(self, run):
        credentials = [b"writer", b"writer:", b":private", b"writer:private\n"]
        bad_auth = ["!!!", *(base64.b64encode(value).decode("ascii") for value in credentials)]
        message = "Check the Trace Seven registry configuration and tested release digest."
        for invalid in [
            {"GHCR_PULL_TOKEN": ""}, {"GITHUB_ACTOR": "someone:else"}, {"TRACE7_GITLAB_PUSH_JSON": "private"},
            {"TRACE7_GITLAB_PUSH_JSON": CONFIG.replace("registry.gitlab.com", "elsewhere.invalid")},
            *({"TRACE7_GITLAB_PUSH_JSON": CONFIG.replace(REGISTRY_AUTH, auth)} for auth in bad_auth),
        ]:
            with self.subTest(invalid=invalid), patch.dict(os.environ, {**ENV, **invalid}, clear=True):
                with self.assertRaises(SystemExit) as caught:
                    main()
                self.assertEqual(str(caught.exception), message)
        run.assert_not_called()

    @patch("mirror_release.time.sleep")
    @patch("mirror_release.subprocess.run")
    def test_tag_and_digest_must_each_match_the_exact_manifest_bytes(self, run, sleep):
        changed = subprocess.CompletedProcess([], 0, MANIFEST + b"\n")
        for kind, reads in [("tag", [changed]), ("digest", [VERIFIED, changed])]:
            with self.subTest(kind=kind):
                run.reset_mock()
                run.side_effect = [OK, MISSING, OK, *reads]
                with redirect_stdout(io.StringIO()), self.assertRaisesRegex(RuntimeError, f"{kind} manifest differs"):
                    publish()
                self.assertEqual(run.call_count, 3 + len(reads))
        sleep.assert_not_called()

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
    def test_transient_retries_repeat_only_the_failed_operation_and_keep_the_pin(self, run, sleep):
        busy = subprocess.CompletedProcess([], 1, stderr=b"HTTP 503 Service Unavailable\n::error::job-token")
        limited = subprocess.CompletedProcess([], 1, stderr=b"HTTP 429 Too Many Requests")
        timeout = subprocess.CompletedProcess([], 1, stderr=b"i/o timeout")
        run.side_effect = [OK, MISSING, busy, MISSING, limited, MISSING, OK, VERIFIED, timeout, VERIFIED]
        with redirect_stdout(io.StringIO()) as log:
            self.assertEqual(publish(), IMAGE_REPOSITORY + "@" + DIGEST)
        self.assertNotIn("job-token", log.getvalue())
        self.assertNotIn("::error::", log.getvalue())
        self.assertEqual(sleep.call_args_list, [call(2), call(4), call(2)])
        _, _, copy, _, retry, _, success, tag, digest, reread = run.call_args_list
        for before, after, suffix in [(copy, retry, 7), (copy, success, 7), (digest, reread, 5)]:
            self.assertEqual(before.args[0][-suffix:], after.args[0][-suffix:])
            self.assertEqual(before.kwargs["input"], after.kwargs["input"])
        self.assertNotEqual(tag.args[0][-1], digest.args[0][-1])

    @patch("mirror_release.time.sleep")
    @patch("mirror_release.run_skopeo")
    def test_unknown_permanent_or_ambiguous_failures_do_not_retry(self, run, sleep):
        for detail in [
            b"writing manifest: HTTP 403 Forbidden", b"HTTP 401: service unavailable",
            b"write failed: HTTP 503: insufficient_scope", b"HTTP 429: token expired",
            b"HTTP 503: HTTP 403", b"HTTP 429: exceeded storage quota", b"HTTP 503: invalid credentials",
            b"MANIFEST_UNKNOWN", b"HTTP 500: DIGEST_INVALID", b"quota exceeded",
            b'level=warning msg="HTTP 503"\ntime=t level=fatal msg="denied"', b"unknown error",
        ]:
            with self.subTest(detail=detail):
                run.reset_mock()
                run.return_value = subprocess.CompletedProcess([], 1, stderr=detail)
                with self.assertRaises(RegistryFailure):
                    transfer(["copy"], b"test-only", time.monotonic() + MIRROR_BUDGET_SECONDS, "copy the tested image")
                run.assert_called_once()
                sleep.assert_not_called()

    @patch("mirror_release.time.monotonic", return_value=0)
    @patch("mirror_release.time.sleep")
    @patch("mirror_release.run_skopeo")
    def test_retries_respect_attempt_and_wall_clock_limits(self, run, sleep, clock):
        run.return_value = subprocess.CompletedProcess([], 1, stderr=b"connection reset by peer")
        with redirect_stdout(io.StringIO()), self.assertRaises(RegistryFailure):
            transfer(["copy"], b"test-only", 300, "copy the tested image")
        self.assertEqual(sleep.call_args_list, [call(2), call(4), call(8)])
        self.assertEqual(run.call_count, 4)
        run.reset_mock()
        sleep.reset_mock()
        clock.side_effect = [0, 294, 296, 299]
        with redirect_stdout(io.StringIO()), self.assertRaises(RegistryFailure):
            transfer(["inspect"], b"test-only", 300, "verify the digest")
        sleep.assert_called_once_with(2)
        self.assertEqual(run.call_count, 2)
        for invocation, remaining in zip(run.call_args_list, [300, 4]):
            self.assertEqual(invocation.args[0][:2], ["--command-timeout", f"{remaining - 1}s"])
            self.assertEqual(invocation.kwargs["timeout"], remaining)

    @patch("mirror_release.time.monotonic")
    @patch("mirror_release.subprocess.run")
    def test_copy_and_verification_share_one_deadline(self, run, clock):
        elapsed = 0
        clock.side_effect = lambda: elapsed

        def invoke(args, **kwargs):
            nonlocal elapsed
            if "copy" in args:
                elapsed = MIRROR_BUDGET_SECONDS - 5
            elif "--raw" in args:
                if not elapsed:
                    return MISSING
                self.assertEqual(kwargs["timeout"], 5)
                elapsed = MIRROR_BUDGET_SECONDS
                return VERIFIED
            return OK

        run.side_effect = invoke
        with redirect_stdout(io.StringIO()), self.assertRaisesRegex(RuntimeError, "exceeded its time budget"):
            publish()
        self.assertEqual(run.call_count, 4)

    @patch("mirror_release.time.sleep")
    @patch("mirror_release.subprocess.run")
    def test_client_timeout_is_sanitized_and_stops_the_copy(self, run, sleep):
        timeout = subprocess.TimeoutExpired("sensitive subprocess details", MIRROR_BUDGET_SECONDS)
        for results, message in [([timeout], "Timed out preparing the pinned Skopeo image."),
                                 ([OK, timeout], "The registry mirror exceeded its time budget."),
                                 ([OK, MISSING, timeout], "The registry mirror exceeded its time budget."),
                                 ([OK, MISSING, OK, VERIFIED, timeout], "The registry mirror exceeded its time budget.")]:
            run.side_effect = results
            with redirect_stdout(io.StringIO()), self.assertRaises(RuntimeError) as caught:
                publish()
            self.assertEqual(str(caught.exception), message)
        sleep.assert_not_called()

    @patch("mirror_release.subprocess.run")
    def test_registry_failures_identify_phase_without_emitting_credentials_or_server_response(self, run):
        body = (b"HTTP/1.1 401: UNAUTHORIZED\nAuthorization: Bearer job-token\n"
                b"Location: https://elsewhere.invalid/?secret=" + REGISTRY_AUTH.encode()
                + b'\n::error::attacker supplied text')
        failed = subprocess.CompletedProcess([], 1, b"server-provided bytes", body)
        for phase, results in [("pull the pinned Skopeo image from GHCR", [FAILED, failed]),
                               ("read back the mirrored tag", [OK, failed]),
                               ("copy the tested image", [OK, MISSING, failed]),
                               ("read back the mirrored tag", [OK, MISSING, OK, failed]),
                               ("read back the mirrored digest", [OK, MISSING, OK, VERIFIED, failed])]:
            with self.subTest(phase=phase):
                run.reset_mock()
                run.side_effect = results
                with redirect_stdout(io.StringIO()) as log, self.assertRaises(RuntimeError) as caught:
                    publish()
                self.assertEqual(str(caught.exception), f"Unable to {phase} (HTTP 401, UNAUTHORIZED).")
                self.assertEqual(run.call_count, len(results))
                self.assertEqual(run.call_args.kwargs["stderr"], subprocess.PIPE)
                for private in ["job-token", REGISTRY_AUTH, "::error::", "elsewhere.invalid", "server-provided"]:
                    self.assertNotIn(private, log.getvalue())
