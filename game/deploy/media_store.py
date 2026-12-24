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
from media_handoff import STATIC_MIME
from media_limits import MAX_PAGES, MAX_PUBLIC_OBJECTS, PAGE_SIZE
from ready_record import ReadyWriteUncertain

ENDPOINT = "https://62c94a88648e4a83ea016e951c10df5a.r2.cloudflarestorage.com"
PRIVATE = "trace7-browser-bundles"
PUBLIC = "trace7-public-assets"
FINGERPRINT = re.compile(r"[a-f0-9]{64}\.(" + "|".join(STATIC_MIME) + ")")
CONTROL = re.compile(r"(?:static-manifests/[a-f0-9]{64}|static-candidates/[1-9][0-9]*-[1-9][0-9]*-[a-f0-9]{64})\.json")
PUBLIC_CACHE = "public, max-age=31536000, immutable, no-transform"
READY_KEY = "recovery/latest-ready.json"
READY_LIMIT = 4096
STRONG_ETAG = re.compile(r'"[!#-~]{1,256}"', re.ASCII)
# Curl may lose the response after starting an upload, including on an HTTP/2 stream.
TRANSFER_INTERRUPTED = {16, 18, 23, 26, 28, 52, 55, 56, 92}
TEMPORARY_HTTP_ERRORS = {408, 500, 502, 503, 504, 520, 521, 522, 523, 524}


