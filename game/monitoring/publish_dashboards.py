"""Check Trace Seven dashboards or publish them to the home Grafana provisioner."""

import argparse
import hashlib
import http.client
import json
import os
from pathlib import Path
import re
import sys
import time

# Use the same direct, CA-pinned Kubernetes transport as the game release job.
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "deploy"))
from push_release import ApiError, api_client, run_number


DASHBOARDS = Path(__file__).resolve().parent / "dashboards"
DASHBOARD_UIDS = {"game.json": "trace7-game", "overview.json": "trace7-overview"}
DATASOURCE_UIDS = {"trace7-prometheus", "trace7-prometheus-longterm"}
NAMESPACE = "/api/v1/namespaces/trace7-monitoring"
WRITER_TOKEN = NAMESPACE + "/serviceaccounts/trace7-dashboard-writer/token"
REQUEST = NAMESPACE + "/configmaps/trace7-dashboard-publish-request"
RECEIPT = NAMESPACE + "/configmaps/trace7-dashboard-publish-receipt"
# Only these controller reason codes may enter an Actions log.
REJECTION_REASONS = {
    "bootstrap-unconfirmed", "dashboard-identity", "duplicate-key", "duplicate-panel", "duplicate-title",
    "external-link", "file-set", "file-size", "invalid-grid", "invalid-json", "invalid-links",
    "invalid-mappings", "invalid-number", "invalid-options", "invalid-overrides", "invalid-panel-count",
    "invalid-query", "invalid-query-id", "invalid-refresh", "invalid-targets", "invalid-text",
    "invalid-time", "invalid-title", "invalid-version", "linked-display-text", "previously-rolled-back",
    "provision-timeout", "request-fields", "unsupported-datasource", "unsupported-fields",
    "unsupported-mapping", "unsupported-matcher", "unsupported-override", "unsupported-panel",
}


class PublicationError(RuntimeError):
    """A publication failure that is safe to print in Actions."""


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
    if {path.name for path in directory.glob("*.json")} != DASHBOARD_UIDS.keys():
        raise ValueError("Expected game.json and overview.json in the dashboard directory")
    files = {}
    for filename, expected_uid in DASHBOARD_UIDS.items():
        try:
            raw = (directory / filename).read_bytes()
            if len(raw) > 128 * 1024:
                raise ValueError("Dashboard exceeds the provisioner's 128 KiB limit")
            source = raw.decode("utf-8")
            dashboard = json.loads(source)
            if dashboard["uid"] != expected_uid:
                raise ValueError(f"Expected the existing dashboard UID {expected_uid!r}")
            if not dashboard["title"].strip() or not isinstance(dashboard["panels"], list) or not dashboard["panels"]:
                raise ValueError("Expected a dashboard title and panels")
            ids = set()
            check_panels(dashboard["panels"], ids)
            if len(ids) > 48:
                raise ValueError("Dashboard exceeds the provisioner's 48-panel limit including rows")
        except (ValueError, KeyError, TypeError, AttributeError) as error:
            raise ValueError(f"{filename}: {error}") from error
        files[filename] = source
    return files


def submit(request, token, data):
    """Update the pair atomically and never replace a newer publication."""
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
        patch = {"metadata": {"resourceVersion": current["metadata"]["resourceVersion"]}, "data": data}
        try:
            request("PATCH", REQUEST, token, patch)
            return
        except ApiError as error:
            if error.status != 409:
                raise
    raise PublicationError("Dashboard request kept changing; retry the workflow")


def wait_for_receipt(request, token, data):
    expected = {"run": data["run"], "sha": data["sha"]}
    for name in ("game", "overview"):
        expected[name + "SHA256"] = hashlib.sha256(data[name + ".json"].encode("utf-8")).hexdigest()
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
                versions = (run_number(receipt["gameVersion"]), run_number(receipt["overviewVersion"]))
                if 0 in versions:
                    raise PublicationError("Expected a positive Grafana version for both dashboards")
                return versions
        time.sleep(3)
    raise PublicationError("Timed out waiting for Grafana to serve the submitted dashboard pair")


def publish(files):
    run = run_number(os.environ["GITHUB_RUN_NUMBER"])
    sha = os.environ["TRACE7_DASHBOARD_REVISION"]
    if run == 0 or not re.fullmatch(r"[0-9a-f]{40}", sha):
        raise PublicationError("Expected a positive workflow run number and a full checked-out Git SHA")
    request = api_client("https://kubernetes.default.svc", os.environ["TRACE7_DASHBOARD_CA_PEM"])
    issuer = os.environ.pop("TRACE7_DASHBOARD_ISSUER_TOKEN")
    exchange = request("POST", WRITER_TOKEN, issuer, {
        "apiVersion": "authentication.k8s.io/v1", "kind": "TokenRequest",
        "spec": {"expirationSeconds": 600, "audiences": ["https://kubernetes.default.svc.cluster.local"]},
    })
    token = exchange["status"]["token"]
    data = {"run": str(run), "sha": sha, **files}
    submit(request, token, data)
    game, overview = wait_for_receipt(request, token, data)
    print(f"Grafana serves {sha}: trace7-game v{game}, trace7-overview v{overview}")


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
