"""Hand off only generated release media absent from the public inventory."""

import hashlib
import io
import json
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import tempfile

from bundle_image import BundleError
from check_public_assets import BUNDLE_LIMITS, MAX_OBJECT

MIME = {"png": "image/png", "jpg": "image/jpeg", "webp": "image/webp", "svg": "image/svg+xml",
        "ico": "image/vnd.microsoft.icon", "mp3": "audio/mpeg", "ttf": "font/ttf", "txt": "text/plain"}
STATIC_MIME = {**MIME, "js": "text/javascript; charset=utf-8", "css": "text/css; charset=utf-8"}
MAX_FILE = MAX_OBJECT
# Includes localized Reboot fronts, reverses and zooms. Individual objects
# retain their size limits. The full inventory is under 10 MiB.
MAX_MANIFEST = 10 * 1024**2
MAX_ASSETS = 80_000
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
        limit = BUNDLE_LIMITS.get(route[1:]) if bundles else None
        if ((ext not in MIME and limit is None)
                or not isinstance(digest, str) or not HEX.fullmatch(digest)
                or type(size) is not int or not 0 < size <= (limit or MAX_FILE)):
            raise BundleError("Invalid media file identity.")
        key = digest + "." + ext
        if key in assets and assets[key]["size"] != size:
            raise BundleError("Inconsistent content length for a media digest.")
        assets.setdefault(key, item)
    if bundles and not {"/game.js", "/game.css"} <= found:
        raise BundleError("Static manifest must identify both browser bundles.")
    return assets


def git_path(item):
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


def pack(handoff, present, tracked, image):
    _, assets, index = read_handoff(handoff)
    if any(item["git"] and git_path(assets[k]) not in tracked for k, item in index.items()):
        raise BundleError("Media source is missing from the release commit.")
    # Stage order keeps translations of the same scan inside the XZ dictionary.
    keys = [k for k, item in index.items() if not item["git"] and k not in present]
    size = sum(assets[k]["size"] for k in keys)
    print(f"Handoff: {len(index)} identities, {len(keys)} missing generated files ({size} bytes).", flush=True)
    if not keys:
        return

    # One offline container, no host mounts and no per-file docker cp calls.
    # Every name comes from the validated manifest. xargs batches below ARG_MAX
    # and cat preserves order. Verify each exact-length slice before packing it.
    archive = handoff / "generated.tar.xz"
    with tempfile.TemporaryFile() as names:
        names.write(("\n".join(keys) + "\n").encode("ascii"))
        names.seek(0)
        cmd = ["docker", "run", "--rm", "--pull=never", "--network=none", "--read-only", "--cap-drop=ALL",
               "-i", "-w", "/srv/netrunner/game/media-objects", "--entrypoint", "xargs", image, "cat", "--"]
        with subprocess.Popen(cmd, stdin=names, stdout=subprocess.PIPE) as proc:
            with tarfile.open(archive, "w:xz", format=tarfile.USTAR_FORMAT, preset=1) as tar:
                for key in keys:
                    body = proc.stdout.read(assets[key]["size"])
                    verify_source(body, assets[key], index[key])
                    info = tarfile.TarInfo(key)
                    info.size = len(body)
                    tar.addfile(info, io.BytesIO(body))
            if proc.stdout.read(1) or proc.wait():
                raise BundleError("Could not extract exactly the requested media from the tested image.")
    print(f"Packed {archive.stat().st_size} compressed bytes.")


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
    repo = Path(__file__).resolve().parents[2]
    tracked = set(subprocess.check_output(
        ["git", "-C", str(repo), "ls-files", "-z", "--", "game/public", "library/art/objects"]
    ).decode().split("\0"))
    # Store.catalog allows at most 201 pages of 1,000 fingerprinted keys.
    present = set(bounded_file(Path(sys.argv[2]), "public-keys.txt", 16 * 1024**2).decode("ascii").splitlines())
    pack(Path(sys.argv[1]), present, tracked, sys.argv[3])
