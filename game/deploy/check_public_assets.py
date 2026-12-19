"""Check both public domains against the JS/CSS bytes from the exact release image.

python -B game/deploy/check_public_assets.py <release-public-directory>
The combined media and bundle check lives in check_public_media.py.
"""

import argparse
import base64
import hashlib
import http.client
import re
import sys
import time
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import urlsplit


SITES = ("https://traceseven.net", "https://netrunner.penguintoast.net")
MIME = {"game.js": {"text/javascript", "application/javascript"}, "game.css": {"text/css"}}
MAX_OBJECT = 8 * 1024**2
# Only the game script includes the full printing and localized image indexes.
BUNDLE_LIMITS = {"game.js": 12 * 1024**2, "game.css": MAX_OBJECT}


class Shell(HTMLParser):
    def __init__(self):
        super().__init__()
        self.scripts = []
        self.styles = []

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == "script" and attrs.get("src"):
            self.scripts.append((attrs["src"], attrs.get("integrity")))
        if tag == "link" and "stylesheet" in (attrs.get("rel") or "").lower().split():
            self.styles.append((attrs.get("href"), attrs.get("integrity")))


class Site:
    """Reuse one TLS connection per exact public origin. No cookies or redirects."""
    def __init__(self, origin):
        url = urlsplit(origin)
        self.connection = http.client.HTTPSConnection(url.hostname, url.port, timeout=12)
        self.deadline = time.monotonic() + 90

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.connection.close()

    def fetch(self, path, *, status=200, method="GET", limit=65536, headers=None):
        for attempt in range(3):
            remaining = self.deadline - time.monotonic()
            if remaining <= 0:
                raise TimeoutError("Public asset checks exceeded the time budget")
            timeout = min(12, remaining)
            self.connection.timeout = timeout
            if self.connection.sock:
                self.connection.sock.settimeout(timeout)
            try:
                self.connection.request(method, path, headers={
                    "Accept-Encoding": "identity", "User-Agent": "TraceSeven-ReleaseCheck/2", **(headers or {})})
                res = self.connection.getresponse()
                if res.status in {429, 502, 503, 504} and attempt < 2:
                    self.connection.close()
                else:
                    if res.status != status:
                        raise ValueError(f"{method} {path} returned HTTP {res.status}, expected {status}")
                    body = res.read(limit + 1)
                    if len(body) > limit:
                        raise ValueError(f"{method} {path} exceeded {limit} bytes")
                    return res.headers, body
            except (TimeoutError, ConnectionError, http.client.IncompleteRead):
                self.connection.close()
                if attempt == 2:
                    raise
            time.sleep(0.3 * 2**attempt)


def check_immutable(headers, path):
    flags = {x.strip().lower() for x in headers.get("Cache-Control", "").split(",")}
    if not {"public", "max-age=31536000", "immutable"} <= flags or {"private", "no-cache", "no-store"} & flags:
        raise ValueError(f"{path} lacks one-year public immutable caching")
    etag = headers.get("ETag", "")
    if not re.fullmatch(r'(?:W/)?"[!#-~]+"', etag):
        raise ValueError(f"{path} has no quoted HTTP cache validator")
    return etag


def check_object(site, path, size, sha, types, *, conditional=False, limit=MAX_OBJECT):
    # R2 and the CDN choose an opaque ETag. Validate the actual body with SHA-256.
    if size is not None and not 0 < size <= limit:
        raise ValueError(f"Invalid release length for {path}")
    headers, body = site.fetch(path, limit=size if size is not None else limit)
    if (size is not None and len(body) != size) or hashlib.sha256(body).hexdigest() != sha:
        raise ValueError(f"{path} body differs from its SHA-256 URL or release length")
    if not headers.get("Content-Type") or headers.get_content_type() not in types:
        raise ValueError(f"{path} returned unexpected Content-Type {headers.get('Content-Type')}")
    tag = check_immutable(headers, path)
    if conditional:
        head, _ = site.fetch(path, method="HEAD", limit=0)
        if (check_immutable(head, path) != tag or head.get_content_type() not in types
                or head.get("Content-Length") != str(len(body))):
            raise ValueError(f"{path} HEAD did not describe the same bytes")
        cached, _ = site.fetch(path, status=304, limit=0, headers={"If-None-Match": tag})
        if cached.get("ETag") != tag:
            raise ValueError(f"{path} revalidation returned a different validator")
    return headers, body


def shell_bundles(html):
    shell = Shell()
    shell.feed(html.decode("utf-8"))
    shell.close()
    # Cloudflare may append its versioned Web Analytics beacon at the edge.
    # Only the public response can contain it. The image verifier uses Shell
    # directly and requires exactly the game's own script and stylesheet.
    scripts = list(shell.scripts)
    for ref in scripts:
        url, sri = ref
        if (re.fullmatch(r"https://static\.cloudflareinsights\.com/beacon\.min\.js/v[0-9a-f]{32}[0-9]{13}", url)
                and re.fullmatch(r"sha512-[A-Za-z0-9+/]{85}[AQgw]==", sri or "")):
            scripts.remove(ref)
            break  # A second beacon, like any additional external script, fails below.
    found = {}
    for name, refs in (("game.js", scripts), ("game.css", shell.styles)):
        ext = name.rsplit(".", 1)[1]
        if len(refs) != 1:
            raise ValueError(f"Expected exactly one external {name} reference in the shell")
        path, integrity = refs[0]
        match = re.fullmatch(r"/static/([0-9a-f]{64})\." + ext, path or "")
        if not match:
            raise ValueError(f"{name} URL in the live HTML is not a same-origin static fingerprint")
        sha = match[1]
        if integrity != "sha256-" + base64.b64encode(bytes.fromhex(sha)).decode("ascii"):
            raise ValueError(f"{name} integrity in the live HTML differs from its URL")
        found[name] = sha
    return found


def check_bundles(site, bundles=None, *, pre_cutover=False):
    if not pre_cutover:
        _, html = site.fetch("/", limit=256 * 1024)
        referenced = shell_bundles(html)
        if bundles is None:
            bundles = {name: (sha, None) for name, sha in referenced.items()}
        elif referenced != {name: details[0] for name, details in bundles.items()}:
            raise ValueError("The live HTML references different bundles from the supplied build")
    if not bundles or bundles.keys() != MIME.keys():
        raise ValueError("The candidate must include both /game.js and /game.css")
    for name, (sha, size) in bundles.items():
        path = f"/static/{sha}.{name.rsplit('.', 1)[1]}"
        check_object(site, path, size, sha, MIME[name], conditional=True, limit=BUNDLE_LIMITS[name])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("public_dir", type=Path)
    args = parser.parse_args()
    assets = {}
    for name in MIME:
        body = (args.public_dir / name).read_bytes()
        if not 0 < len(body) <= BUNDLE_LIMITS[name]:
            raise ValueError(f"Invalid bundle length for {name}")
        assets[name] = (hashlib.sha256(body).hexdigest(), len(body))
    for origin in SITES:
        with Site(origin) as site:
            check_bundles(site, assets)
        print(origin, "verified both exact release bundles and live HTML integrity attributes.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, http.client.HTTPException) as error:
        sys.exit(f"Public bundle verification failed: {error}")
