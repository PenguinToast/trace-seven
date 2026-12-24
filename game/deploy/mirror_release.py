"""Copy a tested GHCR release into Trace Seven's private DigitalOcean registry."""

import base64
from contextlib import contextmanager
import hashlib
from http import HTTPStatus
import json
import os
import re
import subprocess
import time

from push_release import release_image
from registry_usage import pending_cleanup, registry_read_only


SOURCE = "ghcr.io/penguintoast/netrunner"
# Official Skopeo v1.25.1, linux/amd64. The build job retains this manifest in GHCR.
SKOPEO_DIGEST = "sha256:1294fc7b5b9c1a051eca968be0d13cf50140b57af421dce9217585bd00b66131"
SKOPEO = f"{SOURCE}@{SKOPEO_DIGEST}"
COPY_BUDGET_SECONDS = 300
MAINTENANCE_RETRY_SECONDS = 30
LOCK_POLL_SECONDS = 60
QUOTA_BUDGET_SECONDS = 60 * 60

# Skopeo renders some OCI error codes as phrases and some registries return
# provider-specific messages. Only these fixed labels may leave the process.
ERROR_CLASSES = {
    "QUOTA_EXCEEDED": (r"(?:quota|storage limit) (?:exceeded|(?:has been )?reached)|insufficient storage"
                       r"|exceed(?:s|ed)? (?:the |your )?(?:storage )?quota"),
    "DENIED": r"denied|forbidden|insufficient scope",
    "UNAUTHORIZED": r"unauthorized|authentication required",
    "TOOMANYREQUESTS": r"toomanyrequests|too many requests|rate limit(?:ed| exceeded)?",
    "UNAVAILABLE": r"unavailable|bad gateway|gateway timeout",
    "BLOB_UNKNOWN": r"blob unknown",
    "BLOB_UPLOAD_UNKNOWN": r"blob upload unknown",
    "BLOB_UPLOAD_INVALID": r"blob upload invalid",
    "MANIFEST_UNKNOWN": r"manifest unknown",
    "MANIFEST_INVALID": r"manifest invalid",
    "DIGEST_INVALID": r"digest invalid|invalid digest",
    "TIMEOUT": r"i/o timeout|tls handshake timeout|context deadline exceeded",
    "REGISTRY_MAINTENANCE": (
        r"registry (?:is |temporarily |currently |in |under )*(?:read[- ]only|maintenance)\b"
        r"|(?:garbage collection|registry maintenance) (?:is |currently )*(?:in progress|running|active)"
        r"|(?:during|due to) (?:registry )?garbage collection"
    ),
}
HTTP_STATUS = re.compile(
    r"\b(?:http(?:/[0-9.]+)?(?: status(?: code)?)?|status(?:\s*code)?(?: from registry)?)"
    r"[ \t]*[:=]?[ \t]*([45][0-9]{2})\b"
)
DESTINATION_WRITE = re.compile(
    r"\b(?:at destination|initializing destination|writing (?:blob|manifest)|uploading (?:blob|layer)"
    r"|starting (?:a )?(?:blob )?upload|registry\.digitalocean\.com)\b"
)
PERMANENT_WRITE_ERROR = re.compile(
    r"\b(?:insufficient scope|(?:expired|invalid|revoked) (?:token|credentials?)"
    r"|(?:token|credentials?) (?:has |have |is |are )?(?:expired|invalid|revoked)"
    r"|read[- ]only (?:file ?system|credentials?|token|access))\b"
)

# DinD and the Actions runner have separate filesystems. Accept credentials via
# stdin and keep them inside each short-lived container's private tmpfs.
AUTH_AND_RUN = """set -eu
umask 077
export REGISTRY_AUTH_FILE=/work/auth.json
cat > "$REGISTRY_AUTH_FILE"
exec skopeo "$@"
"""


def ghcr_auth(actor, github_token):
    if not actor or ":" in actor or not github_token:
        raise ValueError("Missing GHCR credentials.")
    encoded = base64.b64encode(f"{actor}:{github_token}".encode()).decode("ascii")
    return {"ghcr.io": {"auth": encoded}}


