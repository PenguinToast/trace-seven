import copy
import os
import unittest
from unittest.mock import patch

from push_release import ApiError, DEPLOYMENT, IMAGE_REPOSITORY, INTENT, TOKEN, deploy, receipt, record


DIGEST = "sha256:" + "a" * 64
OTHER = "sha256:" + "b" * 64
IMAGE = IMAGE_REPOSITORY + "@" + DIGEST


class ReleaseTests(unittest.TestCase):
    def test_first_promotion_uses_the_short_lived_token_for_every_release_operation(self):
        calls = []
        intent = {"metadata": {"resourceVersion": "12"}, "data": {"run": "0", "digest": OTHER}}

        def request(method, path, token, data=None):
            calls.append((method, path, token))
            if path == TOKEN:
                self.assertEqual(data, {"apiVersion": "authentication.k8s.io/v1", "kind": "TokenRequest",
                                        "spec": {"expirationSeconds": 600}})
                return {"status": {"token": "release"}}
            if path == INTENT:
                if method == "PATCH":
                    self.assertEqual(data, {"metadata": {"resourceVersion": "12"},
                                            "data": {"run": "9", "digest": DIGEST}})
                return intent
            return {"metadata": {"annotations": {"trace7.net/release-run": "10"}}}

        settings = {"GITHUB_RUN_NUMBER": "9", "RELEASE_DIGEST": DIGEST, "TRACE7_ISSUER_TOKEN": "issuer",
                    "TRACE7_API_SERVER": "https://test.invalid", "TRACE7_CA_PEM": "test-ca",
                    "TRACE7_IMAGE_REPOSITORY": IMAGE_REPOSITORY}
        with patch.dict(os.environ, settings), patch('push_release.api_client', return_value=request):
            self.assertEqual(deploy(), "superseded")
        self.assertEqual(calls, [("POST", TOKEN, "issuer"), ("GET", INTENT, "release"),
                                 ("PATCH", INTENT, "release"), ("GET", DEPLOYMENT, "release")])

    def test_compare_and_swap_preserves_newer_run(self):
        intent = {"metadata": {"resourceVersion": "12"}, "data": {"run": "8", "digest": OTHER}}
        calls = []

        def request(method, path, token, data=None):
            self.assertEqual(path, INTENT)
            calls.append(method)
            if method == "GET":
                return copy.deepcopy(intent)
            self.assertEqual(data, {"metadata": {"resourceVersion": "12"},
                                    "data": {"run": "9", "digest": DIGEST}})
            intent["data"]["run"] = "10"
            raise ApiError(409)

        self.assertFalse(record(request, "test-token", 9, DIGEST))
        self.assertEqual(calls, ["GET", "PATCH", "GET"])

    def test_retry_cannot_change_a_published_run(self):
        def read(method, path, token):
            self.assertEqual((method, path), ("GET", INTENT))
            return {"data": {"run": "9", "digest": DIGEST}}

        self.assertTrue(record(read, "test-token", 9, DIGEST))
        with self.assertRaises(ValueError):
            record(read, "test-token", 9, OTHER)

    def test_rollout_needs_both_images_and_only_the_updated_ready_pod(self):
        deployment = {
            "metadata": {"generation": 4, "annotations": {"trace7.net/release-run": "9"}},
            "spec": {"replicas": 1, "template": {"spec": {
                "initContainers": [{"name": "init-schema", "image": IMAGE}],
                "containers": [{"name": "game", "image": IMAGE}],
            }}},
            "status": {"observedGeneration": 4, "replicas": 1, "updatedReplicas": 1,
                       "readyReplicas": 1, "availableReplicas": 1},
        }
        self.assertEqual(receipt(deployment, 9, IMAGE), "ready")
        self.assertEqual(receipt(deployment, 8, IMAGE), "superseded")
        self.assertIsNone(receipt(deployment, 10, IMAGE))
        for key, value in (("observedGeneration", 3), ("replicas", 2), ("availableReplicas", 0)):
            pending = copy.deepcopy(deployment)
            pending["status"][key] = value
            self.assertIsNone(receipt(pending, 9, IMAGE))
        for image in (IMAGE_REPOSITORY + "@" + OTHER, "ghcr.io/penguintoast/netrunner@" + DIGEST):
            deployment["spec"]["template"]["spec"]["initContainers"][0]["image"] = image
            with self.assertRaises(ValueError):
                receipt(deployment, 9, IMAGE)
