"""Check the dedicated registry for storage still charged outside its manifest inventory."""

import http.client
import json
import re


REGISTRY = "trace-seven-production"
REPOSITORY = "netrunner"
ROOT = f"/v2/registries/{REGISTRY}"
CATALOG = ROOT + f"/repositories/{REPOSITORY}/digests?per_page=200"
MAX_RESPONSE = 2 * 1024 * 1024
DIGEST = re.compile(r"sha256:[a-f0-9]{64}")


def read_registry(path, password):
    # DOCR issues a Docker credential containing the registry token. Only
    # send it to these fixed DigitalOcean API paths. Never follow redirects.
    if path not in (ROOT, CATALOG):
        raise ValueError("Unexpected registry resource.")
    connection = http.client.HTTPSConnection("api.digitalocean.com", timeout=8)
    try:
        connection.request("GET", path, headers={"Authorization": b"Bearer " + password})
        response = connection.getresponse()
        if response.status != 200:
            raise ValueError("Registry inventory unavailable.")
        raw = response.read(MAX_RESPONSE + 1)
        if len(raw) > MAX_RESPONSE:
            raise ValueError("Oversized registry inventory.")
        return json.loads(raw)
    finally:
        connection.close()


def registry_read_only(password):
    """Read the actual write lock. Missing data is not a confirmed unlock."""
    try:
        registry = read_registry(ROOT, password)["registry"]
        if registry["name"] == REGISTRY and type(registry["read_only"]) is bool:
            return registry["read_only"]
    except (OSError, http.client.HTTPException, ValueError, TypeError, KeyError, RecursionError):
        pass
    return None


def referenced_bytes(catalog):
    # Include untagged images and attestations. Each digest lists its own
    # manifest, and many releases share base layers. Count each blob once.
    rows = catalog["manifests"]
    if (not rows or catalog.get("links", {}).get("pages", {}).get("next")
            or catalog.get("meta", {}).get("total", len(rows)) != len(rows)):
        raise ValueError("Incomplete registry inventory.")
    sizes = {}
    seen = set()
    for row in rows:
        key = row["digest"]
        if (row["registry_name"] != REGISTRY or row["repository"] != REPOSITORY
                or key in seen or not any(blob["digest"] == key for blob in row["blobs"])):
            raise ValueError("Invalid manifest inventory.")
        seen.add(key)
        for blob in row["blobs"]:
            digest, size = blob["digest"], blob["compressed_size_bytes"]
            if (not DIGEST.fullmatch(digest) or type(size) is not int or size <= 0
                    or sizes.setdefault(digest, size) != size):
                raise ValueError("Invalid blob inventory.")
    return sum(sizes.values())


def pending_cleanup(password):
    """An accounting gap is evidence for waiting only. It never authorizes deletion."""
    try:
        response = read_registry(ROOT, password)
        registry, tier = response["registry"], response["subscription"]["tier"]
        used, limit = registry["storage_usage_bytes"], tier["included_storage_bytes"]
        if (registry["name"] != REGISTRY or tier["included_repositories"] != 1
                or type(used) is not int or type(limit) is not int or min(used, limit) <= 0):
            return False
        referenced = referenced_bytes(read_registry(CATALOG, password))
    except (OSError, http.client.HTTPException, ValueError, TypeError, KeyError, RecursionError, AttributeError):
        return False
    print(f"Registry usage {used}/{limit} bytes, {referenced} bytes referenced.", flush=True)
    # Ignore small differences from storage accounting and rounding.
    return used - referenced >= 1024 * 1024 and referenced < limit
