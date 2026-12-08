import hashlib
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, patch

from publish_dashboards import (ApiError, DASHBOARD_UIDS, PublicationError, RECEIPT, REQUEST,
                                WRITER_TOKEN, publish, read_dashboards, submit, wait_for_receipt)


class DashboardContractTests(unittest.TestCase):
    def test_existing_uids_and_provisioned_datasources_remain_valid(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            for filename, uid in DASHBOARD_UIDS.items():
                (folder / filename).write_text(json.dumps({
                    "uid": uid, "title": uid, "panels": [{"id": 1}],
                }), encoding="utf-8")
            game = folder / "game.json"
            dashboard = json.loads(game.read_text(encoding="utf-8"))
            for changes, error in [
                ({"uid": "another-uid"}, "existing dashboard UID"),
                ({"panels": [{"id": 1, "type": "row", "panels": [{"id": i} for i in range(2, 50)]}]},
                 "48-panel limit"),
                ({"panels": [{"id": 1, "targets": [{"datasource": {"type": "prometheus", "uid": "typo"}}]}]},
                 "Unknown datasource"),
            ]:
                with self.subTest(changes=changes):
                    game.write_text(json.dumps({**dashboard, **changes}), encoding="utf-8")
                    with self.assertRaisesRegex(ValueError, error):
                        read_dashboards(folder)


class PublicationTests(unittest.TestCase):
    def setUp(self):
        self.files = {"overview.json": '{"title":"Overview"}\n', "game.json": '{"title":"Play"}\r\n'}
        self.data = {"run": "7", "sha": "b" * 40, **self.files}
        self.receipt = {"run": "7", "sha": self.data["sha"], "state": "ready",
                        "gameVersion": "10", "overviewVersion": "13"}
        for name in ("game", "overview"):
            self.receipt[name + "SHA256"] = hashlib.sha256(self.files[name + ".json"].encode()).hexdigest()

    def test_scoped_token_and_receipt_for_both_exact_dashboard_files(self):
        request = Mock(side_effect=[
            {"status": {"token": "writer"}},
            {"metadata": {"resourceVersion": "142"}, "data": {"run": "0"}},
            {},
            {"data": {**self.receipt, "overviewSHA256": "wrong-content"}},
            {"data": self.receipt},
        ])
        env = {"GITHUB_RUN_NUMBER": self.data["run"], "TRACE7_DASHBOARD_REVISION": self.data["sha"],
               "TRACE7_DASHBOARD_CA_PEM": "home-ca", "TRACE7_DASHBOARD_ISSUER_TOKEN": "issuer"}
        with patch.dict(os.environ, env), patch("publish_dashboards.api_client", return_value=request) as client, \
                patch("publish_dashboards.time.sleep"), patch("builtins.print"):
            publish(self.files)
        client.assert_called_once_with("https://kubernetes.default.svc", "home-ca")
        self.assertEqual([c.args[:3] for c in request.call_args_list], [
            ("POST", WRITER_TOKEN, "issuer"), ("GET", REQUEST, "writer"), ("PATCH", REQUEST, "writer"),
            ("GET", RECEIPT, "writer"), ("GET", RECEIPT, "writer"),
        ])
        self.assertEqual(request.call_args_list[0].args[3]["spec"], {
            "expirationSeconds": 600,
            "audiences": ["https://kubernetes.default.svc.cluster.local"],
        })
        self.assertEqual(request.call_args_list[2].args[3],
                         {"metadata": {"resourceVersion": "142"}, "data": self.data})

    def test_concurrent_publish_cannot_replace_newer_run(self):
        request = Mock(side_effect=[{"metadata": {"resourceVersion": "10"}, "data": {"run": "6"}},
                                    ApiError(409), {"data": {"run": "8"}}])
        with self.assertRaisesRegex(PublicationError, "newer"):
            submit(request, "writer", self.data)
        self.assertEqual([c.args[0] for c in request.call_args_list], ["GET", "PATCH", "GET"])

    def test_retries_do_not_overwrite_their_original_data_or_revision(self):
        request = Mock(return_value={"data": self.data})
        submit(request, "writer", self.data)
        request.assert_called_once_with("GET", REQUEST, "writer")
        for change in ({"sha": "a" * 40}, {"game.json": "different"}):
            with self.subTest(change=change), self.assertRaisesRegex(PublicationError, "different"):
                submit(request, "writer", {**self.data, **change})

    def test_rejected_or_incomplete_receipts_never_report_published(self):
        request = Mock()
        for reason, suffix in (("unsupported-fields", " (unsupported-fields)"), ("arbitrary text", ""), (None, "")):
            request.return_value = {"data": {**self.receipt, "state": "rejected", "reason": reason}}
            with self.subTest(reason=reason), self.assertRaises(PublicationError) as error:
                wait_for_receipt(request, "writer", self.data)
            self.assertEqual(str(error.exception), "The home provisioner rejected this dashboard publication" + suffix)
        for receipt in ({}, {**self.receipt, "sha": "a" * 40}, {**self.receipt, "run": "6"}):
            request.return_value = {"data": receipt}
            with self.subTest(receipt=receipt), patch("publish_dashboards.time.sleep"), \
                    patch("publish_dashboards.time.monotonic", side_effect=[0, 1, 481]), \
                    self.assertRaisesRegex(PublicationError, "Timed out"):
                wait_for_receipt(request, "writer", self.data)
        request.return_value = {"data": {**self.receipt, "overviewVersion": "0"}}
        with self.assertRaisesRegex(PublicationError, "positive Grafana version"):
            wait_for_receipt(request, "writer", self.data)


if __name__ == "__main__":
    unittest.main()
