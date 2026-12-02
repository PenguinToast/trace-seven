"""Bucket-scoped S3 operations for the production media publisher."""

import hashlib
import os
from pathlib import Path
import re
import subprocess
import tempfile
from urllib.parse import quote, urlencode
import xml.etree.ElementTree as ET

from bundle_image import BundleError
from publish_bundles import BUCKET


class Store:
    def __init__(self):
        keys = [os.environ.pop(k) for k in ("TRACE7_BUNDLES_ACCESS_KEY_ID", "TRACE7_BUNDLES_SECRET_ACCESS_KEY")]
        if not all(re.fullmatch(r"[A-Za-z0-9/+=_-]{16,128}", k) for k in keys):
            raise BundleError("Invalid media bucket credential.")
        self.config = f'user = "{keys[0]}:{keys[1]}"\n'.encode("ascii")

    def request(self, method, key, *, body=b"", headers=(), query=None, limit, statuses=(200,)):
        # Never give credentials to a URL supplied by an object or catalog.
        url = BUCKET + ("/" + key if key else "") + ("?" + urlencode(query, quote_via=quote) if query else "")
        with tempfile.TemporaryDirectory() as tmp:
            response = Path(tmp) / "response"
            args = ["curl", "--disable", "--config", "-", "--proto", "=https", "--aws-sigv4", "aws:amz:auto:s3",
                    "--silent", "--retry", "3", "--retry-connrefused", "--connect-timeout", "8", "--max-time", "45",
                    "--retry-max-time", "100", "--request", method, "--max-filesize", str(max(limit, 16384)),
                    "--header", "x-amz-content-sha256: " + hashlib.sha256(body).hexdigest(), "--output", str(response),
                    "--write-out", "%{http_code}"]
            for h in headers:
                args.extend(["--header", h])
            if method == "PUT":
                source = Path(tmp) / "source"
                source.write_bytes(body)
                args.extend(["--upload-file", str(source)])
            result = subprocess.run([*args, url], input=self.config, stdout=subprocess.PIPE,
                                    stderr=subprocess.DEVNULL, timeout=155)
            code = int(result.stdout) if re.fullmatch(rb"[0-9]{3}", result.stdout) else 0
            if result.returncode or code not in statuses:
                raise BundleError(f"R2 media {method} failed (HTTP {code}, curl {result.returncode}).")
            if code != 200:
                return code, b""
            if response.stat().st_size > limit:
                raise BundleError("Oversized R2 response.")
            return code, response.read_bytes()

    def get(self, key, limit, *, optional=False):
        code, body = self.request("GET", key, limit=limit, statuses=(200, 404) if optional else (200,))
        return body if code == 200 else None

    def create(self, key, body, mime):
        # The provider checks the payload SHA and the precondition. A retry of
        # an acknowledged write may return 412. The caller verifies either case.
        self.request("PUT", key, body=body, limit=16384, statuses=(200, 412),
                     headers=["Content-Type: " + mime, "If-None-Match: *",
                              "Cache-Control: public, max-age=31536000, immutable"])

    def catalog(self):
        result, tokens = {}, set()
        query = {"list-type": "2", "prefix": "media/", "max-keys": "1000"}
        while True:
            _, raw = self.request("GET", "", query=query, limit=2*1024**2)
            root = ET.fromstring(raw)
            if (root.tag.rsplit("}", 1)[-1] != "ListBucketResult" or root.findtext("{*}Prefix") != "media/"
                    or root.findtext("{*}IsTruncated") not in ("true", "false")):
                raise BundleError("Invalid R2 media listing.")
            for entry in root.findall("{*}Contents"):
                path = entry.findtext("{*}Key")
                if (not path or not path.startswith("media/") or path[6:] in result
                        or not re.fullmatch(r"[a-f0-9]{64}\.(png|jpg|webp|svg|ico|mp3|ttf|txt)", path[6:])):
                    raise BundleError("Unexpected or duplicate R2 media key.")
                result[path[6:]] = (int(entry.findtext("{*}Size")), entry.findtext("{*}ETag", "").strip('"'))
            if root.findtext("{*}IsTruncated") == "false":
                return result
            token = root.findtext("{*}NextContinuationToken")
            if not token or token in tokens or len(token) > 4096 or len(tokens) >= 200:
                raise BundleError("Invalid R2 pagination token.")
            tokens.add(token)
            query["continuation-token"] = token