def registry_auth(actor, github_token, docker_config):
    auth = json.loads(docker_config)["auths"]["registry.digitalocean.com"]["auth"]
    user, separator, password = base64.b64decode(auth, validate=True).partition(b":")
    if not (user and separator and password):
        raise ValueError("Missing DigitalOcean registry credentials.")
    # Only forward the expected registry entry. Discard helper configuration and
    # credentials for any other host that might be in the supplied Docker config.
    destination = {"registry.digitalocean.com": {"auth": auth}}
    both = {**ghcr_auth(actor, github_token), **destination}
    return json.dumps({"auths": both}).encode(), json.dumps({"auths": destination}).encode(), password


@contextmanager
def timed_phase(label):
    start = time.monotonic()
    try:
        yield
    finally:
        print(f"{label}: {time.monotonic() - start:.2f}s", flush=True)


class RegistryFailure(RuntimeError):
    def __init__(self, message, stderr):
        # Keep the fatal message when Skopeo logged retry warnings before it.
        # Never interpolate its URLs, headers, or free-form response bodies.
        text = (stderr or b"")[-16_384:].decode("ascii", "replace").lower()
        text = text.rpartition(" level=fatal ")[2].replace("_", " ")
        statuses = HTTP_STATUS.findall(text)
        if statuses:
            status = int(statuses[-1])
        else:
            status = next((code.value for code in HTTPStatus if code.value >= 400
                           and re.search(rf"\b{code.value} {re.escape(code.phrase.lower())}\b", text)), None)
        labels = [label for label, pattern in ERROR_CLASSES.items() if re.search(rf"\b(?:{pattern})\b", text)]
        write = bool(DESTINATION_WRITE.search(text)) and not PERMANENT_WRITE_ERROR.search(text)
        self.temporary_write_lock = (
            write and "REGISTRY_MAINTENANCE" in labels
            and status in (None, 403, 405, 409, 423, 500, 502, 503, 504)
            and set(labels) <= {"REGISTRY_MAINTENANCE", "DENIED", "UNAVAILABLE"}
        )
        self.destination_quota = (
            write and "QUOTA_EXCEEDED" in labels and status in (None, 403, 507)
            and set(labels) <= {"QUOTA_EXCEEDED", "DENIED"}
            and not re.search(r"\b(?:at source|reading (?:blob|manifest)|initializing source|ghcr\.io)\b", text)
        )
        details = ([f"HTTP {status}"] if status else []) + labels
        super().__init__(f"{message} ({', '.join(details) or 'unclassified registry error'}).")


def run_skopeo(args, auth, stdout, timeout=None, *, image=SKOPEO):
    return subprocess.run([
        "docker", "run", "--pull=never", "--rm", "--interactive", "--read-only", "--cap-drop=ALL",
        "--security-opt=no-new-privileges", "--tmpfs", "/work:rw,nosuid,nodev,mode=0700",
        "--env", "HOME=/work", "--env", "TMPDIR=/work", "--entrypoint", "/bin/sh",
        image, "-c", AUTH_AND_RUN, "mirror", *args,
    ], input=auth, stdout=stdout, stderr=subprocess.PIPE, timeout=timeout)


def wait_for_registry(password, deadline, limit):
    # During garbage collection DOCR can reject writes as UNAUTHORIZED.
    # Observe the registry before issuing a write, never reinterpret a 401.
    locked = registry_read_only(password)
    while locked:
        deadline = min(limit, deadline + LOCK_POLL_SECONDS)
        if deadline - time.monotonic() <= LOCK_POLL_SECONDS:
            raise RuntimeError("The registry stayed read-only through the copy window.")
        print(f"Registry is read-only. Checking again in {LOCK_POLL_SECONDS}s.", flush=True)
        time.sleep(LOCK_POLL_SECONDS)
        locked = registry_read_only(password)
        if locked is None:
            raise RuntimeError("Cannot confirm the registry is writable after maintenance.")
    return deadline


