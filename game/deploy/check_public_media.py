"""Verify sampled native CDN responses on both Trace Seven domains.

Before deployment, pass --pre-cutover and a candidate's combined static manifest
(including the opening scripts and style), then --browser-routes on the same manifest
to authorize promotion. After deployment, pass the CI handoff media
manifest or combined manifest to also verify actual HTML, SRI and icons.
No credentials, player data, historical URLs or Worker-specific headers are used.
"""

import argparse
import http.client
import json
import re
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path, PurePosixPath

from browser_files import LAZY_LIMITS, PACK_LIMITS
from check_public_assets import MAX_OBJECT, MIME, SITES, Site, check_bundles, check_object
from media_handoff import BROWSER_LIMITS, LEGACY_LIMITS, PREVIOUS_ROUTES, manifest


TYPES = {"jpg": {"image/jpeg"}, "jpeg": {"image/jpeg"}, "png": {"image/png"}, "webp": {"image/webp"},
         "svg": {"image/svg+xml"}, "ico": {"image/vnd.microsoft.icon", "image/x-icon"},
         "ttf": {"font/ttf"}, "txt": {"text/plain"}, "mp3": {"audio/mpeg"}}


def canonical(asset):
    path = asset["path"]
    if not re.fullmatch(r"/(?:[A-Za-z0-9_-]+/)*[A-Za-z0-9_-]+\.[a-z0-9]+", path):
        raise ValueError("Invalid static manifest path")
    ext = PurePosixPath(path).suffix[1:]
    sha = asset["sha256"]
    limit = BROWSER_LIMITS.get(path[1:].removeprefix("previous/"))
    if ((path.startswith("/previous/") and path not in PREVIOUS_ROUTES)
            or (limit is None and (ext not in TYPES or path.startswith("/packs/")))
            or not re.fullmatch(r"[a-f0-9]{64}", sha)
            or type(asset["size"]) is not int or not 0 < asset["size"] <= (limit or MAX_OBJECT)):
        raise ValueError("Invalid static manifest entry")
    return f"/static/{sha}.{ext}"


def group(path):
    if path.startswith("/art/objects/"):
        return "printed card"
    if path.startswith("/translations/"):
        return "HD translated card" if path.startswith("/translations/hd/") else "translated card"
    if path.startswith("/historical/"):
        return "HD historical card" if path.startswith("/historical/hd/") else "historical card"
    if path.startswith("/voice/"):
        return "voice"
    # A small preview can load even when its painting or the layer behind
    # a moving object is missing. Probe each kind advertised by this release.
    if path.startswith("/home-art/"):
        return "home tile" if path.endswith("-tile.webp") else "home scene"
    if path.startswith("/heist-art/"):
        if path.endswith(".svg"):
            return "Heist face"
        if path.endswith("-empty.webp"):
            return "Heist background"
        return "Heist site" if path.startswith("/heist-art/site-") else "Heist scene"
    if path.startswith("/cel-"):
        return "campaign scene"
    if path.startswith("/back-"):
        return "card back"
    return "other"


def samples(assets):
    out = {}
    for asset in sorted(assets, key=lambda a: (a["size"], a["path"])):
        key = (group(asset["path"]), PurePosixPath(asset["path"]).suffix[1:])
        out.setdefault(key, asset)
    return out


def check_svg(headers, path, embedded):
    directives = {}
    for directive in headers.get("Content-Security-Policy", "").split(";"):
        words = directive.strip().split()
        if words:
            directives.setdefault(words[0].lower(), set(words[1:]))
    for name in ("default-src", "base-uri", "frame-ancestors", "form-action"):
        if directives.get(name) != {"'none'"}:
            raise ValueError(f"{path} lacks the restrictive SVG {name} policy")
    for name in ("script-src", "script-src-attr", "script-src-elem", "object-src"):
        if name in directives and directives[name] != {"'none'"}:
            raise ValueError(f"{path} permits executable SVG contents through {name}")
    imgs = directives.get("img-src", {"'none'"})
    if imgs not in ({"'none'"}, {"data:"}) or (embedded and imgs != {"data:"}):
        raise ValueError(f"{path} has an unexpected SVG image policy")


