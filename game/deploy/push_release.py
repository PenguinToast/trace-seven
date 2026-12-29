"""Push a tested digest from the home runner to the Trace Seven cluster."""

import argparse
import http.client
import json
import os
import re
import ssl
import sys
import time
from urllib.parse import urlsplit

NAMESPACE = "/api/v1/namespaces/trace7"
TOKEN = NAMESPACE + "/serviceaccounts/trace7-release/token"
INTENT = NAMESPACE + "/configmaps/trace7-release-intent"
DEPLOYMENT = "/apis/apps/v1/namespaces/trace7/deployments/trace7"
IMAGE_REPOSITORY = "registry.gitlab.com/penguintoast/trace-seven-registry"
# A control-plane replacement can interrupt reads for most of a minute.
# Bound both quick failures and requests that spend time in the transport.
READ_BACKOFF = (1, 2, 4) + (8,) * 7
READ_RETRY_SECONDS = 65


def release_image(repository, digest):
    if repository != IMAGE_REPOSITORY:
        raise ValueError("Configure the approved Trace Seven registry repository.")
    if not re.fullmatch(r"sha256:[a-f0-9]{64}", digest):
        raise ValueError("Expected a tested sha256 image digest.")
    return repository + "@" + digest


class ApiError(RuntimeError):
    def __init__(self, status):
        super().__init__(f"Kubernetes API returned HTTP {status}")
        self.status = status


class WorkloadError(ValueError):
    """Safe instructions only. Container arguments can contain credentials."""


def native_containers(deployment):
    """Check external overrides before changing intent and again on the selected generation."""
    pod = deployment["spec"]["template"]["spec"]
    result = []
    for group, name, executable in (
        ("initContainers", "init-schema", "/usr/local/bin/trace7-init"),
        ("containers", "game", "/usr/local/bin/trace7-server"),
    ):
        matches = [c for c in pod[group] if c["name"] == name]
        if len(matches) != 1:
            raise WorkloadError(f"Expected exactly one {name} in the Trace Seven deployment.")
        container = matches[0]
        # The image's CMD starts the server. Only the game container can
        # inherit it. Either override can select a stale Bun entry point.
        command = container.get("command", [])
        default_game = name == "game" and command == []
        if (command != [executable] and not default_game) or container.get("args", []) != []:
            raise WorkloadError(
                f"Configure {name} to run {executable} with no arguments before promoting the Rust image. "
                "See deployment prerequisites in game/deploy/README.md."
            )
        result.append(container)
    return result


def api_client(endpoint, ca):
    url = urlsplit(endpoint)
    if (url.scheme != "https" or not url.hostname or url.username is not None
            or url.password is not None or url.path not in ("", "/") or url.query or url.fragment):
        raise ValueError("Configure an HTTPS Kubernetes API origin.")
    tls = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    tls.load_verify_locations(cadata=ca)

    def request(method, path, token, data=None):
        # A fixed endpoint, dedicated CA and no redirects/proxies. Treat response
        # bodies as data from the public cluster, including on errors.
        conn = http.client.HTTPSConnection(url.hostname, url.port or 443, context=tls, timeout=12)
        headers = {"Authorization": "Bearer " + token, "Accept": "application/json"}
        if data is not None:
            headers["Content-Type"] = ("application/merge-patch+json" if method == "PATCH"
                                       else "application/json")
        try:
            conn.request(method, path, json.dumps(data) if data is not None else None, headers)
            response = conn.getresponse()
            if not 200 <= response.status < 300:
                raise ApiError(response.status)
            body = response.read(1_048_577)
            if len(body) > 1_048_576:
                raise ValueError("Oversized Kubernetes response")
            return json.loads(body)
        finally:
            conn.close()

    return request


def run_number(value):
    if not isinstance(value, str) or not re.fullmatch(r"0|[1-9][0-9]{0,17}", value):
        raise ValueError("Invalid release number")
    return int(value)


def read_release(request, path, token, *, deadline=None):
    """Retry a transient Kubernetes GET without repeating any release writes."""
    for attempt in range(len(READ_BACKOFF) + 1):
        try:
            return request("GET", path, token)
        except (ApiError, TimeoutError, ConnectionError, ssl.SSLEOFError, http.client.IncompleteRead) as error:
            if isinstance(error, ApiError) and error.status not in (408, 429, 500, 502, 503, 504):
                raise
            # Never print the request, response body or transport error text.
            resource = "intent" if path == INTENT else "deployment"
            reason = f"HTTP {error.status}" if isinstance(error, ApiError) else type(error).__name__
            print(f"Kubernetes GET {resource} attempt {attempt + 1} failed ({reason}).", file=sys.stderr)
            if attempt == len(READ_BACKOFF):
                raise
        now = time.monotonic()
        if attempt == 0:
            limit = now + READ_RETRY_SECONDS
            deadline = limit if deadline is None else min(deadline, limit)
        delay = READ_BACKOFF[attempt]
        if now + delay >= deadline:
            raise TimeoutError("No time left to retry the Kubernetes read.")
        time.sleep(delay)
        if time.monotonic() >= deadline:
            raise TimeoutError("Timed out waiting to retry the Kubernetes read.")


