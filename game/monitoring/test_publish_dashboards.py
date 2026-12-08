import hashlib
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, patch

from publish_dashboards import (ApiError, MAX_FILE_BYTES, MAX_SET_BYTES, PublicationError, RECEIPT, REQUEST,
                                WRITER_TOKEN, api_client, publish, read_dashboards, set_digest, submit,
                                wait_for_receipt)


class DashboardContractTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        self.marker = self.folder / ".gitattributes"
        self.marker.write_text("*.json text eol=lf\n")

    def write(self, filename, **changes):
        stem = Path(filename).stem
        doc = {"uid": "trace7-" + stem, "title": stem, "panels": [{"id": 1}], **changes}
        path = self.folder / filename
        path.write_text(json.dumps(doc), encoding="utf-8")
        return path

    def test_add_rename_delete_and_intentionally_empty(self):
        self.assertEqual(read_dashboards(self.folder), {})
        paths = [self.write(f"new_{i}.json") for i in range(50)]
        self.assertEqual(set(read_dashboards(self.folder)), {p.name for p in paths})
        paths[0].rename(self.folder / "database-storage.json")
        paths[-1].unlink()
        files = read_dashboards(self.folder)
        self.assertEqual(json.loads(files["database-storage.json"])["uid"], "trace7-new_0")
        self.assertEqual(len(files), 49)
        self.assertNotIn("new_0.json", files)
        self.assertNotIn("new_49.json", files)

    def test_fails_closed_if_checkout_is_missing_or_files_are_nested(self):
        (self.folder / "nested").mkdir()
        with self.assertRaisesRegex(ValueError, "regular files"):
            read_dashboards(self.folder)
        (self.folder / "nested").rmdir()
        self.marker.unlink()
        for folder in (self.folder, self.folder / "missing"):
            with self.assertRaisesRegex(ValueError, "marker"):
                read_dashboards(folder)

    def test_rejects_symlinks(self):
        try:
            (self.folder / "other.json").symlink_to(self.marker)
        except OSError:
            self.skipTest("Creating symbolic links requires OS permission")
        with self.assertRaisesRegex(ValueError, "regular files"):
            read_dashboards(self.folder)

    def test_rejects_invalid_filename_identity_and_panel_shape(self):
        for filename in ("Wrong.json", "a.b.json", "b.JSON", ".json", "a" * 116 + ".json"):
            with self.subTest(filename=filename):
                path = self.write(filename)
                with self.assertRaisesRegex(ValueError, "filenames"):
                    read_dashboards(self.folder)
                path.unlink()
        self.write("one.json")
        for changes, error in [
            ({"uid": "another-uid"}, "unique Trace Seven dashboard UID"),
            ({"uid": "trace7-1" + "a" * 33}, "unique Trace Seven dashboard UID"),
            ({"uid": "trace7-one"}, "unique Trace Seven dashboard UID"),
            ({"title": " ONE "}, "unique dashboard title"),
            ({"panels": [{"id": 1, "type": "row", "panels": [{"id": i} for i in range(2, 50)]}]},
             "48-panel limit"),
            ({"panels": [{"id": 1, "targets": [{"datasource": {"type": "prometheus", "uid": "typo"}}]}]},
             "Unknown datasource"),
        ]:
            with self.subTest(changes=changes):
                self.write("two.json", **changes)
                with self.assertRaisesRegex(ValueError, error):
                    read_dashboards(self.folder)

    def test_limits_include_utf8_bytes_and_filenames(self):
        path = self.write("one.json")
        path.write_bytes(b"x" * (MAX_FILE_BYTES + 1))
        with self.assertRaisesRegex(ValueError, "128 KiB"):
            read_dashboards(self.folder)
        path.unlink()
        for i in range(4):
            path = self.write(f"{i}.json", title=f"{i} café")
            raw = path.read_bytes()
            path.write_bytes(raw.ljust(MAX_SET_BYTES // 4 - len(path.name), b" "))
        self.assertEqual(len(read_dashboards(self.folder)), 4)
        with path.open("ab") as stream:
            stream.write(b" ")
        with self.assertRaisesRegex(ValueError, "400 KiB"):
            read_dashboards(self.folder)

    def test_duplicate_json_fields_are_rejected(self):
        path = self.write("two.json")
        path.write_text('{"uid":"trace7-a","uid":"trace7-b","title":"T","panels":[{"id":1}]}')
        with self.assertRaisesRegex(ValueError, "Duplicate JSON key"):
            read_dashboards(self.folder)


class PublicationTests(unittest.TestCase):
    def setUp(self):
        self.files = {"overview.json": '{"title":"Overview"}\n', "game.json": '{"title":"Play"}\r\n'}
        self.data = {"format": "2", "run": "7", "sha": "b" * 40, **self.files}
        hashes = {name: hashlib.sha256(raw.encode()).hexdigest() for name, raw in self.files.items()}
        manifest = json.dumps(hashes, separators=(",", ":"), sort_keys=True).encode()
        self.receipt = {"run": "7", "sha": self.data["sha"], "state": "ready",
                        "setSHA256": hashlib.sha256(manifest).hexdigest(),
                        "versions": '{"game.json":10,"overview.json":13}'}

    def test_scoped_token_and_receipt_for_both_exact_dashboard_files(self):
        request = Mock(side_effect=[
            {"status": {"token": "writer"}},
            {"metadata": {"resourceVersion": "142"}, "data": {"run": "0"}},
            {},
            {"data": {**self.receipt, "setSHA256": "wrong-content"}},
            {"data": self.receipt},
        ])
        env = {"GITHUB_RUN_NUMBER": self.data["run"], "TRACE7_DASHBOARD_REVISION": self.data["sha"],
               "TRACE7_DASHBOARD_CA_PEM": "home-ca", "TRACE7_DASHBOARD_ISSUER_TOKEN": "issuer"}
        with patch.dict(os.environ, env), patch("publish_dashboards.api_client", return_value=request) as client, \
                patch("publish_dashboards.time.sleep"), patch("builtins.print"):
            publish(self.files)
        client.assert_called_once_with("home-ca")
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

    def test_legacy_request_replaced_completely_with_one_dashboard_or_none(self):
        for files in ({"renamed.json": self.files["game.json"]}, {}):
            with self.subTest(files=files):
                previous = {"run": "6", "sha": "a" * 40, **self.files}
                desired = {"format": "2", "run": "7", "sha": "b" * 40, **files}
                request = Mock(side_effect=[{"data": previous, "metadata": {"resourceVersion": "142"}}, {}])
                submit(request, "writer", desired)
                self.assertEqual(request.call_args.args[3]["data"],
                                 {**desired, "game.json": None, "overview.json": None})
                versions = {name: 3 for name in files}
                request = Mock(return_value={"data": {**self.receipt, "setSHA256": set_digest(files),
                                                      "versions": json.dumps(versions)}})
                self.assertEqual(wait_for_receipt(request, "writer", desired), versions)

    def test_set_digest_covers_exact_bytes_and_filenames_in_any_order(self):
        self.assertEqual(set_digest(dict(reversed(self.files.items()))), self.receipt["setSHA256"])
        self.assertNotEqual(set_digest({"new.json": self.files["game.json"]}), set_digest({"old.json": self.files["game.json"]}))
        self.assertNotEqual(set_digest(self.files), set_digest({k: v.replace("\r\n","\n") for k,v in self.files.items()}))
        self.assertEqual(set_digest({}), hashlib.sha256(b"{}").hexdigest())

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
        for versions in (None, [], "{}", '{"extra":1,"game.json":1,"overview.json":1}',
                         '{"game.json":true,"overview.json":1}', '{"game.json":2,"overview.json":0}',
                         '{"game.json":2,"game.json":4,"overview.json":2}'):
            request.return_value = {"data": {**self.receipt, "versions": versions}}
            with self.subTest(versions=versions), self.assertRaises(PublicationError):
                wait_for_receipt(request, "writer", self.data)

    @patch("publish_dashboards.ssl.SSLContext")
    @patch("publish_dashboards.http.client.HTTPSConnection")
    def test_dashboard_transport_stays_pinned_and_bounds_large_inflight_receipts(self, connect, tls):
        request = api_client("home-ca")
        tls.return_value.load_verify_locations.assert_called_once_with(cadata="home-ca")
        with self.assertRaisesRegex(PublicationError, "Unexpected"):
            request("GET", "/api/v1/namespaces/default/secrets", "writer")
        connect.assert_not_called()
        response = connect.return_value.getresponse.return_value
        response.status = 200
        response.read.return_value = json.dumps({"data": {"good.game.json": " " * 1_100_000}}).encode()
        self.assertIn("data", request("GET", RECEIPT, "writer"))
        connect.assert_called_once_with("kubernetes.default.svc", context=tls.return_value, timeout=12)
        response.read.return_value = b" " * (8 * 1024 * 1024 + 1)
        with self.assertRaisesRegex(PublicationError, "Oversized"):
            request("GET", RECEIPT, "writer")


if __name__ == "__main__":
    unittest.main()
