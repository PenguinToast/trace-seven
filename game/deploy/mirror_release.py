"""Copy a tested GHCR release into Trace Seven's private GitLab registry."""

import base64
from contextlib import contextmanager
import hashlib
from http import HTTPStatus
import json
import os
import re
import subprocess
import time

from gitlab_tags import GITLAB, deploy_auth
from push_release import release_image, run_number


SOURCE = "ghcr.io/penguintoast/netrunner"
# Official Skopeo v1.25.1, linux/amd64. The build job retains this manifest in GHCR.
SKOPEO_DIGEST = "sha256:1294fc7b5b9c1a051eca968be0d13cf50140b57af421dce9217585bd00b66131"
SKOPEO = f"{SOURCE}@{SKOPEO_DIGEST}"
MIRROR_BUDGET_SECONDS = 300
RETRY_DELAYS = (2, 4, 8)

# Skopeo renders some OCI error codes as phrases and some registries return
# provider-specific messages. Only these fixed labels may leave the process.
ERROR_CLASSES = {
    "QUOTA_EXCEEDED": (r"(?:quota|storage limit) (?:exceeded|(?:has been )?reached)|insufficient storage"
                       r"|exceed(?:s|ed)? (?:the |your )?(?:storage )?quota"),
    "DENIED": r"denied|forbidden|insufficient scope",
    "UNAUTHORIZED": r"unauthorized|authentication required",
    "TOOMANYREQUESTS": r"toomanyrequests|too many requests|rate limit(?:ed| exceeded)?",
    "UNAVAILABLE": r"service unavailable|bad gateway|gateway timeout",
    "BLOB_UNKNOWN": r"blob unknown",
    "BLOB_UPLOAD_UNKNOWN": r"blob upload unknown",
    "BLOB_UPLOAD_INVALID": r"blob upload invalid",
    "MANIFEST_UNKNOWN": r"manifest unknown",
    "MANIFEST_INVALID": r"manifest invalid",
    "DIGEST_INVALID": r"digest invalid|invalid digest",
    "TIMEOUT": r"i/o timeout|tls handshake timeout|context deadline exceeded",
    "CONNECTION_RESET": r"connection reset by peer",
}
HTTP_STATUS = re.compile(
    r"\b(?:http(?:/[0-9.]+)?(?: status(?: code)?)?|status(?:\s*code)?(?: from registry)?)"
    r"[ \t]*[:=]?[ \t]*([45][0-9]{2})\b"
)
TRANSIENT_STATUSES = {408, 429, 500, 502, 503, 504}
TRANSIENT_LABELS = {"TOOMANYREQUESTS", "UNAVAILABLE", "TIMEOUT", "CONNECTION_RESET"}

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
    auth = deploy_auth(docker_config)
    # Only forward the expected registry entry. Discard helper configuration and
    # credentials for any other host that might be in the supplied Docker config.
    destination = {GITLAB: {"auth": auth}}
    both = {**ghcr_auth(actor, github_token), **destination}
    return json.dumps({"auths": both}).encode(), json.dumps({"auths": destination}).encode()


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
        statuses = [int(code) for code in HTTP_STATUS.findall(text)]
        statuses.extend(code.value for code in HTTPStatus if code.value >= 400
                        and re.search(rf"\b{code.value} {re.escape(code.phrase.lower())}\b", text))
        labels = [label for label, pattern in ERROR_CLASSES.items() if re.search(rf"\b(?:{pattern})\b", text)]
        permanent = re.search(r"\b(?:expired|invalid (?:token|credentials?|scope)|revoked|quota|read-only)\b", text)
        self.transient = (not permanent and bool(statuses or labels) and set(statuses) <= TRANSIENT_STATUSES
                          and set(labels) <= TRANSIENT_LABELS)
        # A generic 404 can also mean that the repository is inaccessible.
        self.missing_manifest = not permanent and labels == ["MANIFEST_UNKNOWN"] and set(statuses) <= {404}
        details = ([f"HTTP {statuses[-1]}"] if statuses else []) + labels
        super().__init__(f"{message} ({', '.join(details) or 'unclassified registry error'}).")


def run_skopeo(args, auth, stdout, timeout=None, *, image=SKOPEO):
    return subprocess.run([
        "docker", "run", "--pull=never", "--rm", "--interactive", "--read-only", "--cap-drop=ALL",
        "--security-opt=no-new-privileges", "--tmpfs", "/work:rw,nosuid,nodev,mode=0700",
        "--env", "HOME=/work", "--env", "TMPDIR=/work", "--entrypoint", "/bin/sh",
        image, "-c", AUTH_AND_RUN, "mirror", *args,
    ], input=auth, stdout=stdout, stderr=subprocess.PIPE, timeout=timeout)