def record(request, token, run, digest, prepare_receipt):
    for _ in range(8):
        current = read_release(request, INTENT, token)
        previous = run_number(current["data"]["run"])
        if previous > run:
            return False
        if previous == run and current["data"]["digest"] != digest:
            raise ValueError("This run already selected a different digest.")
        workload = read_release(request, DEPLOYMENT, token)
        if run_number(workload["metadata"].get("annotations", {}).get("trace7.net/release-run", "0")) > run:
            return False
        native_containers(workload)
        if prepare_receipt is not None:
            if not prepare_receipt(current["data"], workload):
                return False
            prepare_receipt = None
        if previous == run:
            return True
        patch = {
            "metadata": {"resourceVersion": current["metadata"]["resourceVersion"]},
            "data": {"digest": digest, "run": str(run)},
        }
        try:
            request("PATCH", INTENT, token, patch)
            return True
        except ApiError as error:
            if error.status != 409:
                raise
    raise RuntimeError("Release intent kept changing. Retry this run.")


def receipt(deployment, run, image):
    meta = deployment["metadata"]
    selected = run_number(meta.get("annotations", {}).get("trace7.net/release-run", "0"))
    if selected > run:
        return "superseded"
    if selected != run:
        return None
    spec = deployment["spec"]
    if any(c["image"] != image for c in native_containers(deployment)):
        raise ValueError("The selected release has an unexpected init or game image.")
    status = deployment.get("status", {})
    replicas = spec["replicas"]
    if (status.get("observedGeneration", 0) >= meta["generation"] and replicas > 0
            and all(status.get(key) == replicas for key in
                    ("replicas", "updatedReplicas", "readyReplicas", "availableReplicas"))):
        return "ready"
    return None


def mint_token(request, issuer):
    reply = request("POST", TOKEN, issuer, {
        "apiVersion": "authentication.k8s.io/v1", "kind": "TokenRequest",
        "spec": {"expirationSeconds": 600},
    })
    return reply["status"]["token"]


def release_client():
    request = api_client(os.environ["TRACE7_API_SERVER"], os.environ["TRACE7_CA_PEM"])
    issuer = os.environ.pop("TRACE7_ISSUER_TOKEN")
    return request, mint_token(request, issuer)


def deploy(*, confirm_ready=False):
    # The dashboard checkout imports the Kubernetes helpers above without the release tools.
    from media_store import PRIVATE, Store
    from ready_record import finish, prepare
    from release_pins import protect
    from release_sources import protected_images
    from gitlab_tags import Pins

    run = run_number(os.environ["GITHUB_RUN_NUMBER"])
    digest = os.environ["RELEASE_DIGEST"]
    image = release_image(os.environ["TRACE7_GITLAB_IMAGE_REPOSITORY"], digest)
    if not run:
        raise ValueError("Expected a positive workflow run number.")
    candidate = {"run": run, "commit": os.environ["GITHUB_SHA"], "digest": digest}
    pins = None if confirm_ready else Pins(os.environ.pop("TRACE7_GITLAB_PUSH_JSON"))
    controls = Store(PRIVATE)

    def stage(intent, workload):
        selected = protected_images(intent, workload, run, digest)
        return prepare(controls, candidate, protect=lambda saved: protect(pins, [*selected, *saved], digest))

    # A drained upgrade can outlast the first token. Keep the issuer in
    # this process only. Never repeat an intent write or prepare a second
    # receipt when renewing access to observe the selected deployment.
    issuer = None if confirm_ready else os.environ["TRACE7_ISSUER_TOKEN"]
    renew_at = None if confirm_ready else time.monotonic() + 420
    request, token = release_client()
    if not confirm_ready and not record(request, token, run, digest, stage):
        return "superseded"
    deadline = time.monotonic() + (480 if confirm_ready else 1800)
    while (now := time.monotonic()) < deadline:
        renew = renew_at is not None and now >= renew_at
        if renew:
            token = mint_token(request, issuer)
            renew_at = now + 420
        if confirm_ready or renew:
            intent = read_release(request, INTENT, token, deadline=deadline)["data"]
            selected = run_number(intent["run"])
            if selected > run:
                return "superseded"
            if selected != run or intent["digest"] != digest:
                raise ValueError("Recovery receipt differs from the selected release.")
        workload = read_release(request, DEPLOYMENT, token, deadline=deadline)
        result = receipt(workload, run, image)
        if confirm_ready and result == "ready":
            if read_release(request, INTENT, token, deadline=deadline)["data"] != intent:
                continue
            return "ready" if finish(controls, candidate) else "superseded"
        if result:
            return result
        time.sleep(3)
    raise TimeoutError("Timed out waiting for the tested image to become Ready.")


if __name__ == "__main__":
    from bundle_image import BundleError

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--confirm-ready", action="store_true",
                        help="Verify the live rollout and finalize its private recovery record.")
    args = parser.parse_args()
    try:
        outcome = deploy(confirm_ready=args.confirm_ready)
        print("Recovery record:" if args.confirm_ready else "Trace Seven release:", outcome)
        if output := os.environ.get("GITHUB_OUTPUT"):
            with open(output, "a", encoding="utf-8") as file:
                print(f"outcome={outcome}", file=file)
    except (ApiError, TimeoutError, BundleError, WorkloadError) as error:
        raise SystemExit(str(error)) from None
    except (ValueError, KeyError, TypeError, OSError, http.client.HTTPException) as error:
        raise SystemExit(f"Unable to verify the release ({type(error).__name__}). "
                         "Check the cluster, credentials and intent.") from None
