"""Copy a tested GHCR release into Trace Seven's private DigitalOcean registry."""

import base64
import hashlib
import json
import os
import subprocess

from push_release import release_image


SOURCE = "ghcr.io/penguintoast/netrunner"
SKOPEO = "quay.io/skopeo/stable:v1.25.1@sha256:9ce297b1309340cb31cf4cd7529a638b912da0bbe30894e210dbf9aae9d8a5d5"

# DinD and the Actions runner have separate filesystems. Accept credentials via
# stdin and keep them inside this container's private tmpfs for the two commands.
COPY_AND_INSPECT = """set -eu
umask 077
export REGISTRY_AUTH_FILE=/work/auth.json
cat > "$REGISTRY_AUTH_FILE"
skopeo copy --all --preserve-digests --retry-times 3 "$1" "$2" >/dev/null || exit 11
exec skopeo inspect --retry-times 3 --raw "$2"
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
    return json.dumps({"auths": {"ghcr.io": {"auth": source_auth},
                                 "registry.digitalocean.com": {"auth": auth}}}).encode()


def mirror(repository, digest, actor, github_token, docker_config):
    image = release_image(repository, digest)
    auth = registry_auth(actor, github_token, docker_config)
    tag = "sha256-" + digest.removeprefix("sha256:")
    result = subprocess.run([
        "docker", "run", "--rm", "--interactive", "--read-only", "--cap-drop=ALL",
        "--security-opt=no-new-privileges", "--tmpfs", "/work:rw,nosuid,nodev,mode=0700",
        "--env", "HOME=/work", "--env", "TMPDIR=/work", "--entrypoint", "/bin/sh",
        SKOPEO, "-c", COPY_AND_INSPECT, "mirror",
        "docker://" + SOURCE + "@" + digest, "docker://" + repository + ":" + tag,
    ], input=auth, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    if result.returncode == 11:
        raise RuntimeError("Unable to copy the tested image. Check registry access and storage.")
    if result.returncode:
        raise RuntimeError("Unable to start the registry client or read back the mirrored manifest.")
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
