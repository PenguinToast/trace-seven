"""Verify sampled native CDN responses on both Trace Seven domains.

Before deployment, pass --pre-cutover and a candidate's combined static manifest
(including /game.js and /game.css). After deployment, pass the embedded media
manifest or combined manifest to also verify actual HTML, SRI, rules and icons.
No credentials, player data, historical URLs or Worker-specific headers are used.
"""

import argparse
import http.client
import json
import re
import sys
from pathlib import Path, PurePosixPath

from check_public_assets import MAX_OBJECT, MIME, SITES, Site, check_bundles, check_object


TYPES = {"jpg": {"image/jpeg"}, "jpeg": {"image/jpeg"}, "png": {"image/png"}, "webp": {"image/webp"},
         "svg": {"image/svg+xml"}, "ico": {"image/vnd.microsoft.icon", "image/x-icon"},
         "ttf": {"font/ttf"}, "txt": {"text/plain"}, "mp3": {"audio/mpeg"}}


def canonical(asset):
    path = asset["path"]
    if not re.fullmatch(r"/(?:[A-Za-z0-9_-]+/)*[A-Za-z0-9_-]+\.[a-z0-9]+", path):
        raise ValueError("Invalid static manifest path")
    ext = PurePosixPath(path).suffix[1:]
    sha = asset["sha256"]
    if ((ext not in TYPES and path[1:] not in MIME) or not re.fullmatch(r"[a-f0-9]{64}", sha)
            or type(asset["size"]) is not int or not 0 < asset["size"] <= MAX_OBJECT):
        raise ValueError("Invalid static manifest entry")
    return f"/static/{sha}.{ext}"


def group(path):
    if path.startswith("/art/objects/"):
        return "printed card"
    if path.startswith("/translations/"):
        return "translated card"
    if path.startswith("/rules-symbols/"):
        return "rules symbol"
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


def check_site(origin, assets, *, pre_cutover=False):
    routes = {canonical(a) for a in assets}
    bundles = {a["path"][1:]: (a["sha256"], a["size"]) for a in assets if a["path"][1:] in MIME}
    media = [a for a in assets if a["path"][1:] not in MIME]
    selected = samples(media)
    if not {"jpg", "webp", "png", "svg", "ico", "ttf", "txt", "mp3"} <= {ext for _, ext in selected}:
        raise ValueError("The release manifest is missing an expected game media type")
    if not {"printed card", "rules symbol", "voice", "Heist face"} <= {kind for kind, _ in selected}:
        raise ValueError("The release manifest is missing an expected game media family")
    with Site(origin) as site:
        check_bundles(site, bundles or None, pre_cutover=pre_cutover)
        checked_hit = False
        for (kind, ext), asset in selected.items():
            path = canonical(asset)
            headers, body = check_object(site, path, asset["size"], asset["sha256"], TYPES[ext],
                                         conditional=kind == "printed card" or kind == "voice")
            if kind == "printed card" and not checked_hit:
                require_cdn_hit(site, path, headers, len(body))
                checked_hit = True
            if ext == "svg":
                check_svg(headers, path, kind == "Heist face")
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
            _, rules = site.fetch("/rules", limit=4 * 1024 * 1024)
            symbols = {canonical(a) for a in media if group(a["path"]) == "rules symbol"}
            used = set(re.findall(rb'src="(/static/[a-f0-9]{64}\.svg)"', rules))
            if b"data:image/" in rules.lower() or {p.decode("ascii") for p in used} != symbols:
                raise ValueError("Online rules must load all symbols from the live media manifest")
    return len(selected)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("--pre-cutover", action="store_true", help="verify candidate files before the game serves its HTML")
    parser.add_argument("--site", choices=SITES, help="optionally check just one of the two public origins")
    args = parser.parse_args()
    data = json.loads(args.manifest.read_bytes())
    if data["version"] != 1 or not isinstance(data["assets"], list):
        raise ValueError("Expected a version 1 static asset manifest")
    for site in (args.site,) if args.site else SITES:
        count = check_site(site, data["assets"], pre_cutover=args.pre_cutover)
        stage = "candidate URLs" if args.pre_cutover else "live game references"
        print(f"{site} verified {stage}, both bundles and {count} media samples.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, http.client.HTTPException) as error:
        sys.exit(f"Public static verification failed: {error}")