def transfer(args, auth, deadline, operation, *, stdout=subprocess.DEVNULL, already_present=None):
    # One deadline covers the copy, all reads and all backoff. Own the retry
    # decision here so denial, bad manifests and unknown failures stop at once.
    attempt = 0
    while True:
        if already_present is not None and already_present():
            return
        remaining = deadline - time.monotonic()
        if remaining < 2:
            raise RuntimeError("The registry mirror exceeded its time budget.")
        try:
            result = run_skopeo([
                "--command-timeout", f"{int(remaining) - 1}s", *args,
            ], auth, stdout, timeout=remaining)
        except subprocess.TimeoutExpired:
            raise RuntimeError("The registry mirror exceeded its time budget.") from None
        if not result.returncode:
            return result.stdout
        error = RegistryFailure(f"Unable to {operation}", result.stderr)
        if not error.transient or attempt == len(RETRY_DELAYS):
            raise error
        delay = RETRY_DELAYS[attempt]
        if deadline - time.monotonic() < delay + 2:
            raise error
        print(f"{error} Retrying in {delay}s.", flush=True)
        time.sleep(delay)
        attempt += 1


def prepare_skopeo():
    with timed_phase("Prepare pinned Skopeo image"):
        try:
            cached = subprocess.run(["docker", "image", "inspect", SKOPEO],
                                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=15)
            if cached.returncode:
                print("Pulling pinned Skopeo image", flush=True)
                pulled = subprocess.run(["docker", "pull", SKOPEO],
                                        stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, timeout=120)
                if pulled.returncode:
                    raise RegistryFailure("Unable to pull the pinned Skopeo image from GHCR", pulled.stderr)
        except subprocess.TimeoutExpired:
            raise RuntimeError("Timed out preparing the pinned Skopeo image.") from None


def mirror(repository, digest, actor, github_token, docker_config, *, run, commit):
    image = release_image(repository, digest)
    if not repository.startswith(GITLAB + "/"):
        raise ValueError("Expected a GitLab release repository.")
    if not run_number(run) or not isinstance(commit, str) or not re.fullmatch("[a-f0-9]{40}", commit):
        raise ValueError("Expected a positive run number and a full commit SHA.")
    copy_auth, destination_auth = registry_auth(actor, github_token, docker_config)
    source = "docker://" + SOURCE + "@" + digest
    destination = f"docker://{repository}:main-{run}-{commit}"
    prepare_skopeo()
    deadline = time.monotonic() + MIRROR_BUDGET_SECONDS

    def verify(kind, ref):
        raw = transfer(["inspect", "--retry-times", "0", "--raw", ref], destination_auth,
                       deadline, f"read back the mirrored {kind}", stdout=subprocess.PIPE)
        if "sha256:" + hashlib.sha256(raw).hexdigest() != digest:
            raise RuntimeError(f"The mirrored {kind} manifest differs from the tested release.")

    def already_present():
        # The production workflow serializes writers. An earlier attempt may
        # have published the tag even if it never received the response.
        try:
            verify("tag", destination)
        except RegistryFailure as error:
            if error.missing_manifest:
                return False
            raise
        return True

    with timed_phase("Copy tested image to GitLab"):
        # Preserve the entire index including the runtime and build attestations.
        transfer(["copy", "--all", "--preserve-digests", "--retry-times", "0", source, destination],
                 copy_auth, deadline, "copy the tested image", already_present=already_present)
    with timed_phase("Read and verify destination manifests"):
        verify("tag", destination)
        verify("digest", "docker://" + image)
    return image


def main():
    try:
        print("Verified mirror:", mirror(
            os.environ["TRACE7_GITLAB_IMAGE_REPOSITORY"], os.environ["RELEASE_DIGEST"],
            os.environ["GITHUB_ACTOR"], os.environ.pop("GHCR_PULL_TOKEN"),
            os.environ.pop("TRACE7_GITLAB_PUSH_JSON"), run=os.environ["GITHUB_RUN_NUMBER"],
            commit=os.environ["GITHUB_SHA"],
        ))
    except RuntimeError as error:
        raise SystemExit(str(error)) from None
    except (KeyError, TypeError, ValueError, OSError):
        raise SystemExit("Check the Trace Seven registry configuration and tested release digest.") from None


if __name__ == "__main__":
    main()
