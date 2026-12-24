"""Protect existing release indexes in the single production GitLab repository."""

import base64
from contextlib import closing
import hashlib
import http.client
import json
import re
import time

from push_release import IMAGE_REPOSITORY


GITLAB = "registry.gitlab.com"
PROJECT = IMAGE_REPOSITORY.removeprefix(GITLAB + "/")
AUTH = f"/jwt/auth?service=container_registry&scope=repository:{PROJECT}:pull,push"
MANIFESTS = f"/v2/{PROJECT}/manifests/"
INDEX = "application/vnd.oci.image.index.v1+json"
PINS = ("pin-live", "pin-rollback", "pin-pending", "pin-pending-next")


def deploy_auth(docker_config: str) -> str:
    """Take only the project's GitLab basic auth entry, ignoring credential helpers."""
    try:
        auth = json.loads(docker_config)["auths"][GITLAB]["auth"]
        credentials = base64.b64decode(auth, validate=True)
        user, separator, password = credentials.partition(b":")
        if user and separator and password and not re.search(rb"[\x00-\x20\x7f]", credentials):
            return auth
    except (KeyError, ValueError, TypeError, RecursionError):
        pass
    raise ValueError("Invalid GitLab registry credentials.")


def _request(host, path, headers, body=None):
    # Direct TLS only. Never follow a redirect with either credential. An
    # uncertain PUT must go back through the caller's pin guards before retry.
    for attempt in range(3):
        try:
            with closing(http.client.HTTPSConnection(host, timeout=12)) as conn:
                conn.request("GET" if body is None else "PUT", path, body=body, headers=headers)
                response = conn.getresponse()
                status = response.status
                if status == (200 if body is None else 201):
                    limit = 65_536 if host == "gitlab.com" else 1_048_576
                    raw = response.read(limit + 1)
                    if len(raw) > limit:
                        raise RuntimeError("Oversized GitLab registry response.")
                    return raw, response.getheader("Content-Type", ""), response.getheader("Docker-Content-Digest")
                if body is not None or attempt == 2 or status not in (408, 429, 500, 502, 503, 504):
                    raise RuntimeError(f"GitLab registry request failed with HTTP {status}.")
        except (TimeoutError, ConnectionError, http.client.IncompleteRead):
            if body is not None or attempt == 2:
                raise RuntimeError("Interrupted GitLab registry request.") from None
        except (OSError, http.client.HTTPException, ValueError):
            raise RuntimeError("Unable to contact the GitLab registry.") from None
        time.sleep(2 ** attempt)


def _object(raw):
    try:
        value = json.loads(raw)
        if isinstance(value, dict):
            return value
    except (ValueError, RecursionError):
        pass
    raise RuntimeError("Invalid GitLab registry response.")


class Pins:
    def __init__(self, docker_config: str):
        self._basic = deploy_auth(docker_config)
        self._bearer = None
        self._refresh = 0

    def _authorization(self):
        now = time.monotonic()
        if self._bearer is None or now >= self._refresh:
            raw, _, _ = _request("gitlab.com", AUTH, {"Authorization": "Basic " + self._basic})
            token = _object(raw).get("token")
            if not isinstance(token, str) or not re.fullmatch(r"[A-Za-z0-9._-]+", token):
                raise RuntimeError("Missing or malformed GitLab registry token.")
            self._bearer = "Bearer " + token
            self._refresh = now + 300
        return self._bearer

    def _index(self, ref):
        raw, content_type, digest = _request(GITLAB, MANIFESTS + ref, {
            "Authorization": self._authorization(), "Accept": INDEX,
        })
        if digest != "sha256:" + hashlib.sha256(raw).hexdigest():
            raise RuntimeError("GitLab manifest digest does not match its contents.")
        index = _object(raw)
        if (content_type.split(";")[0].strip() != INDEX or index.get("mediaType") != INDEX
                or index.get("schemaVersion") != 2 or not isinstance(index.get("manifests"), list)
                or not index["manifests"]):
            raise RuntimeError("Expected a GitLab release index.")
        return raw, digest

    def read(self, tag: str) -> str:
        if tag not in PINS:
            raise ValueError("Unknown GitLab release pin.")
        return self._index(tag)[1]

    def set(self, tag: str, digest: str) -> None:
        if tag not in PINS or not isinstance(digest, str) or not re.fullmatch(r"sha256:[0-9a-f]{64}", digest):
            raise ValueError("Invalid GitLab release pin or digest.")
        raw, actual = self._index(digest)
        if actual != digest:
            raise RuntimeError("GitLab returned a different release index.")
        # PUT the exact existing bytes. Reserializing the JSON changes the pin.
        _, _, published = _request(GITLAB, MANIFESTS + tag, {
            "Authorization": self._authorization(), "Content-Type": INDEX,
        }, raw)
        if self.read(tag) != digest or published not in (None, digest):
            raise RuntimeError("GitLab release pin verification failed.")
