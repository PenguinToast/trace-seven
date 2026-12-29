import copy
import io
import os
import ssl
import unittest
from unittest.mock import Mock, call, patch

from media_store import PRIVATE
from push_release import (ApiError, DEPLOYMENT, IMAGE_REPOSITORY, INTENT, TOKEN, WorkloadError,
                          deploy, read_release, receipt, record)
from ready_record import finish, prepare
from release_pins import confirm
from test_ready_record import Store as MemoryStore


DIGEST = "sha256:" + "a" * 64
OTHER = "sha256:" + "b" * 64
IMAGE = IMAGE_REPOSITORY + "@" + DIGEST
CANDIDATE = {"run": 9, "commit": "c" * 40, "digest": DIGEST}
RETRY_SLEEPS = [call(1), call(2), call(4)] + [call(8)] * 7


def ready_deployment(run=9, digest=DIGEST):
    selected = IMAGE_REPOSITORY + "@" + digest
    return {
        "metadata": {"generation": 4, "annotations": {"trace7.net/release-run": str(run)}},
        "spec": {"replicas": 1, "template": {"spec": {
            "initContainers": [{"name": "init-schema", "image": selected, "command": ["/usr/local/bin/trace7-init"]}],
            "containers": [{"name": "game", "image": selected}],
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
        registry = patch("gitlab_tags.Pins")
        self.pins = registry.start().return_value
        self.addCleanup(registry.stop)
        self.pins.read.side_effect = lambda tag: DIGEST if tag == "pin-live" else OTHER
        env = patch.dict(os.environ, {
            "GITHUB_RUN_NUMBER": "9", "GITHUB_SHA": CANDIDATE["commit"], "RELEASE_DIGEST": DIGEST,
            "TRACE7_ISSUER_TOKEN": "issuer", "TRACE7_API_SERVER": "https://test.invalid",
            "TRACE7_CA_PEM": "test-ca", "TRACE7_GITLAB_IMAGE_REPOSITORY": IMAGE_REPOSITORY,
            "TRACE7_GITLAB_PUSH_JSON": "project-writer",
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
            if not any(call[0] == "PATCH" for call in calls):
                return ready_deployment(0, OTHER)
            return {"metadata": {"annotations": {"trace7.net/release-run": "10"}}}

        with patch('push_release.api_client', return_value=request):
            self.assertEqual(deploy(), "superseded")
        self.get_store.assert_called_once_with(PRIVATE)
        self.assertEqual(self.store.value, {"version": 1, "ready": None, "pending": CANDIDATE})
        self.assertEqual(calls, [("POST", TOKEN, "issuer"), ("GET", INTENT, "release"),
                                 ("GET", DEPLOYMENT, "release"),
                                 ("PATCH", INTENT, "release"), ("GET", DEPLOYMENT, "release")])

    def test_compare_and_swap_preserves_newer_run(self):
        intent = {"metadata": {"resourceVersion": "12"}, "data": {"run": "8", "digest": OTHER}}
        calls = []

        def request(method, path, token, data=None):
            if path == DEPLOYMENT:
                return ready_deployment()
            self.assertEqual(path, INTENT)
            calls.append(method)
            if method == "GET":
                return copy.deepcopy(intent)
            self.assertEqual(data, {"metadata": {"resourceVersion": "12"},
                                    "data": {"run": "9", "digest": DIGEST}})
            intent["data"]["run"] = "10"
            raise ApiError(409)

        def persist(intent, workload):
            calls.append("pending")
            return True
        self.assertFalse(record(request, "test-token", 9, DIGEST, persist))
        self.assertEqual(calls, ["GET", "pending", "PATCH", "GET"])

    def test_conflicting_patch_reuses_verified_pending_and_fresh_kubernetes_version(self):
        revisions = iter(["r1", "r2"])
        patches = []
        def request(method, path, token, data=None):
            if path == DEPLOYMENT:
                return ready_deployment()
            self.assertEqual((path, token), (INTENT, "release"))
            if method == "GET":
                return {"data": {"run": "8", "digest": OTHER}, "metadata": {"resourceVersion": next(revisions)}}
            self.assertEqual(method, "PATCH")
            self.assertEqual(self.store.value, {"version": 1, "ready": None, "pending": CANDIDATE})
            patches.append(data["metadata"]["resourceVersion"])
            if len(patches) == 1:
                raise ApiError(409)
            return {}
        persist = Mock(side_effect=lambda intent, workload: prepare(self.store, CANDIDATE))
        self.assertTrue(record(request, "release", 9, DIGEST, persist))
        self.assertEqual(patches, ["r1", "r2"])
        persist.assert_called_once_with({"run": "8", "digest": OTHER}, ready_deployment())

    def test_retry_cannot_change_a_published_run(self):
        def read(method, path, token):
            if path == DEPLOYMENT:
                return ready_deployment()
            self.assertEqual((method, path), ("GET", INTENT))
            return {"data": {"run": "9", "digest": DIGEST}}

        prepare_receipt = Mock(return_value=True)
        self.assertTrue(record(read, "test-token", 9, DIGEST, prepare_receipt))
        with self.assertRaises(ValueError):
            record(read, "test-token", 9, OTHER, prepare_receipt)
        prepare_receipt.assert_called_once_with({"run": "9", "digest": DIGEST}, ready_deployment())

    def test_selected_newer_run_has_no_recovery_record_io(self):
        request = Mock(return_value={"data": {"run": "10", "digest": OTHER}})
        with patch("push_release.release_client", return_value=(request, "release")):
            self.assertEqual(deploy(), "superseded")
        self.assertEqual(self.store.reads, 0)
        self.assertEqual(self.store.writes, 0)
        self.pins.read.assert_not_called()
        request.assert_called_once_with("GET", INTENT, "release")

    def test_pending_pin_is_verified_before_recovery_or_intent_writes(self):
        prior = {"data": {"run": "8", "digest": OTHER}, "metadata": {"resourceVersion": "2"}}
        request = Mock(side_effect=[prior, ready_deployment(8, OTHER)])
        self.pins.read.side_effect = lambda tag: OTHER
        self.pins.set.side_effect = RuntimeError("lost readback")
        with patch("push_release.release_client", return_value=(request, "release")), self.assertRaises(RuntimeError):
            deploy()
        self.pins.set.assert_called_once_with("pin-pending", DIGEST)
        self.assertTrue(all(call.args[0] == "GET" for call in request.call_args_list))
        self.assertEqual(self.store.writes, 0)

    def test_stale_pin_job_must_reprove_its_authority_after_a_retry(self):
        selected = {"data": {"run": "9", "digest": DIGEST}}
        newer = {"data": {"run": "10", "digest": OTHER}}
        os.environ.update(MEDIA_LIVE_RUN="9", MEDIA_LIVE_DIGEST=DIGEST,
                          MEDIA_ROLLBACK_RUN="7", MEDIA_ROLLBACK_DIGEST=OTHER)
        prepare(self.store, CANDIDATE)
        for case in ("pending", "newer", "changed", "ready"):
            if case == "newer":
                finish(self.store, CANDIDATE)
            os.environ["TRACE7_GITLAB_PUSH_JSON"] = "project-writer"
            request = Mock(side_effect=[newer if case == "newer" else selected, ready_deployment(),
                                        newer if case == "changed" else selected])
            with (self.subTest(case=case), patch("release_pins.release_client", return_value=(request, "observer")),
                  patch("release_pins.Pins", return_value=self.pins),
                  patch("release_pins.Store", return_value=self.store), patch("release_pins.settle") as settle):
                if case == "ready":
                    self.assertEqual(confirm(), "verified")
                    settle.assert_called_once_with(self.pins, DIGEST, OTHER)
                elif case == "newer":
                    self.assertEqual(confirm(), "superseded")
                else:
                    with self.assertRaises(ValueError):
                        confirm()
                if case != "ready":
                    settle.assert_not_called()

    def test_only_a_verified_pending_record_authorizes_the_intent_patch(self):
        current = {"data": {"run": "8", "digest": OTHER}, "metadata": {"resourceVersion": "1"}}
        for result in (False, PermissionError()):
            with self.subTest(result=result):
                request = Mock(side_effect=[current, ready_deployment()])
                if result is False:
                    self.assertFalse(record(request, "release", 9, DIGEST, lambda intent, workload: False))
                else:
                    with self.assertRaises(PermissionError):
                        record(request, "release", 9, DIGEST, Mock(side_effect=result))
                self.assertEqual([c.args[0] for c in request.call_args_list], ["GET", "GET"])

    def test_handshake_timeout_after_selection_repeats_only_the_read(self):
        before = {"data": {"run": "8", "digest": OTHER}, "metadata": {"resourceVersion": "1"}}
        request = Mock(side_effect=[before, ready_deployment(8, OTHER), {},
                                    TimeoutError("TLS handshake timed out"), ready_deployment()])
        with (patch("push_release.release_client", return_value=(request, "release")),
              patch("push_release.time.sleep") as sleep):
            self.assertEqual(deploy(), "ready")
        self.assertEqual([c.args[:2] for c in request.call_args_list], [
            ("GET", INTENT), ("GET", DEPLOYMENT), ("PATCH", INTENT),
            ("GET", DEPLOYMENT), ("GET", DEPLOYMENT)])
        sleep.assert_called_once_with(1)
        self.assertEqual(self.store.writes, 1)
        self.assertEqual(self.store.value, {"version": 1, "ready": None, "pending": CANDIDATE})

    def test_control_plane_turnover_after_selection_can_outlast_several_short_retries(self):
        before = {"data": {"run": "8", "digest": OTHER}, "metadata": {"resourceVersion": "1"}}
        elapsed = 0
        calls = []

        def sleep(delay):
            nonlocal elapsed
            elapsed += delay

        def request(method, path, token, data=None):
            calls.append((method, path))
            if path == INTENT:
                return before if method == "GET" else {}
            if self.store.raw is None:
                return ready_deployment(8, OTHER)
            if elapsed < 20:
                raise ConnectionResetError("private connection details")
            if elapsed < 45:
                raise ApiError(503)
            return ready_deployment()

        with (patch("push_release.release_client", return_value=(request, "release")),
              patch("push_release.time.monotonic", side_effect=lambda: elapsed),
              patch("push_release.time.sleep", side_effect=sleep),
              patch("sys.stderr", new_callable=io.StringIO) as diagnostic):
            self.assertEqual(deploy(), "ready")
        self.assertEqual(calls[:3], [("GET", INTENT), ("GET", DEPLOYMENT), ("PATCH", INTENT)])
        self.assertTrue(all(operation == ("GET", DEPLOYMENT) for operation in calls[3:]))
        self.assertLessEqual(elapsed, 53)
        self.assertEqual(self.store.writes, 1)
        self.assertEqual(self.store.value["pending"], CANDIDATE)
        self.assertIn("ConnectionResetError", diagnostic.getvalue())
        self.assertIn("503", diagnostic.getvalue())
        self.assertNotIn("private connection details", diagnostic.getvalue())

    def test_slow_reads_share_one_retry_budget_even_without_a_rollout_deadline(self):
        elapsed = 0
        starts = []

        def advance(seconds):
            nonlocal elapsed
            elapsed += seconds

        def request(method, path, token):
            starts.append(elapsed)
            advance(12)
            raise TimeoutError()

        with (patch("push_release.time.monotonic", side_effect=lambda: elapsed),
              patch("push_release.time.sleep", side_effect=advance), self.assertRaises(TimeoutError)):
            read_release(request, INTENT, "release")
        self.assertEqual(starts, [0, 13, 27, 43, 63])

    def test_final_read_retry_must_observe_a_superseding_intent(self):
        selected = {"data": {"run": "9", "digest": DIGEST}}
        newer = {"data": {"run": "10", "digest": OTHER}}
        prepare(self.store, CANDIDATE)
        request = Mock(side_effect=[selected, ready_deployment(), ConnectionResetError(), newer, newer])
        with (patch("push_release.release_client", return_value=(request, "release")),
              patch("push_release.time.sleep")):
            self.assertEqual(deploy(confirm_ready=True), "superseded")
        self.assertEqual([c.args[1] for c in request.call_args_list],
                         [INTENT, DEPLOYMENT, INTENT, INTENT, INTENT])
        self.assertEqual(self.store.value["pending"], CANDIDATE)

    def test_read_retry_respects_deadline_and_certificate_failures(self):
        for error, now in ((TimeoutError(), 479.5), (ssl.SSLCertVerificationError(), 1)):
            request = Mock(side_effect=error)
            with (self.subTest(error=type(error)),
                  patch("push_release.release_client", return_value=(request, "release")),
                  patch("push_release.time.monotonic", side_effect=[0, now, now]),
                  patch("push_release.time.sleep") as sleep, self.assertRaises(type(error))):
                deploy(confirm_ready=True)
            request.assert_called_once_with("GET", INTENT, "release")
            sleep.assert_not_called()

    def test_lost_patch_response_does_not_retry_the_write(self):
        before = {"data": {"run": "8", "digest": OTHER}, "metadata": {"resourceVersion": "1"}}
        request = Mock(side_effect=[before, ready_deployment(8, OTHER), TimeoutError()])
        with (patch("push_release.release_client", return_value=(request, "release")),
              patch("push_release.time.sleep") as sleep, self.assertRaises(TimeoutError)):
            deploy()
        sleep.assert_not_called()
        self.assertEqual([c.args[0] for c in request.call_args_list], ["GET", "GET", "PATCH"])
        self.assertEqual(self.store.value, {"version": 1, "ready": None, "pending": CANDIDATE})

    def test_intent_patch_and_rollout_failures_leave_candidate_pending(self):
        before = {"data": {"run": "8", "digest": OTHER}, "metadata": {"resourceVersion": "1"}}
        for failing in ("PATCH", "GET deployment"):
            os.environ["TRACE7_GITLAB_PUSH_JSON"] = "project-writer"
            with self.subTest(failing=failing):
                def request(method, path, token, data=None):
                    if (method, path) == ("GET", INTENT):
                        return before
                    if path == DEPLOYMENT and self.store.raw is None:
                        return ready_deployment(8, OTHER)
                    self.assertEqual(self.store.value, {"version": 1, "ready": None, "pending": CANDIDATE})
                    if (method, path) == ("PATCH", INTENT) and failing != "PATCH":
                        return {}
                    raise ApiError(503)
                with (patch("push_release.release_client", return_value=(request, "release")),
                      patch("push_release.time.sleep") as sleep, self.assertRaises(ApiError)):
                    deploy()
                self.assertEqual(sleep.call_args_list, [] if failing == "PATCH" else RETRY_SLEEPS)
                self.assertEqual(self.store.value["pending"], CANDIDATE)
                self.assertIsNone(self.store.value["ready"])

    def test_deployment_ready_and_recovery_confirmation_are_separate(self):
        selected = {"data": {"run": "9", "digest": DIGEST}}
        request = Mock(side_effect=[selected, ready_deployment(), ready_deployment()])
        with patch("push_release.release_client", return_value=(request, "release")):
            self.assertEqual(deploy(), "ready")
        self.assertEqual(self.store.value, {"version": 1, "ready": None, "pending": CANDIDATE})
        request = Mock(side_effect=[selected, ready_deployment(), selected])
        with patch("push_release.release_client", return_value=(request, "release")):
            self.assertEqual(deploy(confirm_ready=True), "ready")
        self.assertEqual([c.args for c in request.call_args_list], [
            ("GET", INTENT, "release"), ("GET", DEPLOYMENT, "release"), ("GET", INTENT, "release")])
        self.assertEqual(self.store.value, {"version": 1, "ready": CANDIDATE, "pending": None})

    def test_drained_upgrade_refreshes_reads_without_repeating_the_intent(self):
        selected = {"data": {"run": "9", "digest": DIGEST}}
        previous = {"metadata": {"resourceVersion": "1"}, "data": {"run": "8", "digest": OTHER}}
        drained = ready_deployment()
        drained["spec"]["replicas"] = 0
        request = Mock(side_effect=[
            previous, ready_deployment(8, OTHER), {}, drained,
            {"status": {"token": "second"}}, selected, drained,
            {"status": {"token": "third"}}, selected, ready_deployment(),
        ])
        with (patch("push_release.release_client", return_value=(request, "release")),
              patch("push_release.time.monotonic", side_effect=[0, 1, 2, 421, 850]),
              patch("push_release.time.sleep")):
            self.assertEqual(deploy(), "ready")
        self.assertEqual([c.args[:3] for c in request.call_args_list], [
            ("GET", INTENT, "release"), ("GET", DEPLOYMENT, "release"), ("PATCH", INTENT, "release"),
            ("GET", DEPLOYMENT, "release"), ("POST", TOKEN, "issuer"),
            ("GET", INTENT, "second"), ("GET", DEPLOYMENT, "second"), ("POST", TOKEN, "issuer"),
            ("GET", INTENT, "third"), ("GET", DEPLOYMENT, "third")])
        self.assertEqual(self.store.value, {"version": 1, "ready": None, "pending": CANDIDATE})

    def test_rollout_renewal_yields_to_newer_intent_and_never_extends_its_deadline(self):
        selected = {"data": {"run": "9", "digest": DIGEST}}
        stalled = ready_deployment()
        stalled["status"]["readyReplicas"] = 0
        for new in (True, False):
            os.environ["TRACE7_GITLAB_PUSH_JSON"] = "project-writer"
            intent = {"data": {"run": "10", "digest": OTHER}} if new else selected
            request = Mock(side_effect=[selected, stalled, {"status": {"token": "second"}}, intent, stalled])
            with (patch("push_release.release_client", return_value=(request, "release")),
                  patch("push_release.time.monotonic", side_effect=[0, 0, 421, 1800]),
                  patch("push_release.time.sleep")):
                if new:
                    self.assertEqual(deploy(), "superseded")
                else:
                    with self.assertRaises(TimeoutError):
                        deploy()
            self.assertEqual(self.store.value, {"version": 1, "ready": None, "pending": CANDIDATE})

    @patch("push_release.time.sleep")
    def test_finalizer_holds_or_yields_when_either_read_disagrees(self, sleep):
        selected = {"data": {"run": "9", "digest": DIGEST}}
        newer = {"data": {"run": "10", "digest": OTHER}}
        older = {"data": {"run": "8", "digest": OTHER}}
        wrong = {"data": {"run": "9", "digest": OTHER}}
        wrong_image = ready_deployment()
        wrong_image["spec"]["template"]["spec"]["containers"][0]["image"] = IMAGE_REPOSITORY + "@" + OTHER
        prepare(self.store, CANDIDATE)
        for sequence, outcome in (([newer], "superseded"), ([older], ValueError), ([wrong], ValueError),
                                  ([selected, wrong_image], ValueError), ([selected, ApiError(403)], ApiError),
                                  ([selected] + [ApiError(503)] * (len(RETRY_SLEEPS) + 1), ApiError),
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
        self.assertEqual(sleep.call_args_list, RETRY_SLEEPS)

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
        for image in (IMAGE_REPOSITORY + "@" + OTHER, "ghcr.io/penguintoast/netrunner@" + DIGEST,
                      "registry.digitalocean.com/trace-seven-production/netrunner@" + DIGEST):
            deployment["spec"]["template"]["spec"]["initContainers"][0]["image"] = image
            with self.assertRaises(ValueError):
                receipt(deployment, 9, IMAGE)

    def test_incompatible_workload_cannot_select_a_digest_or_authorize_recovery(self):
        intent = {"metadata": {"resourceVersion": "2"}, "data": {"run": "8", "digest": OTHER}}
        for group, field, value in (
            ("initContainers", "command", []),
            ("initContainers", "command", ["bun", "server/initDatabase.ts"]),
            ("initContainers", "args", ["secret-argument"]),
            ("containers", "command", ["bun"]),
            ("containers", "args", ["server.ts"]),
        ):
            with self.subTest(group=group, field=field):
                os.environ["TRACE7_GITLAB_PUSH_JSON"] = "project-writer"
                bad = ready_deployment()
                bad["spec"]["template"]["spec"][group][0][field] = value
                request = Mock(side_effect=[intent, bad])
                with patch("push_release.release_client", return_value=(request, "release")), self.assertRaises(WorkloadError) as caught:
                    deploy()
                self.assertNotIn("secret-argument", str(caught.exception))
                self.assertTrue(all(c.args[0] == "GET" for c in request.call_args_list))
                self.assertEqual(self.store.writes, 0)
                with self.assertRaises(WorkloadError):
                    receipt(bad, 9, IMAGE)

    def test_retry_rechecks_the_workload_before_replacing_intent(self):
        intent = {"metadata": {"resourceVersion": "2"}, "data": {"run": "8", "digest": OTHER}}
        bad = ready_deployment()
        bad["spec"]["template"]["spec"]["initContainers"][0].pop("command")
        request = Mock(side_effect=[intent, ready_deployment(8, OTHER), ApiError(409), intent, bad])
        with patch("push_release.release_client", return_value=(request, "release")), self.assertRaises(WorkloadError):
            deploy()
        self.assertEqual(sum(c.args[0] == "PATCH" for c in request.call_args_list), 1)
        self.assertIsNone(self.store.value["ready"])

    def test_every_requested_replica_must_be_available_before_confirmation(self):
        workload = ready_deployment()
        game = workload["spec"]["template"]["spec"]["containers"][0]
        game["command"] = ["/usr/local/bin/trace7-server"]
        for n in (2, 0):
            workload["spec"]["replicas"] = n
            for key in ("replicas", "updatedReplicas", "readyReplicas", "availableReplicas"):
                self.assertIsNone(receipt(workload, 9, IMAGE))
                workload["status"][key] = n
            self.assertEqual(receipt(workload, 9, IMAGE), "ready" if n else None)
