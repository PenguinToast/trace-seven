import hashlib
import json
import subprocess
import unittest
from unittest.mock import patch

import retain_skopeo


class RetainSkopeoTests(unittest.TestCase):
    @patch("retain_skopeo.subprocess.run")
    def test_existing_verified_tag_needs_no_upstream_access(self, run):
        manifest = b'{"schemaVersion":2}'
        run.return_value = subprocess.CompletedProcess([], 0, manifest)
        with patch.object(retain_skopeo, "SKOPEO_DIGEST", "sha256:" + hashlib.sha256(manifest).hexdigest()):
            retain_skopeo.retain("builder", "test-token")
        run.assert_called_once()

    @patch("retain_skopeo.run_skopeo")
    @patch("retain_skopeo.subprocess.run")
    def test_missing_tag_seeds_once_and_requires_matching_readback(self, run, skopeo):
        missing = subprocess.CompletedProcess([], 1, stderr=b"manifest unknown")
        ok = subprocess.CompletedProcess([], 0)
        run.side_effect = [missing, ok, subprocess.CompletedProcess([], 0, b"different manifest")]
        skopeo.return_value = ok
        with self.assertRaisesRegex(RuntimeError, "differs from the approved manifest"):
            retain_skopeo.retain("builder", "test-token")
        opts, auth, _ = skopeo.call_args.args
        self.assertIn("--preserve-digests", opts)
        self.assertEqual(opts[-2:], ["docker://" + retain_skopeo.UPSTREAM, "docker://" + retain_skopeo.TAG])
        self.assertEqual(set(json.loads(auth)["auths"]), {"ghcr.io"})

    @patch("retain_skopeo.subprocess.run")
    def test_registry_outage_does_not_republish(self, run):
        run.return_value = subprocess.CompletedProcess([], 1, stderr=b"HTTP 503 Service Unavailable")
        with self.assertRaisesRegex(RuntimeError, "HTTP 503"):
            retain_skopeo.retain("builder", "test-token")
        run.assert_called_once()
