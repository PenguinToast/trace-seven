"""Check representative public media against a release's embedded media-manifest.json.

Run from the repository root:
  python -B game/deploy/check_public_media.py path/to/media-manifest.json
Pass --rollback-manifest to also exercise objects unique to the preceding release.
"""

import argparse
import hashlib
import http.client
import json
import re
import sys
from pathlib import Path, PurePosixPath
from urllib.parse import urlsplit

from check_public_assets import SITES


TYPES = {"jpg": "image/jpeg", "jpeg": "image/jpeg", "png": "image/png", "webp": "image/webp",
         "svg": "image/svg+xml", "ico": "image/vnd.microsoft.icon", "ttf": "font/ttf",
         "txt": "text/plain", "mp3": "audio/mpeg"}


def canonical(asset):
    path = asset["path"]
    if not re.fullmatch(r"/(?:[A-Za-z0-9_-]+/)*[A-Za-z0-9_-]+\.[a-z0-9]+", path):
        raise ValueError("Invalid media manifest path")
    ext = PurePosixPath(path).suffix[1:]
    digest = asset["sha256"]
    if (ext not in TYPES or not re.fullmatch(r"[a-f0-9]{64}", digest)
            or type(asset["size"]) is not int or not 0 < asset["size"] <= 8 * 1024 * 1024):
        raise ValueError("Invalid media manifest entry")
    return f"/media/{digest}.{ext}"


def group(path):
    if path.startswith("/art/objects/"):
        return "printed card " + PurePosixPath(path).suffix[1:]
    if path.startswith("/rules-symbols/"):
        return "rules symbol"
    if path.startswith("/voice/"):
        return "voice"
    if path.startswith("/heist-art/"):
        return "Heist face" if path.endswith(".svg") else "Heist scene"
    if path.startswith("/cel-"):
        return "campaign scene"
    if path.startswith("/back-"):
        return "card back"
    return PurePosixPath(path).suffix[1:]


def samples(assets):
    # Fixed deterministic sample per media class; prefer a small body for this live check.
    out = {}
    for asset in sorted(assets, key=lambda a: (a["size"], a["path"])):
        out.setdefault(group(asset["path"]), asset)
    return out