def require_cdn_hit(site, path, response, size):
    if response.get("CF-Cache-Status", "").upper() == "HIT":
        return
    # The first small GET may be cold. Repeat it normally so this checks CDN
    # caching itself rather than the browser or a request using If-None-Match.
    for _ in range(2):
        next_headers, _ = site.fetch(path, limit=size)
        if next_headers.get("CF-Cache-Status", "").upper() == "HIT":
            return
    raise ValueError(f"{path} was not observed as a served CDN cache hit")


def optional_url(name, asset):
    key, ext = name.removeprefix("packs/").rsplit(".", 1)
    directory = "modules" if ext == "js" else "packs"
    return f"/{directory}/{key}/{asset['sha256']}.{ext}"


def check_browser_file(site, name, asset, path):
    types = MIME.get(name) or (MIME["game.js"] if name.endswith(".js") else {"application/json"})
    return check_object(site, path, asset["size"], asset["sha256"], types,
                        limit=BROWSER_LIMITS[name])


def check_browser_routes(origin, assets):
    # A lazy import is made by the tab's original script. Check its actual
    # URL, including the cache-busting form used on module load failures.
    checked = set()
    with Site(origin) as site:
        for asset in assets:
            name = asset["path"][1:].removeprefix("previous/")
            if name not in LAZY_LIMITS:
                continue
            path = optional_url(name, asset)
            if path in checked:
                continue
            check_browser_file(site, name, asset, path)
            if name.endswith(".js"):
                check_browser_file(site, name, asset, path + "?retry=1")
            checked.add(path)
    return len(checked)


def check_site(origin, assets, *, pre_cutover=False):
    routes = {canonical(a) for a in assets}
    bundles = {a["path"][1:]: (a["sha256"], a["size"]) for a in assets if a["path"][1:] in MIME}
    lazy = {a["path"][1:]: a for a in assets if a["path"][1:] in PACK_LIMITS}
    previous = {a["path"]: a for a in assets if a["path"] in PREVIOUS_ROUTES}
    expected = PACK_LIMITS if "catalog.js" in bundles else LAZY_LIMITS
    if (lazy or previous or "catalog.js" in bundles) and lazy.keys() != expected.keys():
        raise ValueError("Incomplete browser module or language pack set")
    if previous and (previous.keys() != PREVIOUS_ROUTES or "catalog.js" in bundles):
        raise ValueError("Incomplete outgoing browser generation")
    media = [a for a in assets if a["path"][1:] not in BROWSER_LIMITS and a["path"] not in previous]
    selected = samples(media)
    if not {"jpg", "webp", "png", "svg", "ico", "ttf", "txt", "mp3"} <= {ext for _, ext in selected}:
        raise ValueError("The release manifest is missing an expected game media type")
    if not {"printed card", "voice", "Heist face"} <= {kind for kind, _ in selected}:
        raise ValueError("The release manifest is missing an expected game media family")
    with Site(origin) as site:
        check_bundles(site, bundles or None, pre_cutover=pre_cutover,
                      packs={name: a["sha256"] for name, a in lazy.items()})
        # These can be requested for the first time long after a tab opens.
        # Check every candidate pin while the outgoing HTML is still live.
        checked = set()
        for asset in (*lazy.values(), *previous.values()):
            path = canonical(asset)
            if path not in checked:
                check_browser_file(site, asset["path"][1:].removeprefix("previous/"), asset, path)
                checked.add(path)
        checked_hit = False
        for (kind, ext), asset in selected.items():
            path = canonical(asset)
            headers, body = check_object(site, path, asset["size"], asset["sha256"], TYPES[ext],
                                         conditional=kind == "printed card" or kind == "voice")
            if kind == "printed card" and not checked_hit:
                require_cdn_hit(site, path, headers, len(body))
                checked_hit = True
            if ext == "svg":
                check_svg(headers, path, kind in {"Heist face", "historical card", "HD historical card"})
            if kind == "voice":
                for first, selector in ((0, "bytes=0-1"), (len(body) - 2, "bytes=-2")):
                    head, chunk = site.fetch(path, status=206, limit=2, headers={"Range": selector})
                    if chunk != body[first:first+2] or head.get("Content-Range") != f"bytes {first}-{first+1}/{len(body)}":
                        raise ValueError(f"{path} returned the wrong voice range {selector}")
        unknown = "/static/" + "0" * 64 + ".webp"
        if unknown in routes:
            raise ValueError("The missing-object fixture collides with an actual asset")
        for _ in range(2):
            head, _ = site.fetch(unknown, status=404)
            cache = {d.strip().lower() for d in head.get("Cache-Control", "").split(",")}
            if ("no-store" not in cache or head.get("CF-Cache-Status", "").upper() in {"HIT", "STALE", "UPDATING"}
                    or head.get("Age", "0") != "0"):
                raise ValueError("A missing asset must bypass caches and return Cache-Control: no-store")
        if not pre_cutover:
            _, manifest = site.fetch("/trace-seven.webmanifest")
            icons = json.loads(manifest)["icons"]
            if not icons or any(icon["src"] not in routes for icon in icons):
                raise ValueError("Installed-app icons must use immutable URLs from the live media manifest")
    return len(selected)