def copy_image(source, destination, auth, *, registry_password=None):
    start = time.monotonic()
    deadline = start + COPY_BUDGET_SECONDS
    remaining = COPY_BUDGET_SECONDS
    quota_delay = 0
    while remaining >= 1:
        if registry_password:
            deadline = wait_for_registry(registry_password, deadline, start + QUOTA_BUDGET_SECONDS)
            remaining = deadline - time.monotonic()
            if remaining < 1:
                break
        # Bound both the registry operation inside the disposable container and
        # the runner's wait for Docker. Skopeo's own retries share that budget.
        try:
            result = run_skopeo([
                "--command-timeout", f"{int(remaining)}s", "copy", "--all", "--preserve-digests",
                "--retry-times", "3", source, destination,
            ], auth, subprocess.DEVNULL, timeout=remaining)
        except subprocess.TimeoutExpired:
            raise RuntimeError("The registry copy exceeded its time budget.") from None
        if not result.returncode:
            return
        error = RegistryFailure("Unable to copy the tested image", result.stderr)
        if error.destination_quota and registry_password and pending_cleanup(registry_password):
            quota_delay = min(180, quota_delay * 2) if quota_delay else 60
            delay = quota_delay
            # Only verified lock and quota sleeps get extra time. Skopeo,
            # evidence lookups and ordinary maintenance retries share a budget.
            deadline = min(start + QUOTA_BUDGET_SECONDS, deadline + delay)
            reason = "DigitalOcean quota reached with storage still charged outside the inventory"
        elif error.temporary_write_lock:
            delay = MAINTENANCE_RETRY_SECONDS
            reason = "Destination registry is in maintenance"
        else:
            raise error
        if deadline - time.monotonic() <= delay:
            cause = "Registry quota" if error.destination_quota else "Registry maintenance"
            raise RuntimeError(f"{cause} outlasted the time available for another copy attempt.")
        print(f"{reason}. Retrying the same digest in {delay}s.", flush=True)
        time.sleep(delay)
        remaining = deadline - time.monotonic()
    raise RuntimeError("The registry copy exceeded its time budget.")


def mirror(repository, digest, actor, github_token, docker_config):
    image = release_image(repository, digest)
    copy_auth, destination_auth, password = registry_auth(actor, github_token, docker_config)
    tag = "sha256-" + digest.removeprefix("sha256:")
    source = "docker://" + SOURCE + "@" + digest
    destination = "docker://" + repository + ":" + tag
    with timed_phase("Prepare pinned Skopeo image"):
        cached = subprocess.run(["docker", "image", "inspect", SKOPEO],
                                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        if cached.returncode:
            print("Pulling pinned Skopeo image", flush=True)
            pulled = subprocess.run(["docker", "pull", SKOPEO],
                                    stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
            if pulled.returncode:
                raise RegistryFailure("Unable to pull the pinned Skopeo image from GHCR", pulled.stderr)
    with timed_phase("Copy tested image to DigitalOcean"):
        copy_image(source, destination, copy_auth, registry_password=password)
    with timed_phase("Read and verify destination manifest"):
        result = run_skopeo(["inspect", "--retry-times", "3", "--raw", destination],
                            destination_auth, subprocess.PIPE)
        if result.returncode:
            raise RegistryFailure("Unable to read back the mirrored manifest", result.stderr)
        if "sha256:" + hashlib.sha256(result.stdout).hexdigest() != digest:
            raise RuntimeError("The mirrored manifest differs from the tested release.")
    return image


if __name__ == "__main__":
    try:
        print("Verified mirror:", mirror(
            os.environ["TRACE7_IMAGE_REPOSITORY"], os.environ["RELEASE_DIGEST"],
            os.environ["GITHUB_ACTOR"], os.environ.pop("GHCR_PULL_TOKEN"),
            os.environ.pop("TRACE7_REGISTRY_DOCKER_CONFIG"),
        ))
    except RuntimeError as error:
        raise SystemExit(str(error)) from None
    except (KeyError, TypeError, ValueError, OSError):
        raise SystemExit("Check the Trace Seven registry configuration and tested release digest.") from None