def check_site(origin, assets, rollback=()):
    host = urlsplit(origin)
    def fetch(path, *, status=200, method="GET", limit=65536, headers=None):
        conn = http.client.HTTPSConnection(host.hostname, host.port, timeout=15)
        try:
            conn.request(method, path, headers={"Accept-Encoding": "identity",
                                                "User-Agent": "TraceSeven-ReleaseCheck/1", **(headers or {})})
            res = conn.getresponse()
            if res.status != status:
                raise ValueError(f"{method} {path}: HTTP {res.status}, expected {status}")
            body = res.read(limit + 1)
            if len(body) > limit:
                raise ValueError(f"{method} {path}: response exceeds {limit} bytes")
            return res.headers, body
        finally:
            conn.close()

    def immutable(headers, asset, source=True):
        flags = {x.strip().lower() for x in headers.get("Cache-Control", "").split(",")}
        if not {"public", "max-age=31536000", "immutable"} <= flags or flags & {"no-cache", "no-store", "private"}:
            raise ValueError(f"{asset['path']}: expected one-year public immutable caching")
        if headers.get("ETag") not in (f'"{asset["sha256"]}"', f'W/"{asset["sha256"]}"'):
            raise ValueError(f"{asset['path']}: incorrect ETag")
        if source and headers.get("X-Trace7-Media-Source") != "active":
            raise ValueError(f"{asset['path']}: missing active R2 media receipt")

    def check(asset):
        url = canonical(asset)
        headers, body = fetch(url, limit=asset["size"])
        if len(body) != asset["size"] or hashlib.sha256(body).hexdigest() != asset["sha256"]:
            raise ValueError(f"{url}: bytes differ from media manifest")
        mime = headers.get_content_type()
        expected_mime = TYPES[url.rsplit(".", 1)[1]]
        if mime != expected_mime and not (expected_mime == TYPES["ico"] and mime == "image/x-icon"):
            raise ValueError(f"{url}: unexpected MIME {mime}")
        immutable(headers, asset)
        if group(asset["path"]) == "Heist face":
            if "img-src data:" not in headers.get("Content-Security-Policy", ""):
                raise ValueError(f"{url}: policy does not permit the SVG's embedded painting")
        return body

    current = samples(assets)
    required = {"printed card jpg", "printed card webp", "rules symbol", "voice", "Heist face", "Heist scene", "campaign scene",
                "card back", "ico", "png", "svg", "ttf", "txt"}
    if not required <= current.keys():
        raise ValueError("Missing media classes: " + ", ".join(sorted(required - current.keys())))
    current_keys = {canonical(a) for a in assets}
    earlier = samples([a for a in rollback if canonical(a) not in current_keys])
    for asset in earlier.values():
        check(asset)
    for kind, asset in current.items():
        body = check(asset)
        url = canonical(asset)
        if not kind.startswith("printed card "):
            alias, _ = fetch(asset["path"], method="HEAD", status=307, limit=0)
            location = alias.get("Location")
            if (location not in (url, origin + url)
                    or "no-store" not in alias.get("Cache-Control", "").lower()):
                raise ValueError(f"{asset['path']}: expected uncached redirect to {url}")
        if kind.startswith("printed card "):
            # The physical card's existing content-addressed URL also stays valid.
            for route in (asset["path"], url):
                head, _ = fetch(route, method="HEAD", limit=0)
                immutable(head, asset)
                if head.get("Content-Length") != str(len(body)):
                    raise ValueError(f"{route}: incorrect HEAD length")
                headers, _ = fetch(route, status=304, limit=0,
                                   headers={"If-None-Match": f'"{asset["sha256"]}"'})
                immutable(headers, asset, source=False)
        if kind == "voice":
            for first, selector in ((0, "bytes=0-1"), (len(body) - 2, "bytes=-2")):
                headers, chunk = fetch(url, status=206, limit=2, headers={"Range": selector})
                if chunk != body[first:first + 2] or headers.get("Content-Range") != f"bytes {first}-{first+1}/{len(body)}":
                    raise ValueError(f"{url}: wrong voice range {selector}")
            headers, _ = fetch(url, status=416, headers={"Range": f"bytes={len(body)}-"})
            if headers.get("Content-Range") != f"bytes */{len(body)}":
                raise ValueError(f"{url}: wrong unsatisfiable range")
            _, full = fetch(url, limit=len(body), headers={"Range": "bytes=0-1", "If-Range": '"older"'})
            if full != body:
                raise ValueError(f"{url}: mismatched If-Range should return the full clip")
    _, manifest = fetch("/trace-seven.webmanifest")
    icons = json.loads(manifest)["icons"]
    if not icons or any(icon["src"] not in current_keys for icon in icons):
        raise ValueError("Installed-app icons must use immutable URLs from the live media manifest")
    _, rules = fetch("/rules", limit=4 * 1024 * 1024)
    published_icons = {canonical(a) for a in assets if group(a["path"]) == "rules symbol"}
    if (b"data:image/" in rules.lower()
            or set(re.findall(r'src="(/media/[a-f0-9]{64}\.svg)"', rules.decode("utf-8"))) != published_icons):
        raise ValueError("Online rules must load all their symbols from the live media manifest")
    missing, _ = fetch("/media/" + "0" * 64 + ".webp", status=404)
    if "no-store" not in missing.get("Cache-Control", "").lower():
        raise ValueError("Missing media must not be cached")
    return len(current), len(earlier)


def load(path):
    data = json.loads(path.read_bytes())
    if data["version"] != 1:
        raise ValueError("Expected media manifest version 1")
    return data["assets"]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("--rollback-manifest", type=Path)
    args = parser.parse_args()
    try:
        live = load(args.manifest)
        rollback = load(args.rollback_manifest) if args.rollback_manifest else []
        for site in SITES:
            current, earlier = check_site(site, live, rollback)
            print(f"{site} verified {current} media classes and {earlier} rollback-only samples.")
    except (ValueError, KeyError, OSError, http.client.HTTPException) as error:
        sys.exit(f"Public media verification failed: {error}")
