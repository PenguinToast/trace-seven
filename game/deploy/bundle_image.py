"""Read the media manifest digest and browser files from a tested release image."""

from dataclasses import dataclass
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tarfile
import tempfile

from browser_files import LAZY_LIMITS, MODULES, PACK_LIMITS, PACKS
from check_public_assets import BUNDLE_LIMITS, LEGACY_BUNDLES, note_pins, shell_references
from media_limits import MAX_MANIFEST

GHCR = "ghcr.io/penguintoast/netrunner"
GAME = "/srv/netrunner/game"
ORIGIN_DIGEST = "sha256:8aa7bff15e44488e0b45fa8af477a5cfb2aa4571137cea4d8deab69340ae49e4"
LEGACY_FILES = {"index.html": 256 * 1024, **LEGACY_BUNDLES}
FILES = {"index.html": 256 * 1024, "pages/game.html": 256 * 1024, "manifest.json": MAX_MANIFEST, **BUNDLE_LIMITS}
DIGEST = re.compile(r"sha256:[0-9a-f]{64}")
MANIFEST_PROOF = "media-manifest.sha256"
PUBLIC_FILES = {**FILES, **PACK_LIMITS}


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


def legacy_pack_pins(js):
    # Only the pinned transition image (release 296) embeds packs in game.js.
    pin = rb'"[a-zA-Z-]{5,24}":"[0-9a-f]{64}"'
    table = rb'\{' + b','.join([pin] * len(PACKS)) + rb'\}'
    matches = re.findall(table, js)
    pins = json.loads(matches[0]) if len(matches) == 1 else {}
    if pins.keys() != set(PACKS):
        raise BundleError("Browser data files differ from the pinned game catalog.")
    return {f"packs/{key}.json": digest for key, digest in pins.items()}


def verify_files(files, *, lazy=False, legacy=False):
    if not lazy:
        limits, bundles, packs = LEGACY_FILES, LEGACY_BUNDLES, {}
    elif legacy:
        limits, bundles, packs = {**LEGACY_FILES, **LAZY_LIMITS}, LEGACY_BUNDLES, LAZY_LIMITS
    else:
        limits, bundles, packs = PUBLIC_FILES, BUNDLE_LIMITS, PACK_LIMITS
    if files.keys() != limits.keys():
        raise BundleError("Unexpected or missing browser files in release image.")
    for name, limit in limits.items():
        if not 0 < len(files[name]) <= limit:
            raise BundleError(f"Missing or oversized image file {name}.")
    try:
        opening, pins = shell_references(files["index.html"])
        if lazy and not legacy:
            if "catalog.js" not in opening or shell_references(files["pages/game.html"]) != (opening, pins):
                raise ValueError("Inconsistent browser pins")
            pins.update(note_pins(files["manifest.json"], opening))
        elif lazy:
            pins.update(legacy_pack_pins(files["game.js"]))
    except ValueError as error:
        raise BundleError("Invalid image HTML or browser manifest pins.") from error
    result = [Bundle(name, hashlib.sha256(files[name]).hexdigest(), files[name]) for name in (*bundles, *packs)]
    if {**opening, **pins} != {b.name: b.digest for b in result}:
        raise BundleError("Browser files differ from the image pins.")
    if lazy:
        # Every optional module must import the exact game already in the tab.
        main = f"/static/{opening['game.js']}.js".encode("ascii")
        for name in MODULES:
            imports = re.findall(rb'\bfrom\s*"(/static/[^"]+\.js)"', files[f"packs/{name}.js"])
            if set(imports) != {main}:
                raise BundleError("Optional script does not import the pinned game.")
    return result


def read_packs(archive, limits=PACK_LIMITS):
    # docker cp sends an uncompressed tar with the source basename. Never
    # unpack paths or follow links from the image on the deployment runner.
    files = {}
    with tarfile.open(fileobj=archive, mode="r:") as tar:
        for member in tar:
            name = member.name
            if name == "packs" and member.isdir():
                continue
            if (name not in limits or name in files or member.type != tarfile.REGTYPE
                    or member.sparse is not None or not 0 < member.size <= limits[name]):
                raise BundleError("Unexpected file in the image browser packs.")
            with tar.extractfile(member) as body:
                files[name] = body.read()
    if files.keys() != limits.keys():
        raise BundleError("Missing image browser packs.")
    return files


def read_image_files(digest, directory, limits, packs):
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
        # Copy the directory once. Leave room for tar headers and padding
        # in addition to the individual file bounds enforced by read_packs.
        with tempfile.TemporaryFile() as archive:
            docker("cp", f"{container}:{directory}/public/packs", "-", stdout=archive)
            if archive.tell() > sum(packs.values()) + 1024**2:
                raise BundleError("Oversized image browser archive.")
            archive.seek(0)
            files.update({"public/" + k: v for k, v in read_packs(archive, packs).items()})
        return files
    finally:
        docker("rm", "-v", container)


def manifest_proof(raw):
    return hashlib.sha256(raw).hexdigest().encode("ascii") + b"\n"


def read_static_files(digest):
    legacy = digest == ORIGIN_DIGEST
    pages, packs = (LEGACY_FILES, LAZY_LIMITS) if legacy else (FILES, PACK_LIMITS)
    limits = {MANIFEST_PROOF: 65, **{"public/" + name: limit for name, limit in pages.items()}}
    files = read_image_files(digest, GAME, limits, packs)
    browser = {name: files["public/" + name] for name in (*pages, *packs)}
    return files[MANIFEST_PROOF], verify_files(browser, lazy=True, legacy=legacy)
