"""Hand off only generated release media absent from the public inventory."""

from contextlib import contextmanager, nullcontext
import hashlib
import io
import json
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import tempfile

from browser_files import LAZY_LIMITS
from bundle_image import BundleError
from check_public_assets import BUNDLE_LIMITS, MAX_OBJECT
from media_limits import MAX_ASSETS, MAX_MANIFEST, inventory_bytes

MIME = {"png": "image/png", "jpg": "image/jpeg", "webp": "image/webp", "svg": "image/svg+xml",
        "ico": "image/vnd.microsoft.icon", "mp3": "audio/mpeg", "ttf": "font/ttf", "txt": "text/plain"}
STATIC_MIME = {**MIME, "js": "text/javascript; charset=utf-8", "css": "text/css; charset=utf-8",
               "json": "application/json"}
BROWSER_LIMITS = {**BUNDLE_LIMITS, **LAZY_LIMITS}
LAZY_ROUTES = {"/" + name for name in LAZY_LIMITS}
PREVIOUS_ROUTES = {"/previous/" + name for name in BROWSER_LIMITS}
MAX_FILE = MAX_OBJECT
HEX = re.compile("[0-9a-f]{64}")
ROUTE = re.compile(r"/(?:[A-Za-z0-9_-]+/)*[A-Za-z0-9_-]+(?:\.[A-Za-z0-9_-]+)*")


def manifest(raw, *, bundles=False):
    if not 0 < len(raw) <= MAX_MANIFEST:
        raise BundleError("Invalid media manifest size.")
    value = json.loads(raw)
    if (not isinstance(value, dict) or set(value) != {"version", "assets"} or type(value["version"]) is not int
            or value["version"] != 1 or not isinstance(value["assets"], list) or not 0 < len(value["assets"]) <= MAX_ASSETS):
        raise BundleError("Unsupported media manifest.")
    assets, found = {}, set()
    for item in value["assets"]:
        if not isinstance(item, dict) or set(item) != {"path", "sha256", "size"}:
            raise BundleError("Invalid media manifest record.")
        route, digest, size = item["path"], item["sha256"], item["size"]
        if not isinstance(route, str) or len(route) > 240 or not ROUTE.fullmatch(route) or route in found:
            raise BundleError("Unsafe or duplicate media URL.")
        found.add(route)
        ext = route.rsplit(".", 1)[-1]
        # Only pinned images supply browser code and data. Both reserved
        # directories reject arbitrary files, even with media extensions.
        limit = BROWSER_LIMITS.get(route[1:].removeprefix("previous/")) if bundles else None
        if ((limit is None and (ext not in MIME or route.startswith(("/packs/", "/previous/"))))
                or not isinstance(digest, str) or not HEX.fullmatch(digest)
                or type(size) is not int or not 0 < size <= (limit or MAX_FILE)):
            raise BundleError("Invalid media file identity.")
        key = digest + "." + ext
        if key in assets and assets[key]["size"] != size:
            raise BundleError("Inconsistent content length for a media digest.")
        assets.setdefault(key, item)
    if bundles and not {"/game.js", "/game.css"} <= found:
        raise BundleError("Static manifest must identify both browser bundles.")
    # Earlier releases served lazy files from the game origin. Their combined
    # manifests are still used to verify objects shared with a new release.
    if bundles and not LAZY_ROUTES.isdisjoint(found) and not LAZY_ROUTES <= found:
        raise BundleError("Incomplete set of lazy browser files.")
    # A bridge release can also pin the outgoing browser for open tabs.
    # Check logical routes even when both generations share stored bytes.
    if bundles and not PREVIOUS_ROUTES.isdisjoint(found) and not (PREVIOUS_ROUTES | LAZY_ROUTES) <= found:
        raise BundleError("Previous browser files require both complete generations.")
    return assets


def checkout_path(item):
    # The handoff's "git" flag denotes a direct file, as opposed to a
    # generated face. The checkout now includes sources pinned by assets.lock.json.
    route = item["path"]
    return "library" + route if route.startswith("/art/objects/") else "game/public" + route


def bounded_file(root, name, limit):
    base = root.resolve(strict=True)
    target = base / name
    if not target.is_file() or target.resolve(strict=True) != target or not target.is_relative_to(base):
        raise BundleError("Missing or non-regular media file.")
    size = target.stat().st_size
    if not 0 < size <= limit:
        raise BundleError("Missing or oversized media file.")
    return target.read_bytes()


def fingerprint(body):
    # Single-part S3 ETag is a cache validator. The release integrity check is SHA-256.
    return hashlib.md5(body, usedforsecurity=False).hexdigest()


