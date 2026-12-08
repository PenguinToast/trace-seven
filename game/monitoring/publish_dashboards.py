"""Check Trace Seven dashboards or publish them to the home Grafana provisioner."""

import argparse
import hashlib
import http.client
import json
import os
from pathlib import Path
import re
import ssl
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "deploy"))
from push_release import ApiError, run_number


DASHBOARDS = Path(__file__).resolve().parent / "dashboards"
FILE_NAME = re.compile(r"[a-z0-9][a-z0-9_-]*\.json")
DASHBOARD_UID = re.compile(r"trace7-[a-z0-9][a-z0-9_-]{0,32}")
MAX_FILE_BYTES = 128 * 1024
MAX_SET_BYTES = 400 * 1024
DATASOURCE_UIDS = {"trace7-prometheus", "trace7-prometheus-longterm"}
NAMESPACE = "/api/v1/namespaces/trace7-monitoring"
WRITER_TOKEN = NAMESPACE + "/serviceaccounts/trace7-dashboard-writer/token"
REQUEST = NAMESPACE + "/configmaps/trace7-dashboard-publish-request"
RECEIPT = NAMESPACE + "/configmaps/trace7-dashboard-publish-receipt"
# Only these controller reason codes may enter an Actions log.
REJECTION_REASONS = {
    "bootstrap-unconfirmed", "dashboard-identity", "duplicate-key", "duplicate-panel", "duplicate-title",
    "dashboard-uid-conflict", "duplicate-uid", "external-link", "file-set", "file-size", "set-size",
    "invalid-grid", "invalid-json", "invalid-links",
    "invalid-mappings", "invalid-number", "invalid-options", "invalid-overrides", "invalid-panel-count",
    "invalid-query", "invalid-query-id", "invalid-refresh", "invalid-targets", "invalid-text",
    "invalid-time", "invalid-title", "invalid-version", "linked-display-text", "previously-rolled-back",
    "provision-timeout", "request-fields", "unsupported-datasource", "unsupported-fields",
    "unsupported-mapping", "unsupported-matcher", "unsupported-override", "unsupported-panel",
}


class PublicationError(RuntimeError):
    """A publication failure that is safe to print in Actions."""


def api_client(ca):
    tls = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    tls.load_verify_locations(cadata=ca)

    def request(method, path, token, data=None):
        if (method, path) not in {("POST", WRITER_TOKEN), ("GET", REQUEST), ("PATCH", REQUEST), ("GET", RECEIPT)}:
            raise PublicationError("Unexpected dashboard API operation")
        conn = http.client.HTTPSConnection("kubernetes.default.svc", context=tls, timeout=12)
        headers = {"Authorization": "Bearer " + token, "Accept": "application/json"}
        if data is not None:
            headers["Content-Type"] = "application/merge-patch+json" if method == "PATCH" else "application/json"
        try:
            body = None if data is None else json.dumps(data, ensure_ascii=False).encode("utf-8")
            conn.request(method, path, body, headers)
            response = conn.getresponse()
            if not 200 <= response.status < 300:
                raise ApiError(response.status)
            # In-flight receipts contain both the target and rollback sets as escaped JSON.
            limit = 8 * 1024 * 1024
            raw = response.read(limit + 1)
            if len(raw) > limit:
                raise PublicationError("Oversized dashboard API response")
            result = json.loads(raw)
            if not isinstance(result, dict):
                raise PublicationError("Malformed dashboard API response")
            return result
        finally:
            conn.close()
    return request


