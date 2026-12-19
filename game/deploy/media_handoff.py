"""Validate a release's static media and pack only bytes unavailable from its Git commit."""

import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

from bundle_image import BundleError
from check_public_assets import BUNDLE_LIMITS, MAX_OBJECT

MIME = {"png": "image/png", "jpg": "image/jpeg", "webp": "image/webp", "svg": "image/svg+xml",
        "ico": "image/vnd.microsoft.icon", "mp3": "audio/mpeg", "ttf": "font/ttf", "txt": "text/plain"}
STATIC_MIME = {**MIME, "js": "text/javascript; charset=utf-8", "css": "text/css; charset=utf-8"}
MAX_FILE = MAX_OBJECT
MAX_MANIFEST = 8 * 1024**2
# Historical fronts and backs each have a board and inspector image per locale.
MAX_ASSETS = 55000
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


def pack(export, handoff, repo, tracked):
    raw = bounded_file(export, "media-manifest.json", MAX_MANIFEST)
    assets = manifest(raw)
    handoff.mkdir(exist_ok=False)
    (handoff / "generated").mkdir()
    (handoff / "media-manifest.json").write_bytes(raw)
    index = {}
    for key, item in assets.items():
        body = bounded_file(export, "objects/" + key, item["size"])
        verify(body, item)
        path = git_path(item)
        from_git = path in tracked and bounded_file(repo, path, MAX_FILE) == body
        if not from_git:
            (handoff / "generated" / key).write_bytes(body)
        index[key] = {"git": from_git, "etag": fingerprint(body)}
    (handoff / "index.json").write_text(json.dumps(index, separators=(",", ":")), encoding="utf-8")
    print(f"Packed {len(index)} verified media identities and {sum(not a['git'] for a in index.values())} generated files.")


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


if __name__ == "__main__":
    repo = Path(__file__).resolve().parents[2]
    tracked = set(subprocess.check_output(
        ["git", "-C", str(repo), "ls-files", "-z", "--", "game/public", "library/art/objects"]
    ).decode().split("\0"))
    pack(Path(sys.argv[1]), Path(sys.argv[2]), repo, tracked)
