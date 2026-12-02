"""Check both production sites against game.js and game.css from the tested image.

Run after the cutover with python -B game/deploy/check_public_assets.py --require-sri --require-r2 PUBLIC_DIR.
The directory must contain the two shipped files. No credentials are required.
"""

import argparse
import base64
import hashlib
import http.client
import sys
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import urlsplit


SITES = ("https://traceseven.net", "https://netrunner.penguintoast.net")
MIME = {"game.js": {"text/javascript", "application/javascript"}, "game.css": {"text/css"}}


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


def check_site(origin, assets, require_sri=False, require_r2=False):
    url = urlsplit(origin)
    connection = http.client.HTTPSConnection if url.scheme == "https" else http.client.HTTPConnection

    def request(method, path, expected, limit=0, validator=None):
        conn = connection(url.hostname, url.port, timeout=15)
        headers = {"Accept-Encoding": "identity", "User-Agent": "TraceSeven-ReleaseCheck/1"}
        if validator:
            headers["If-None-Match"] = validator
        try:
            conn.request(method, path, headers=headers)
            response = conn.getresponse()
            if response.status != expected:
                raise ValueError(f"{method} {path} returned {response.status}, expected {expected}")
            if method == "HEAD" or expected == 304:
                limit = 0
            body = response.read(limit + 1)
            if len(body) > limit:
                raise ValueError(f"{method} {path} response exceeds {limit} bytes")
            return response.headers, body
        finally:
            conn.close()

    _, html = request("GET", "/", 200, 256 * 1024)
    shell = Shell()
    shell.feed(html.decode("utf-8"))
    shell.close()
    for name, (sha, size) in assets.items():
        path = f"/{name}?v={sha}"
        refs = shell.scripts if name == "game.js" else shell.styles
        integrities = [integrity for ref, integrity in refs if ref == path]
        if len(integrities) != 1:
            raise ValueError(f"HTML does not load {path} exactly once at this origin")
        if require_sri or integrities[0] is not None:
            expected_sri = "sha256-" + base64.b64encode(bytes.fromhex(sha)).decode("ascii")
            if integrities[0] != expected_sri:
                raise ValueError(f"HTML integrity for {path} differs from the tested build")
        for method, expected, validator in (
            ("GET", 200, None), ("HEAD", 200, None),
            ("GET", 304, f'W/"{sha}"'), ("HEAD", 304, f'"{sha}"'),
        ):
            headers, body = request(method, path, expected, size, validator)
            directives = {d.strip().lower() for d in headers.get("Cache-Control", "").split(",")}
            if (not {"public", "max-age=31536000", "immutable"} <= directives
                    or directives & {"no-store", "no-cache", "private"}):
                raise ValueError(f"{method} {path} lacks the immutable public cache policy")
            if headers.get("ETag") not in (f'"{sha}"', f'W/"{sha}"'):
                raise ValueError(f"{method} {path} ETag differs from the fingerprint")
            if expected == 200 and headers.get_content_type() not in MIME[name]:
                raise ValueError(f"{method} {path} returned the wrong MIME type")
            if expected == 200 and require_r2 and headers.get("X-Trace7-Asset-Source") != "r2":
                raise ValueError(f"{method} {path} lacks the R2 source receipt")
            if method == "GET" and expected == 200 and hashlib.sha256(body).hexdigest() != sha:
                raise ValueError(f"{path} differs from the tested build")
        unknown = f"/{name}?v=" + "0" * 64
        missing, _ = request("GET", unknown, 404, 64 * 1024)
        if "no-store" not in {d.strip().lower() for d in missing.get("Cache-Control", "").split(",")}:
            raise ValueError(f"{unknown} must return a non-cacheable 404")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("public_dir", type=Path, help="directory extracted from the tested release")
    parser.add_argument("--require-sri", action="store_true", help="require subresource integrity on both links")
    parser.add_argument("--require-r2", action="store_true", help="require the R2 source header on GET and HEAD")
    args = parser.parse_args()
    target = str(args.public_dir)
    try:
        assets = {}
        for name in MIME:
            body = (args.public_dir / name).read_bytes()
            assets[name] = (hashlib.sha256(body).hexdigest(), len(body))
        for target in SITES:
            check_site(target, assets, args.require_sri, args.require_r2)
            print(target, "verified", " ".join(f"{k}={v[0]}" for k, v in assets.items()))
    except (ValueError, OSError, http.client.HTTPException) as error:
        sys.exit(f"Public asset verification failed on {target}: {error}")
