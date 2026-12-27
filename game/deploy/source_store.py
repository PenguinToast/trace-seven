"""Private, content-addressed R2 source objects. No listing, overwrite or delete."""

from datetime import datetime, timezone
import hashlib
import hmac
from http.client import HTTPSConnection, HTTPException
import json
import os
from pathlib import Path
import re
from threading import local
import time


HOST = "62c94a88648e4a83ea016e951c10df5a.r2.cloudflarestorage.com"
BUCKET = "trace7-source-assets"
CONFIG = Path.home() / ".config/trace7/assets.json"
EMPTY = hashlib.sha256(b"").hexdigest()


class SourceStore:
    def __init__(self):
        raw = os.environ.pop("TRACE7_SOURCE_R2", None)
        try:
            config = json.loads(raw if raw is not None else CONFIG.read_bytes())
            if config["endpoint"].rstrip("/") != "https://" + HOST or config["bucket"] != BUCKET:
                raise ValueError
            self.access = config["access_key_id"]
            self.secret = config["secret_access_key"]
            if not all(re.fullmatch(r"[A-Za-z0-9/+=_-]{16,128}", value) for value in (self.access, self.secret)):
                raise ValueError
        except (OSError, ValueError, KeyError, TypeError, AttributeError):
            raise ValueError(f"Configure private source access in {CONFIG} or TRACE7_SOURCE_R2.") from None
        self.worker = local()

    def headers(self, method, path, digest):
        # SigV4 for a fixed S3 host, path-style keys, no URL parameters.
        stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
        scope = stamp[:8] + "/auto/s3/aws4_request"
        headers = {"host": HOST, "x-amz-content-sha256": digest, "x-amz-date": stamp}
        if method == "PUT":
            headers["if-none-match"] = "*"
        names = ";".join(sorted(headers))
        fields = "".join(f"{name}:{headers[name]}\n" for name in sorted(headers))
        request = "\n".join([method, path, "", fields, names, digest])
        message = "\n".join(["AWS4-HMAC-SHA256", stamp, scope, hashlib.sha256(request.encode()).hexdigest()])
        key = ("AWS4" + self.secret).encode()
        for part in scope.split("/"):
            key = hmac.digest(key, part.encode(), "sha256")
        signature = hmac.digest(key, message.encode(), "sha256").hex()
        headers["Authorization"] = (f"AWS4-HMAC-SHA256 Credential={self.access}/{scope}, "
                                     f"SignedHeaders={names}, Signature={signature}")
        return headers

    def path(self, digest):
        return f"/{BUCKET}/sha256/{digest[:2]}/{digest}"

    def request(self, digest, size, data=None):
        if not re.fullmatch("[0-9a-f]{64}", digest):
            raise ValueError("Invalid source digest.")
        path = self.path(digest)
        method = "GET" if data is None else "PUT"
        for attempt in range(5):
            if not hasattr(self.worker, "connection"):
                self.worker.connection = HTTPSConnection(HOST, timeout=45)
            conn = self.worker.connection
            try:
                conn.request(method, path, data, self.headers(method, path, EMPTY if data is None else digest))
                response = conn.getresponse()
                code = response.status
                if code == 200 and data is None:
                    body = response.read(size + 1)
                    if len(body) != size or hashlib.sha256(body).hexdigest() != digest:
                        raise ValueError(f"Source readback mismatch for {digest}.")
                    return body
                response.read(16384)
                if data is not None and code in (200, 412):
                    # A concurrent publisher or a retried request can win the create.
                    return
                if code not in (408, 409, 429) and code < 500:
                    raise ValueError(f"Source R2 {method} failed for {digest} (HTTP {code}).")
            except (OSError, HTTPException):
                code = "connection interrupted"
            conn.close()
            if attempt == 4:
                raise ValueError(f"Source R2 {method} failed for {digest} ({code}).")
            time.sleep(2 ** attempt)

    def get(self, record):
        return self.request(record["sha256"], record["size"])

    def publish(self, record, data):
        if len(data) != record["size"] or hashlib.sha256(data).hexdigest() != record["sha256"]:
            raise ValueError("Source changed during publication.")
        self.request(record["sha256"], len(data), data)
        self.get(record)