def unique_keys(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("Duplicate JSON key")
        result[key] = value
    return result


def check_panels(panels, ids):
    for panel in panels:
        panel_id = panel.get("id")
        if type(panel_id) is not int or panel_id <= 0 or panel_id in ids:
            raise ValueError(f"Missing or duplicate panel ID: {panel_id!r}")
        ids.add(panel_id)
        for item in [panel, *panel.get("targets", [])]:
            if "datasource" in item:
                source = item["datasource"]
                if source.get("type") != "prometheus" or source.get("uid") not in DATASOURCE_UIDS:
                    raise ValueError(f"Unknown datasource in panel {panel_id}")
        check_panels(panel.get("panels", []), ids)


def read_dashboards(directory=DASHBOARDS):
    marker = directory / ".gitattributes"
    if directory.is_symlink() or marker.is_symlink() or not marker.is_file():
        raise ValueError("Expected the checked-out dashboard directory and its .gitattributes marker")
    files = {}
    uids, titles = set(), set()
    total = 0
    for path in sorted(directory.iterdir()):
        if path.is_symlink() or not path.is_file():
            raise ValueError("The dashboard directory must contain only regular files")
        if path.suffix.lower() != ".json" and path.name.lower() != ".json":
            continue
        filename = path.name
        if len(filename) > 120 or not FILE_NAME.fullmatch(filename):
            raise ValueError("Use lowercase letters, digits, underscores or hyphens in dashboard filenames")
        try:
            with path.open("rb") as stream:
                raw = stream.read(MAX_FILE_BYTES + 1)
            if len(raw) > MAX_FILE_BYTES:
                raise ValueError("Dashboard exceeds the provisioner's 128 KiB limit")
            total += len(raw) + len(filename)
            if total > MAX_SET_BYTES:
                raise ValueError("Dashboard set exceeds the provisioner's 400 KiB limit")
            source = raw.decode("utf-8")
            dashboard = json.loads(source, object_pairs_hook=unique_keys)
            uid = dashboard["uid"]
            if not DASHBOARD_UID.fullmatch(uid) or uid in uids:
                raise ValueError("Expected a unique Trace Seven dashboard UID beginning with trace7-")
            title = dashboard["title"].strip().casefold()
            if not title or title in titles:
                raise ValueError("Expected a unique dashboard title")
            uids.add(uid)
            titles.add(title)
            if not isinstance(dashboard["panels"], list) or not dashboard["panels"]:
                raise ValueError("Expected a dashboard title and panels")
            ids = set()
            check_panels(dashboard["panels"], ids)
            if len(ids) > 48:
                raise ValueError("Dashboard exceeds the provisioner's 48-panel limit including rows")
        except (ValueError, KeyError, TypeError, AttributeError, RecursionError) as error:
            raise ValueError(f"{filename}: {error}") from error
        files[filename] = source
    return files


def submit(request, token, data):
    """Replace the complete desired set under a Kubernetes resource-version check."""
    for _ in range(8):
        current = request("GET", REQUEST, token)
        previous = run_number(current["data"]["run"])
        run = int(data["run"])
        if previous > run:
            raise PublicationError("A newer dashboard publication has already been submitted")
        if previous == run:
            if current["data"] != data:
                raise PublicationError("This run already submitted different dashboard content or source commit")
            return
        removed = dict.fromkeys(current["data"].keys() - data.keys())
        patch = {"metadata": {"resourceVersion": current["metadata"]["resourceVersion"]}, "data": {**removed, **data}}
        try:
            request("PATCH", REQUEST, token, patch)
            return
        except ApiError as error:
            if error.status != 409:
                raise
    raise PublicationError("Dashboard request kept changing; retry the workflow")


def set_digest(files):
    hashes = {name: hashlib.sha256(source.encode("utf-8")).hexdigest() for name, source in files.items()}
    manifest = json.dumps(hashes, sort_keys=True, separators=(",", ":")).encode("ascii")
    return hashlib.sha256(manifest).hexdigest()


def wait_for_receipt(request, token, data):
    files = {name: source for name, source in data.items() if name.endswith(".json")}
    expected = {"run": data["run"], "sha": data["sha"], "setSHA256": set_digest(files)}
    deadline = time.monotonic() + 480
    while time.monotonic() < deadline:
        receipt = request("GET", RECEIPT, token).get("data", {})
        if all(receipt.get(key) == value for key, value in expected.items()):
            if receipt.get("state") == "rejected":
                message = "The home provisioner rejected this dashboard publication"
                reason = receipt.get("reason")
                if isinstance(reason, str) and reason in REJECTION_REASONS:
                    message += f" ({reason})"
                raise PublicationError(message)
            if receipt.get("state") == "ready":
                try:
                    versions = json.loads(receipt["versions"], object_pairs_hook=unique_keys)
                except (KeyError, ValueError, TypeError, RecursionError):
                    raise PublicationError("Invalid Grafana dashboard versions in receipt") from None
                if (not isinstance(versions, dict) or versions.keys() != files.keys()
                        or not all(type(v) is int and v > 0 for v in versions.values())):
                    raise PublicationError("Expected a positive Grafana version for each submitted dashboard")
                return versions
        time.sleep(3)
    raise PublicationError("Timed out waiting for Grafana to serve the submitted dashboards")


def publish(files):
    run = run_number(os.environ["GITHUB_RUN_NUMBER"])
    sha = os.environ["TRACE7_DASHBOARD_REVISION"]
    if run == 0 or not re.fullmatch(r"[0-9a-f]{40}", sha):
        raise PublicationError("Expected a positive workflow run number and a full checked-out Git SHA")
    request = api_client(os.environ["TRACE7_DASHBOARD_CA_PEM"])
    issuer = os.environ.pop("TRACE7_DASHBOARD_ISSUER_TOKEN")
    exchange = request("POST", WRITER_TOKEN, issuer, {
        "apiVersion": "authentication.k8s.io/v1", "kind": "TokenRequest",
        "spec": {"expirationSeconds": 600, "audiences": ["https://kubernetes.default.svc.cluster.local"]},
    })
    token = exchange["status"]["token"]
    data = {"format": "2", "run": str(run), "sha": sha, **files}
    submit(request, token, data)
    versions = wait_for_receipt(request, token, data)
    print(f"Grafana verified {len(versions)} dashboards at {sha}")
    for name, version in sorted(versions.items()):
        print(f"  {name} v{version}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("check", "publish"))
    args = parser.parse_args()
    try:
        files = read_dashboards()
    except (ValueError, OSError) as error:
        parser.exit(1, f"{error}\n")
    if args.command == "check":
        print("Validated dashboard definitions:", ", ".join(files))
    else:
        publish(files)


if __name__ == "__main__":
    try:
        main()
    except (ApiError, PublicationError) as error:
        raise SystemExit(str(error)) from None
    except (KeyError, TypeError, ValueError, OSError, http.client.HTTPException):
        raise SystemExit("Unable to verify the dashboard publication. Check configuration and cluster access.") from None
