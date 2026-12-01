"""Retain the deploy runner's pinned Skopeo manifest and layers in the game's GHCR package."""

import hashlib
import json
import os
import subprocess

from mirror_release import RegistryFailure, SKOPEO_DIGEST, SOURCE, ghcr_auth, run_skopeo


UPSTREAM = f"quay.io/skopeo/stable@{SKOPEO_DIGEST}"
TAG = f"{SOURCE}:ci-skopeo-{SKOPEO_DIGEST.removeprefix('sha256:')}"


def retained():
    result = subprocess.run(["docker", "buildx", "imagetools", "inspect", "--raw", TAG],
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if result.returncode:
        detail = result.stderr.lower()
        if any(marker in detail for marker in (b": not found", b"manifest unknown", b"manifest_unknown", b"404 not found")):
            return False
        raise RegistryFailure("Unable to check the retained Skopeo image", result.stderr)
    if "sha256:" + hashlib.sha256(result.stdout).hexdigest() != SKOPEO_DIGEST:
        raise RuntimeError("The retained Skopeo tag differs from the approved manifest.")
    return True


def retain(actor, token):
    if retained():
        print("Verified retained Skopeo image in GHCR.")
        return
    pull = subprocess.run(["docker", "pull", UPSTREAM], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    if pull.returncode:
        raise RegistryFailure("Unable to pull the approved Skopeo image from Quay", pull.stderr)
    auth = json.dumps({"auths": ghcr_auth(actor, token)}).encode()
    copy = run_skopeo(["copy", "--preserve-digests", "--retry-times", "3",
                       "docker://" + UPSTREAM, "docker://" + TAG], auth, subprocess.DEVNULL, image=UPSTREAM)
    if copy.returncode:
        raise RegistryFailure("Unable to retain the Skopeo image in GHCR", copy.stderr)
    if not retained():
        raise RuntimeError("The retained Skopeo tag is missing after publication.")
    print("Published and verified the pinned Skopeo image in GHCR.")


if __name__ == "__main__":
    try:
        retain(os.environ["GITHUB_ACTOR"], os.environ.pop("GHCR_TOKEN"))
    except (RuntimeError, ValueError) as error:
        raise SystemExit(str(error)) from None