class Store:
    def __init__(self, bucket):
        prefix = {PRIVATE: "TRACE7_BUNDLES", PUBLIC: "TRACE7_STATIC"}[bucket]
        self.bucket = bucket
        keys = [os.environ.pop(prefix + k) for k in ("_ACCESS_KEY_ID", "_SECRET_ACCESS_KEY")]
        if not all(re.fullmatch(r"[A-Za-z0-9/+=_-]{16,128}", k) for k in keys):
            raise BundleError("Invalid media bucket credential.")
        self.config = f'user = "{keys[0]}:{keys[1]}"\n'.encode("ascii")

    def request(self, method, key, *, body=b"", headers=(), query=None, limit, statuses=(200,)):
        # Never give credentials to a URL supplied by an object or catalog.
        if self.bucket == PUBLIC:
            if not ((not key and method == "GET" and query and query.get("prefix") == "static/")
                    or (key.startswith("static/") and FINGERPRINT.fullmatch(key[7:]) and not query)):
                raise BundleError("Invalid public delivery key.")
        elif not CONTROL.fullmatch(key) or query:
            raise BundleError("Invalid private release record key.")
        code, raw, _ = self._transfer(method, key, body=body, headers=headers, query=query,
                                      limit=limit, statuses=statuses)
        return code, raw

    def read_ready(self):
        if self.bucket != PRIVATE:
            raise BundleError("The release recovery record requires the private bucket.")
        code, raw, etag = self._transfer("GET", READY_KEY, limit=READY_LIMIT, statuses=(200, 404))
        return (raw, etag) if code == 200 else (None, None)

    def put_ready(self, raw, etag):
        if self.bucket != PRIVATE:
            raise BundleError("The release recovery record requires the private bucket.")
        if not isinstance(raw, bytes) or not 0 < len(raw) <= READY_LIMIT:
            raise BundleError("Invalid release recovery record size.")
        if etag is not None and (not isinstance(etag, str) or not STRONG_ETAG.fullmatch(etag)):
            raise BundleError("Invalid release recovery ETag.")
        condition = "If-None-Match: *" if etag is None else "If-Match: " + etag
        code, _, _ = self._transfer("PUT", READY_KEY, body=raw, limit=READY_LIMIT, statuses=(200, 412),
                                    headers=("Content-Type: application/json", "Cache-Control: private, no-store", condition))
        return code == 200

    def _transfer(self, method, key, *, body=b"", headers=(), query=None, limit, statuses):
        url = ENDPOINT + "/" + self.bucket + ("/" + key if key else "") + ("?" + urlencode(query, quote_via=quote) if query else "")
        verify_headers = self.bucket == PUBLIC and method == "GET" and key != ""
        info = "%{http_code}\n%header{content-type}\n%header{cache-control}" if verify_headers else "%{http_code}"
        read_etag = key == READY_KEY and method == "GET"
        ready_write = key == READY_KEY and method == "PUT"
        if read_etag:
            info += "\n%header{etag}"
        with tempfile.TemporaryDirectory() as tmp:
            response = Path(tmp) / "response"
            args = ["curl", "--disable", "--config", "-", "--proto", "=https", "--aws-sigv4", "aws:amz:auto:s3",
                    "--silent", "--retry", "0" if ready_write else "3", "--retry-connrefused", "--connect-timeout", "8", "--max-time", "45",
                    "--retry-max-time", "100", "--request", method, "--max-filesize", str(max(limit, 16384)),
                    "--header", "x-amz-content-sha256: " + hashlib.sha256(body).hexdigest(), "--output", str(response),
                    "--write-out", info]
            for h in headers:
                args.extend(["--header", h])
            if method == "PUT":
                source = Path(tmp) / "source"
                source.write_bytes(body)
                args.extend(["--upload-file", str(source)])
            try:
                result = subprocess.run([*args, url], input=self.config, stdout=subprocess.PIPE,
                                        stderr=subprocess.DEVNULL, timeout=155)
            except subprocess.TimeoutExpired:
                if ready_write:
                    raise ReadyWriteUncertain("Timed out waiting for R2 to confirm the recovery record.") from None
                raise
            values = result.stdout.split(b"\n")
            code = int(values[0]) if re.fullmatch(rb"[0-9]{3}", values[0]) else 0
            if result.returncode or code not in statuses:
                # The caller observes the object again before attempting any
                # further conditional write. Authentication and local errors fail directly.
                if ready_write and (code in TEMPORARY_HTTP_ERRORS
                                    or code in (0, 200) and result.returncode in TRANSFER_INTERRUPTED):
                    raise ReadyWriteUncertain("R2 could not confirm the recovery record write.")
                raise BundleError(f"R2 media {method} failed (HTTP {code}, curl {result.returncode}).")
            if code != 200:
                return code, b"", None
            etag = None
            if read_etag:
                if len(values) != 2 or not values[1].isascii() or not STRONG_ETAG.fullmatch(values[1].decode("ascii")):
                    raise BundleError("R2 returned an invalid release recovery ETag.")
                etag = values[1].decode("ascii")
            if verify_headers:
                expected = STATIC_MIME[key.rsplit(".", 1)[1]].encode()
                if (len(values) != 3 or values[1].strip().lower() != expected
                        or {v.strip().lower() for v in values[2].split(b",")}
                        != {v.strip() for v in PUBLIC_CACHE.encode().split(b",")}):
                    raise BundleError("R2 returned different MIME or cache metadata for a public asset.")
            if response.stat().st_size > limit:
                raise BundleError("Oversized R2 response.")
            return code, response.read_bytes(), etag

    def get(self, key, limit, *, optional=False):
        code, body = self.request("GET", key, limit=limit, statuses=(200, 404) if optional else (200,))
        return body if code == 200 else None

    def create(self, key, body, mime):
        # The provider checks the payload SHA and the precondition. A retry of
        # an acknowledged write may return 412. The caller verifies either case.
        cache = PUBLIC_CACHE if self.bucket == PUBLIC else "private, no-store"
        self.request("PUT", key, body=body, limit=16384, statuses=(200, 412),
                     headers=["Content-Type: " + mime, "If-None-Match: *",
                              "Cache-Control: " + cache])

    def catalog(self):
        result, tokens = {}, set()
        query = {"list-type": "2", "prefix": "static/", "max-keys": str(PAGE_SIZE)}
        for _ in range(MAX_PAGES):
            _, raw = self.request("GET", "", query=query, limit=2*1024**2)
            root = ET.fromstring(raw)
            if (root.tag.rsplit("}", 1)[-1] != "ListBucketResult" or root.findtext("{*}Prefix") != "static/"
                    or root.findtext("{*}IsTruncated") not in ("true", "false")):
                raise BundleError("Invalid R2 media listing.")
            entries = root.findall("{*}Contents")
            if len(entries) > PAGE_SIZE or len(result) + len(entries) > MAX_PUBLIC_OBJECTS:
                raise BundleError("R2 media listing exceeds its object limit.")
            for entry in entries:
                path = entry.findtext("{*}Key")
                if (not path or not path.startswith("static/") or path[7:] in result or not FINGERPRINT.fullmatch(path[7:])):
                    raise BundleError("Unexpected or duplicate R2 media key.")
                # Never turn a malformed quoted validator into a matching
                # fingerprint. A mismatch requires a full object readback.
                etag = entry.findtext("{*}ETag", "")
                if STRONG_ETAG.fullmatch(etag):
                    etag = etag[1:-1]
                result[path[7:]] = (int(entry.findtext("{*}Size")), etag)
            if root.findtext("{*}IsTruncated") == "false":
                return result
            token = root.findtext("{*}NextContinuationToken")
            if not token or token in tokens or len(token) > 4096:
                raise BundleError("Invalid R2 pagination token.")
            tokens.add(token)
            query["continuation-token"] = token
        raise BundleError("R2 media listing exceeds its pagination limit.")
