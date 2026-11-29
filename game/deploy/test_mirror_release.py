import base64
import hashlib
import json
import subprocess
import unittest
from unittest.mock import patch

from mirror_release import SOURCE, mirror
from push_release import IMAGE_REPOSITORY


MANIFEST = b'{"schemaVersion":2,"manifests":[]}'
DIGEST = "sha256:" + hashlib.sha256(MANIFEST).hexdigest()
REGISTRY_AUTH = base64.b64encode(b"writer:test-credential").decode("ascii")
CONFIG = json.dumps({"auths": {
    "registry.digitalocean.com": {"auth": REGISTRY_AUTH},
    "elsewhere.invalid": {"auth": "secret-from-another-registry"},
}})


class MirrorTests(unittest.TestCase):
    @patch("mirror_release.subprocess.run")
    def test_copy_and_verify_use_only_expected_credentials_and_exact_manifest(self, run):
        run.return_value = subprocess.CompletedProcess([], 0, MANIFEST)
        self.assertEqual(mirror(IMAGE_REPOSITORY, DIGEST, "builder", "job-token", CONFIG),
                         IMAGE_REPOSITORY + "@" + DIGEST)
        args, options = run.call_args
        self.assertEqual(args[0][-2:], ["docker://" + SOURCE + "@" + DIGEST,
                                         "docker://" + IMAGE_REPOSITORY + ":" + DIGEST.replace(":", "-")])
        self.assertNotIn("job-token", str(args))
        self.assertNotIn(REGISTRY_AUTH, str(args))
        self.assertEqual(json.loads(options["input"]), {"auths": {
            "ghcr.io": {"auth": base64.b64encode(b"builder:job-token").decode("ascii")},
            "registry.digitalocean.com": {"auth": REGISTRY_AUTH},
        }})
        run.return_value.stdout = MANIFEST + b"\n"
        with self.assertRaisesRegex(RuntimeError, "differs"):
            mirror(IMAGE_REPOSITORY, DIGEST, "builder", "job-token", CONFIG)

    @patch("mirror_release.subprocess.run")
    def test_rejects_other_registries_repositories_and_tags_before_transfer(self, run):
        for repo, digest in [(IMAGE_REPOSITORY.replace("trace-seven-production", "other"), DIGEST),
                             ("registry.digitalocean.com.example.invalid/trace-seven-production/netrunner", DIGEST),
                             (IMAGE_REPOSITORY, "sha256:latest"), (IMAGE_REPOSITORY, DIGEST.upper())]:
            with self.subTest(repo=repo, digest=digest), self.assertRaises(ValueError):
                mirror(repo, digest, "builder", "job-token", CONFIG)
        run.assert_not_called()
