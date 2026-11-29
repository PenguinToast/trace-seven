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


SOURCE = "ghcr.io/penguintoast/netrunner"
SKOPEO = "quay.io/skopeo/stable:v1.25.1@sha256:9ce297b1309340cb31cf4cd7529a638b912da0bbe30894e210dbf9aae9d8a5d5"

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
}
HTTP_STATUS = re.compile(
    r"\b(?:http(?:/[0-9.]+)?(?: status(?: code)?)?|status(?:\s*code)?(?: from registry)?)"
    r"[ \t]*[:=]?[ \t]*([45][0-9]{2})\b"
)

# DinD and the Actions runner have separate filesystems. Accept credentials via
# stdin and keep them inside each short-lived container's private tmpfs.
AUTH_AND_RUN = """set -eu
umask 077
export REGISTRY_AUTH_FILE=/work/auth.json
cat > "$REGISTRY_AUTH_FILE"
exec skopeo "$@"
"""


def registry_auth(actor, github_token, docker_config):
    if not actor or ":" in actor or not github_token:
        raise ValueError("Missing GHCR pull credentials.")
    auth = json.loads(docker_config)["auths"]["registry.digitalocean.com"]["auth"]
    user, separator, password = base64.b64decode(auth, validate=True).partition(b":")
    if not (user and separator and password):
        raise ValueError("Missing DigitalOcean registry credentials.")
    source_auth = base64.b64encode(f"{actor}:{github_token}".encode()).decode("ascii")
    # Only forward the expected registry entry. Discard helper configuration and
    # credentials for any other host that might be in the supplied Docker config.
    destination = {"registry.digitalocean.com": {"auth": auth}}
    both = {"ghcr.io": {"auth": source_auth}, **destination}
    return json.dumps({"auths": both}).encode(), json.dumps({"auths": destination}).encode()


@contextmanager
def timed_phase(label):
    start = time.monotonic()
    try:
        yield
    finally:
        print(f"{label}: {time.monotonic() - start:.2f}s", flush=True)


def registry_failure(message, stderr):
    # Keep the fatal message when Skopeo logged retry warnings before it. Never
    # interpolate its lines, URLs, headers, or free-form response bodies.
    text = (stderr or b"")[-16_384:].decode("ascii", "replace").lower()
    text = text.rpartition(" level=fatal ")[2].replace("_", " ")
    statuses = HTTP_STATUS.findall(text)
    if statuses:
        status = int(statuses[-1])
    else:
        status = next((code.value for code in HTTPStatus if code.value >= 400
                       and re.search(rf"\b{code.value} {re.escape(code.phrase.lower())}\b", text)), None)
    details = [f"HTTP {status}"] if status else []
    details.extend(label for label, pattern in ERROR_CLASSES.items()
                   if re.search(rf"\b(?:{pattern})\b", text))
    if details:
        return RuntimeError(f"{message} ({', '.join(details)}).")
    return RuntimeError(f"{message} (unclassified Skopeo error).")


def run_skopeo(args, auth, stdout):
    return subprocess.run([
        "docker", "run", "--pull=never", "--rm", "--interactive", "--read-only", "--cap-drop=ALL",
        "--security-opt=no-new-privileges", "--tmpfs", "/work:rw,nosuid,nodev,mode=0700",
        "--env", "HOME=/work", "--env", "TMPDIR=/work", "--entrypoint", "/bin/sh",
        SKOPEO, "-c", AUTH_AND_RUN, "mirror", *args,
    ], input=auth, stdout=stdout, stderr=subprocess.PIPE)


def mirror(repository, digest, actor, github_token, docker_config):
    image = release_image(repository, digest)
    copy_auth, destination_auth = registry_auth(actor, github_token, docker_config)
    tag = "sha256-" + digest.removeprefix("sha256:")
    source = "docker://" + SOURCE + "@" + digest
    destination = "docker://" + repository + ":" + tag
    with timed_phase("Prepare pinned Skopeo image"):
        cached = subprocess.run(["docker", "image", "inspect", SKOPEO],
                                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        if cached.returncode:
            print("Pulling pinned Skopeo image", flush=True)
            pulled = subprocess.run(["docker", "pull", SKOPEO],
                                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            if pulled.returncode:
                raise RuntimeError("Unable to pull the pinned Skopeo image.")
    with timed_phase("Copy tested image to DigitalOcean"):
        result = run_skopeo(["copy", "--all", "--preserve-digests", "--retry-times", "3",
                             source, destination], copy_auth, subprocess.DEVNULL)
        if result.returncode:
            raise registry_failure("Unable to copy the tested image", result.stderr)
    with timed_phase("Read and verify destination manifest"):
        result = run_skopeo(["inspect", "--retry-times", "3", "--raw", destination],
                            destination_auth, subprocess.PIPE)
        if result.returncode:
            raise registry_failure("Unable to read back the mirrored manifest", result.stderr)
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
