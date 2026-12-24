"""Read the media manifest digest and browser files from a tested release image."""

import base64
from dataclasses import dataclass
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tarfile
import tempfile

from browser_files import LAZY_LIMITS, MODULES, PACKS
from check_public_assets import BUNDLE_LIMITS, Shell

GHCR = "ghcr.io/penguintoast/netrunner"
GAME = "/srv/netrunner/game"
FILES = {"index.html": 256 * 1024, **BUNDLE_LIMITS}
DIGEST = re.compile(r"sha256:[0-9a-f]{64}")
MANIFEST_PROOF = "media-manifest.sha256"
PUBLIC_FILES = {**FILES, **LAZY_LIMITS}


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


class ImageShell(Shell):
    def __init__(self):
        super().__init__()
        self.modules = {}

    def handle_starttag(self, tag, attrs):
        super().handle_starttag(tag, attrs)
        if tag != "meta" or not any(k == "name" and (v or "").startswith("module-") for k, v in attrs):
            return
        fields = dict(attrs)
        name = (fields["name"] or "").removeprefix("module-")
        if len(fields) != len(attrs) or name not in MODULES or name in self.modules:
            raise BundleError("Duplicate or unknown optional script in image HTML.")
        self.modules[name] = fields.get("content")


def verify_lazy(files, modules, game_digest):
    bundles = []
    for name in LAZY_LIMITS:
        body = files[name]
        bundles.append(Bundle(name, hashlib.sha256(body).hexdigest(), body))
    pins = {b.name: b.digest for b in bundles}
    if modules != {name: pins[f"packs/{name}.js"] for name in MODULES}:
        raise BundleError("Optional script bytes differ from the image HTML pins.")
    # The linker shares bindings with this exact main script. A stale module
    # must not load a second copy of the game even if its own SRI is correct.
    main = f"/static/{game_digest}.js".encode("ascii")
    for name in MODULES:
        imports = re.findall(rb'\bfrom\s*"(/static/[^"]+\.js)"', files[f"packs/{name}.js"])
        if set(imports) != {main}:
            raise BundleError("Optional script does not import the pinned game.")

    # ui/bundle.ts embeds BROWSER_PACKS as one compact JSON object. Require
    # each key exactly once, even when two language packs have identical bytes.
    pin = rb'"[a-zA-Z-]{5,24}":"[0-9a-f]{64}"'
    table = rb'\{' + b','.join([pin] * len(PACKS)) + rb'\}'
    matches = re.findall(table, files["game.js"])
    if len(matches) != 1 or json.loads(matches[0]) != {key: pins[f"packs/{key}.json"] for key in PACKS}:
        raise BundleError("Browser data files differ from the pinned game catalog.")
    return bundles


def verify_files(files, *, lazy=False):
    limits = PUBLIC_FILES if lazy else FILES
    if files.keys() != limits.keys():
        raise BundleError("Unexpected or missing browser files in release image.")
    for name, limit in limits.items():
        if not 0 < len(files[name]) <= limit:
            raise BundleError(f"Missing or oversized image file {name}.")
    shell = ImageShell()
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
    if lazy:
        result.extend(verify_lazy(files, shell.modules, result[0].digest))
    return result


def read_packs(archive):
    # docker cp sends an uncompressed tar with the source basename. Never
    # unpack paths or follow links from the image on the deployment runner.
    files = {}
    with tarfile.open(fileobj=archive, mode="r:") as tar:
        for member in tar:
            name = member.name
            if name == "packs" and member.isdir():
                continue
            if (name not in LAZY_LIMITS or name in files or member.type != tarfile.REGTYPE
                    or member.sparse is not None or not 0 < member.size <= LAZY_LIMITS[name]):
                raise BundleError("Unexpected file in the image browser packs.")
            with tar.extractfile(member) as body:
                files[name] = body.read()
    if files.keys() != LAZY_LIMITS.keys():
        raise BundleError("Missing image browser packs.")
    return files


def read_image_files(digest, directory, limits, *, include_packs=False):
    # Let Docker resolve the pinned runtime image and interpret all its layers.
    # During an upgrade, the outgoing and candidate pulls reuse common layers.
    if not DIGEST.fullmatch(digest):
        raise BundleError("Expected a tested sha256 image digest.")
    image = f"{GHCR}@{digest}"
    def docker(*args, stdout=subprocess.PIPE):
        return subprocess.run(["docker", *args], stdout=stdout, stderr=subprocess.DEVNULL,
                              timeout=180, check=True).stdout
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
        if include_packs:
            # Copy the directory once. Leave room for tar headers and padding
            # in addition to the individual file bounds enforced by read_packs.
            with tempfile.TemporaryFile() as archive:
                docker("cp", f"{container}:{directory}/public/packs", "-", stdout=archive)
                if archive.tell() > sum(LAZY_LIMITS.values()) + 1024**2:
                    raise BundleError("Oversized image browser archive.")
                archive.seek(0)
                files.update({"public/" + k: v for k, v in read_packs(archive).items()})
        return files
    finally:
        docker("rm", "-v", container)


def manifest_proof(raw):
    return hashlib.sha256(raw).hexdigest().encode("ascii") + b"\n"


def read_static_files(digest):
    limits = {MANIFEST_PROOF: 65, **{"public/" + name: limit for name, limit in FILES.items()}}
    files = read_image_files(digest, GAME, limits, include_packs=True)
    return files[MANIFEST_PROOF], verify_files({name: files["public/" + name] for name in PUBLIC_FILES}, lazy=True)
