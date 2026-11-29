import base64
from contextlib import redirect_stdout
import hashlib
import io
import json
import subprocess
import unittest
from unittest.mock import patch

from mirror_release import SKOPEO, SOURCE, mirror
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
    @patch("mirror_release.time.monotonic", side_effect=[0, 6, 6, 9.5, 9.5, 10.75])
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

    @patch("mirror_release.subprocess.run")
    def test_rejects_other_registries_repositories_and_tags_before_transfer(self, run):
        for repo, digest in [(IMAGE_REPOSITORY.replace("trace-seven-production", "other"), DIGEST),
                             ("registry.digitalocean.com.example.invalid/trace-seven-production/netrunner", DIGEST),
                             (IMAGE_REPOSITORY, "sha256:latest"), (IMAGE_REPOSITORY, DIGEST.upper())]:
            with self.subTest(repo=repo, digest=digest), self.assertRaises(ValueError):
                mirror(repo, digest, "builder", "job-token", CONFIG)
        run.assert_not_called()