def check_origins(origins, check):
    # Each origin owns its connection and ordered cache checks. Collect every
    # result so a failure on either domain blocks the next release phase.
    with ThreadPoolExecutor(max_workers=len(SITES)) as pool:
        return list(pool.map(check, origins))


def wait_for_routes(origins, assets, *, seconds=1800):
    # Only the initial two-generation seed needs an edge configuration
    # change. Do not promote until *both* hosts can serve the new URLs.
    if not set(LAZY_LIMITS) <= {a["path"][1:] for a in assets}:
        raise ValueError("Missing pinned browser files")
    probe = next(a for a in assets if a["path"] == "/packs/pages.js")
    deadline = time.monotonic() + seconds

    def check(origin):
        try:
            # The outgoing game cannot yet serve the candidate's module.
            # Poll just this URL while the edge rule is rolling out.
            if seconds:
                with Site(origin) as site:
                    check_browser_file(site, "packs/pages.js", probe, optional_url("packs/pages.js", probe))
            count = check_browser_routes(origin, assets)
        except (OSError, ValueError, http.client.HTTPException) as error:
            if time.monotonic() >= deadline:
                raise
            print(f"Waiting for {origin} browser routes: {error}", flush=True)
            return origin
        print(f"{origin} verified {count} pinned browser routes.", flush=True)

    pending = sorted(set(origins))
    while pending:
        pending = [origin for origin in check_origins(pending, check) if origin is not None]
        if pending:
            time.sleep(15)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--pre-cutover", action="store_true", help="verify flat objects before the game serves its HTML")
    mode.add_argument("--browser-routes", action="store_true", help="verify all browser import URLs before promotion")
    parser.add_argument("--site", choices=SITES, help="optionally check just one of the two public origins")
    args = parser.parse_args()
    raw = args.manifest.read_bytes()
    data = json.loads(raw)
    if data["version"] != 1 or not isinstance(data["assets"], list):
        raise ValueError("Expected a version 1 static asset manifest")
    origins = (args.site,) if args.site else SITES
    if args.browser_routes:
        manifest(raw, bundles=True)
        seed = any(a["path"] in PREVIOUS_ROUTES for a in data["assets"])
        wait_for_routes(origins, data["assets"], seconds=1800 if seed else 0)
        return

    def check(site):
        count = check_site(site, data["assets"], pre_cutover=args.pre_cutover)
        stage = "candidate URLs" if args.pre_cutover else "live game references"
        print(f"{site} verified {stage}, browser bundles and {count} media samples.", flush=True)

    check_origins(origins, check)
    if not args.pre_cutover and any(a["path"].startswith("/packs/") for a in data["assets"]):
        wait_for_routes(origins, data["assets"], seconds=0)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, http.client.HTTPException) as error:
        sys.exit(f"Public static verification failed: {error}")
