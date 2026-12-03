import copy
import os
import unittest
from unittest.mock import Mock, patch

from media_store import PRIVATE
from push_release import ApiError, DEPLOYMENT, IMAGE_REPOSITORY, INTENT, TOKEN, deploy, receipt, record
from ready_record import prepare
from test_ready_record import Store as MemoryStore


DIGEST = "sha256:" + "a" * 64
OTHER = "sha256:" + "b" * 64
IMAGE = IMAGE_REPOSITORY + "@" + DIGEST
CANDIDATE = {"run": 9, "commit": "c" * 40, "digest": DIGEST}


def ready_deployment():
    return {
        "metadata": {"generation": 4, "annotations": {"trace7.net/release-run": "9"}},
        "spec": {"replicas": 1, "template": {"spec": {
            "initContainers": [{"name": "init-schema", "image": IMAGE}],
            "containers": [{"name": "game", "image": IMAGE}],
        }}},
        "status": {"observedGeneration": 4, "replicas": 1, "updatedReplicas": 1,
                   "readyReplicas": 1, "availableReplicas": 1},
    }


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        self.store = MemoryStore()
        store = patch("media_store.Store", return_value=self.store)
        self.get_store = store.start()
        self.addCleanup(store.stop)
        env = patch.dict(os.environ, {
            "GITHUB_RUN_NUMBER": "9", "GITHUB_SHA": CANDIDATE["commit"], "RELEASE_DIGEST": DIGEST,
            "TRACE7_ISSUER_TOKEN": "issuer", "TRACE7_API_SERVER": "https://test.invalid",
            "TRACE7_CA_PEM": "test-ca", "TRACE7_IMAGE_REPOSITORY": IMAGE_REPOSITORY,
        })
        env.start()
        self.addCleanup(env.stop)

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

        with patch('push_release.api_client', return_value=request):
            self.assertEqual(deploy(), "superseded")
        self.get_store.assert_called_once_with(PRIVATE)
        self.assertEqual(self.store.value, {"version": 1, "ready": None, "pending": CANDIDATE})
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

        def persist():
            calls.append("pending")
            return True
        self.assertFalse(record(request, "test-token", 9, DIGEST, persist))
        self.assertEqual(calls, ["GET", "pending", "PATCH", "GET"])

    def test_conflicting_patch_reuses_verified_pending_and_fresh_kubernetes_version(self):
        revisions = iter(["r1", "r2"])
        patches = []
        def request(method, path, token, data=None):
            self.assertEqual((path, token), (INTENT, "release"))
            if method == "GET":
                return {"data": {"run": "8", "digest": OTHER}, "metadata": {"resourceVersion": next(revisions)}}
            self.assertEqual(method, "PATCH")
            self.assertEqual(self.store.value, {"version": 1, "ready": None, "pending": CANDIDATE})
            patches.append(data["metadata"]["resourceVersion"])
            if len(patches) == 1:
                raise ApiError(409)
            return {}
        persist = Mock(side_effect=lambda: prepare(self.store, CANDIDATE))
        self.assertTrue(record(request, "release", 9, DIGEST, persist))
        self.assertEqual(patches, ["r1", "r2"])
        persist.assert_called_once_with()

    def test_retry_cannot_change_a_published_run(self):
        def read(method, path, token):
            self.assertEqual((method, path), ("GET", INTENT))
            return {"data": {"run": "9", "digest": DIGEST}}

        prepare_receipt = Mock(return_value=True)
        self.assertTrue(record(read, "test-token", 9, DIGEST, prepare_receipt))
        with self.assertRaises(ValueError):
            record(read, "test-token", 9, OTHER, prepare_receipt)
        prepare_receipt.assert_called_once_with()

    def test_selected_newer_run_has_no_recovery_record_io(self):
        request = Mock(return_value={"data": {"run": "10", "digest": OTHER}})
        with patch("push_release.release_client", return_value=(request, "release")):
            self.assertEqual(deploy(), "superseded")
        self.assertEqual(self.store.reads, 0)
        self.assertEqual(self.store.writes, 0)
        request.assert_called_once_with("GET", INTENT, "release")

    def test_only_a_verified_pending_record_authorizes_the_intent_patch(self):
        current = {"data": {"run": "8", "digest": OTHER}, "metadata": {"resourceVersion": "1"}}
        for result in (False, PermissionError()):
            with self.subTest(result=result):
                request = Mock(return_value=current)
                if result is False:
                    self.assertFalse(record(request, "release", 9, DIGEST, lambda: False))
                else:
                    with self.assertRaises(PermissionError):
                        record(request, "release", 9, DIGEST, Mock(side_effect=result))
                request.assert_called_once_with("GET", INTENT, "release")

    def test_intent_patch_and_rollout_failures_leave_candidate_pending(self):
        before = {"data": {"run": "8", "digest": OTHER}, "metadata": {"resourceVersion": "1"}}
        for failing in ("PATCH", "GET deployment"):
            with self.subTest(failing=failing):
                def request(method, path, token, data=None):
                    if (method, path) == ("GET", INTENT):
                        return before
                    self.assertEqual(self.store.value, {"version": 1, "ready": None, "pending": CANDIDATE})
                    if (method, path) == ("PATCH", INTENT) and failing != "PATCH":
                        return {}
                    raise ApiError(503)
                with patch("push_release.release_client", return_value=(request, "release")), self.assertRaises(ApiError):
                    deploy()
                self.assertEqual(self.store.value["pending"], CANDIDATE)
                self.assertIsNone(self.store.value["ready"])

    def test_deployment_ready_and_recovery_confirmation_are_separate(self):
        selected = {"data": {"run": "9", "digest": DIGEST}}
        request = Mock(side_effect=[selected, ready_deployment()])
        with patch("push_release.release_client", return_value=(request, "release")):
            self.assertEqual(deploy(), "ready")
        self.assertEqual(self.store.value, {"version": 1, "ready": None, "pending": CANDIDATE})
        request = Mock(side_effect=[selected, ready_deployment(), selected])
        with patch("push_release.release_client", return_value=(request, "release")):
            self.assertEqual(deploy(confirm_ready=True), "ready")
        self.assertEqual([c.args for c in request.call_args_list], [
            ("GET", INTENT, "release"), ("GET", DEPLOYMENT, "release"), ("GET", INTENT, "release")])
        self.assertEqual(self.store.value, {"version": 1, "ready": CANDIDATE, "pending": None})

    def test_finalizer_holds_or_yields_when_either_read_disagrees(self):
        selected = {"data": {"run": "9", "digest": DIGEST}}
        newer = {"data": {"run": "10", "digest": OTHER}}
        older = {"data": {"run": "8", "digest": OTHER}}
        wrong = {"data": {"run": "9", "digest": OTHER}}
        wrong_image = ready_deployment()
        wrong_image["spec"]["template"]["spec"]["containers"][0]["image"] = IMAGE_REPOSITORY + "@" + OTHER
        prepare(self.store, CANDIDATE)
        for sequence, outcome in (([newer], "superseded"), ([older], ValueError), ([wrong], ValueError),
                                  ([selected, wrong_image], ValueError), ([selected, ApiError(503)], ApiError),
                                  ([selected, ready_deployment(), newer, newer], "superseded"),
                                  ([selected, ready_deployment(), wrong, wrong], ValueError)):
            with self.subTest(outcome=outcome, sequence=len(sequence)):
                request = Mock(side_effect=sequence)
                with patch("push_release.release_client", return_value=(request, "release")):
                    if outcome == "superseded":
                        self.assertEqual(deploy(confirm_ready=True), outcome)
                    else:
                        with self.assertRaises(outcome):
                            deploy(confirm_ready=True)
                self.assertTrue(all(c.args[0] == "GET" for c in request.call_args_list))
                self.assertEqual(self.store.value, {"version": 1, "ready": None, "pending": CANDIDATE})

    def test_finalizer_requires_availability_and_an_existing_pending_record(self):
        selected = {"data": {"run": "9", "digest": DIGEST}}
        request = Mock(side_effect=[selected, ready_deployment(), selected])
        with patch("push_release.release_client", return_value=(request, "release")), self.assertRaises(ValueError):
            deploy(confirm_ready=True)
        self.assertIsNone(self.store.raw)
        prepare(self.store, CANDIDATE)
        unavailable = ready_deployment()
        unavailable["status"]["availableReplicas"] = 0
        request = Mock(side_effect=[selected, unavailable])
        with (patch("push_release.release_client", return_value=(request, "release")),
              patch("push_release.time.monotonic", side_effect=[0, 1, 481]), patch("push_release.time.sleep"),
              self.assertRaises(TimeoutError)):
            deploy(confirm_ready=True)
        self.assertEqual(self.store.value, {"version": 1, "ready": None, "pending": CANDIDATE})

    def test_rollout_needs_both_images_and_only_the_updated_ready_pod(self):
        deployment = ready_deployment()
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