def verify(body, item):
    if len(body) != item["size"] or hashlib.sha256(body).hexdigest() != item["sha256"]:
        raise BundleError("Media bytes differ from the release manifest.")


def read_handoff(handoff):
    raw = bounded_file(handoff, "media-manifest.json", MAX_MANIFEST)
    assets = manifest(raw)
    index = json.loads(bounded_file(handoff, "index.json", MAX_MANIFEST))
    if not isinstance(index, dict) or set(index) != set(assets):
        raise BundleError("Build handoff does not match the release media set.")
    for item in index.values():
        if (not isinstance(item, dict) or set(item) != {"git", "etag"} or type(item["git"]) is not bool
                or not isinstance(item["etag"], str) or not re.fullmatch("[0-9a-f]{32}", item["etag"])):
            raise BundleError("Invalid media handoff record.")
    return raw, assets, index


@contextmanager
def decode(paths):
    # Supply the whole request without ARG_MAX or two pipes blocking each
    # other. Lengths and SHA-256 come from the already validated manifest.
    cmd = ["node", "--experimental-strip-types", Path(__file__).with_name("stream-media.mjs")]
    with tempfile.TemporaryFile() as request:
        request.write(json.dumps(paths).encode("ascii"))
        request.seek(0)
        with subprocess.Popen(cmd, stdin=request, stdout=subprocess.PIPE) as proc:
            try:
                yield proc.stdout
                if proc.stdout.read(1) or proc.wait():
                    raise BundleError("Media decoder did not return exactly the requested objects.")
            finally:
                if proc.poll() is None:
                    proc.kill()


def pack(export, handoff, present, tracked, *, stream=False):
    raw, assets, index = read_handoff(export)
    if any(item["git"] and checkout_path(assets[k]) not in tracked for k, item in index.items()):
        raise BundleError("Media source is missing from the release commit.")
    if handoff.exists():
        raise FileExistsError(handoff)
    # Stage order keeps translations of the same scan inside the XZ dictionary.
    keys = [k for k, item in index.items() if not item["git"] and k not in present]
    size = sum(assets[k]["size"] for k in keys)
    print(f"Handoff: {len(index)} identities, {len(keys)} missing generated files ({size} bytes).", flush=True)
    with tempfile.TemporaryDirectory(dir=handoff.parent) as tmp:
        ready = Path(tmp) / "handoff"
        ready.mkdir()
        (ready / "media-manifest.json").write_bytes(raw)
        (ready / "index.json").write_text(json.dumps(index, separators=(",", ":")), encoding="ascii")
        if keys:
            archive = ready / "generated.tar.xz"
            # CI decodes only the delta. Offline fixtures can use an object directory.
            source = decode([assets[k]["path"] for k in keys]) if stream else nullcontext()
            with source as pipe, tarfile.open(archive, "w:xz", format=tarfile.USTAR_FORMAT, preset=1) as tar:
                for key in keys:
                    size = assets[key]["size"]
                    body = pipe.read(size) if pipe else bounded_file(export, "objects/" + key, size)
                    verify_source(body, assets[key], index[key])
                    info = tarfile.TarInfo(key)
                    info.size = size
                    tar.addfile(info, io.BytesIO(body))
            print(f"Packed {archive.stat().st_size} compressed bytes.")
        ready.rename(handoff)


def verify_source(body, item, record):
    verify(body, item)
    if fingerprint(body) != record["etag"]:
        raise BundleError("Media build cache validator differs from the source file.")


def generated_bodies(handoff, assets, index, needed):
    if not needed:
        return
    archive = handoff / "generated.tar.xz"
    seen = set()
    if archive.is_file() and not archive.is_symlink():
        with tarfile.open(archive, "r:xz") as tar:
            for member in tar:
                key = member.name
                if (key not in index or index[key]["git"] or key in seen or key.rsplit(".", 1)[-1] not in MIME
                        or member.type != tarfile.REGTYPE or member.size != assets[key]["size"]):
                    raise BundleError("Unexpected generated media in the build handoff.")
                seen.add(key)
                if key in needed:
                    with tar.extractfile(member) as file:
                        body = file.read()
                    verify_source(body, assets[key], index[key])
                    yield key, body
    if not needed <= seen:
        raise BundleError("Missing generated media in the handoff. Rerun all jobs to refresh the public inventory.")


if __name__ == "__main__":
    export, handoff, inventory = map(Path, sys.argv[1:])
    tracked = set((inventory / "tracked-paths").read_bytes().decode().split("\0"))
    present = set(bounded_file(inventory, "public-keys.txt", inventory_bytes(STATIC_MIME)).decode("ascii").splitlines())
    pack(export, handoff, present, tracked, stream=True)
