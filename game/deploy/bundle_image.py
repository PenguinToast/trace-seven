"""Read the media manifest digest and browser files from a tested release image."""

import base64
from dataclasses import dataclass
import hashlib
from pathlib import Path
import re
import subprocess
import tempfile

from check_public_assets import BUNDLE_LIMITS, Shell

GHCR = "ghcr.io/penguintoast/netrunner"
GAME = "/srv/netrunner/game"
FILES = {"index.html": 256 * 1024, **BUNDLE_LIMITS}
DIGEST = re.compile(r"sha256:[0-9a-f]{64}")
MANIFEST_PROOF = "media-manifest.sha256"


class BundleError(ValueError):
    """A fixed, safe deployment diagnostic; never include a provider response."""


@dataclass(frozen=True)
class Bundle:
    name: str
    digest: str
    body: bytes

    @property
    def key(self):
        return self.digest + "." + self.name.rsplit(".", 1)[1]


def verify_files(files):
    for name, limit in FILES.items():
        if not 0 < len(files[name]) <= limit:
            raise BundleError(f"Missing or oversized image file {name}.")
    shell = Shell()
    shell.feed(files["index.html"].decode("utf-8"))
    shell.close()
    result = []
    for name, references in (("game.js", shell.scripts), ("game.css", shell.styles)):
        body = files[name]
        digest = hashlib.sha256(body).hexdigest()
        key = digest + "." + name.rsplit(".", 1)[1]
        if len(references) != 1 or references[0][0] != "/static/" + key:
            raise BundleError(f"Image HTML must reference {name} once with its exact SHA-256.")
        if references[0][1] != "sha256-" + base64.b64encode(bytes.fromhex(digest)).decode("ascii"):
            raise BundleError(f"Image HTML integrity for {name} differs from its bytes.")
        result.append(Bundle(name, digest, body))
    return result


def read_image_files(digest, directory, limits):
    # Let Docker resolve the pinned runtime image and interpret all its layers.
    # During an upgrade, the outgoing and candidate pulls reuse common layers.
    if not DIGEST.fullmatch(digest):
        raise BundleError("Expected a tested sha256 image digest.")
    image = f"{GHCR}@{digest}"
    def docker(*args):
        return subprocess.check_output(["docker", *args], stderr=subprocess.DEVNULL, timeout=180)
    # Reuse the pinned digest across planning and publication. The inspection
    # container has no network and is never started.
    container = docker("create", "--pull=missing", "--platform", "linux/amd64", "--network=none", image).decode().strip()
    if not re.fullmatch(r"[0-9a-f]{64}", container):
        raise RuntimeError("Docker did not return the inspection container ID.")
    try:
        with tempfile.TemporaryDirectory() as tmp:
            files = {}
            for name, limit in limits.items():
                path = Path(tmp) / name
                path.parent.mkdir(parents=True, exist_ok=True)
                docker("cp", f"{container}:{directory}/{name}", str(path))
                if path.is_symlink() or not path.is_file() or not 0 < path.stat().st_size <= limit:
                    raise BundleError(f"Invalid image file {name}.")
                files[name] = path.read_bytes()
            return files
    finally:
        docker("rm", "-v", container)


def manifest_proof(raw):
    return hashlib.sha256(raw).hexdigest().encode("ascii") + b"\n"


def read_static_files(digest):
    limits = {MANIFEST_PROOF: 65, **{"public/" + name: limit for name, limit in FILES.items()}}
    files = read_image_files(digest, GAME, limits)
    return files[MANIFEST_PROOF], verify_files({name: files["public/" + name] for name in FILES})
